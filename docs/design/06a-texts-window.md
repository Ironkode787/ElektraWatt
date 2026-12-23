# Drafting: routing wires, arranging parts and settling texts on a schematic page: texts, placing by hand, the window and proof

A chapter of [Drafting: routing wires, arranging parts and settling texts on a schematic page](06a-drafting.md), whose table says where each section lives.

---

## 5. Texts

### 5.1 One text placer

`settle_labels(&DraftPage) -> Vec<Settled>` (each a label, its box, its rank down its list and whether it reads
turned a quarter) is the one place where a label gets its place. It runs when the scene draws a page, inside `measure`, and inside the router and the
placer. Its input is what is stored: the parts' bodies, the wires' routes, the fixed texts, the drawing area and
the labels with their sizes, places and kept places (§5.5). So a page looks the same on the canvas, in the PDF and in
the plan.

### 5.2 The places of each kind of label

The first place of each kind is this program's default, taken from the pilot's reference set; the starter
symbols' slots are set to these first places, and a library symbol whose author chose another slot keeps its slot as first place.
A symbol turned a quarter has the first places [07](07-symbols-parts-macros.md) §4.1 places anew (owner, 2026-11-22):
lying flat, its tag centred above the body and its other texts centred below it, line under line; the drawing in
Parts, its strip of variants and a page show the same.
The other places follow from the part's shape. "Free side" means a side of the body without a pin. For a part
whose pins leave up and down, "left" and "right" are meant as written; for a part turned a quarter they turn with
it, and a text always reads from the bottom or from the right (D-16). A part lying flat has, last, the place centred
above over its tag for each of its texts: where wires run under it (a switch across the phases of a supply), its data
stand over its tag.

| Label | Places, in order | Priority |
|---|---|---|
| Pin number of a symbol (terminal designation) | right of the pin's line at the pin's outer end; left of it | 1 |
| Tag of a symbol | at the upper left: right-aligned against the symbol's left edge, its baseline level with the upper pin's end; the upper right (left-aligned against the right edge); the lower left; the lower right; centred above, when no wire leaves upward; centred below. The corners' last, when a wire leaves upward: centred above, across it | 2 |
| Cross-reference at a contact | under the tag, in brackets; under the tag's next place | 3 |
| Make, type and rating of a symbol | under the tag (and its cross-reference), line under line, on the tag's side; the same on the other side | 4 |
| Tag of a drawn box | above the upper left corner, right-aligned to the box's left edge; above the upper edge, left-aligned at the corner; above the upper right corner; inside the box at the upper left, where no pin text stands. A place in the way out of a pin a wire leaves (over a top pin, beside a pin on a side, within `LABEL_CLEAR` of its line) comes after every place clear of such ways, so the wires into the pins do not go round the caption | 2 |
| Make and type of a drawn box | left of the box under its top, line under line, each line past the way out of every pin on the box's left edge (a card's supply pins and their names), so that each text has a line of its own clear of them; right of it; inside it under the tag. A drawn box's cross-reference (to the device's other drawings) is one of these texts, on its own line under the make, never inside the box: a valve terminal's first cell holds a valve | 4 |
| Contact list of a coil | left of the coil, under its tag, one line per contact; under the lower trunk below the coil; the same one line lower (two rows, where the neighbours' lists are in the way) | 3 |
| Function text of a path (Function text over its path) | centred under the path beyond the lower trunk; right of the load | 4 |
| Name of a mark (interruption point, supply mark) | in line with the wire beyond the arrow: left of an incoming mark, right of an outgoing one; beyond the arrow over the wire's line, then under it (marks one step apart, where a name is taller than the step: one name stands in line, the next steps aside); above the arrow; under it; before the pin in line with it, where something stands on all sides of the arrow (its cross-reference then keeps to the same side of the wire) | 3 |
| Cross-reference of a mark | under the wire on the wire's side of the arrow; above the wire there; the same past the number of the pin the mark is set on (an interruption point on a contact's pin); under and over the mark's name where the name stands | 3 |
| Tag, address and cross-reference of a cylinder sensor's mark ([11](11-actuators-sensors.md) §3.4 rule 3) | one block whatever their gaps, its texts in their order, level, aligned at the edge they start from, its places taken from the mark's square as it stands (turned and mirrored), not from its slots: beside the square on its outer side, the way its texts run; for a block running left the same with its tag above the square's top; above the square on the page, one grid step beyond the first place and starting over the square's edge nearer its cylinder's middle (none where the first place is above already), then up to four steps higher over a mark that stands above its cylinder. None of a kind | 2 |
| Name of a terminal | right below the terminal's point; left below it | 1 |
| Strip designation | left of the strip's first terminal, level with it; above it; above the terminal's name, where it stands over the terminal; above it, ending at its left edge; centred below it; right of it, level with it (where a wire comes to the terminal round its left and over its top) | 4 |
| Wire number, tube tag | each wire's number once on the page, on a segment it runs through (`PageWireNumbers`, [03](03-project-pages.md) §5.1). Along the wire (`along_wire`): on a vertical stretch right of the line, turned to read from the bottom; on a horizontal stretch above the line. Tried first on the parts of its straight stretches that no other wire of the page runs along (a chain drawn as one line) and that are at least the text's length plus two steps long (`NUMBER_ROOM`), then on each straight stretch that long, each in the same order: first level with the number of a parallel wire beside it that is already placed (`NUMBER_LEVEL`), then at the middle and quarters (`NUMBER_AT`), then sliding offsets along the stretch down to `LABEL_CLEAR` of its ends, then the same on the other side of the line. When no stretch reaches `NUMBER_ROOM`, every straight stretch (longest first) offers sliding offsets along its clear interior (`±HALF`, `±TICKS_PER_STEP`, and tight-end bounds `lo + half(w) + LABEL_CLEAR` / `hi − half(w) − LABEL_CLEAR`, or small `±HALF` / `±TICKS_PER_STEP` shifts anchored to the stretch when shorter than `w`) before collapsing to the midpoint alone | 5 |
| Type text of a cable mark; the cable's tag | horizontal mark (bar across vertical wires): the type left of the bar, the tag right of it; both right (tag over type); both left (tag over type); then above/below the bar ends clear of core labels; last, where a run is too short for these, the tag of a mark that prints no type takes the type's places under the bar, right of it, then left, and the type stands over the bar one step, then two steps past its right end, past the last core's name; the tag's last place is over the type right of the bar, past the core names, since an upright name of the last core stands over the bar's end. Vertical mark (bar across horizontal wires): the type centred above the bar, the tag centred below it; both below (tag over type); both above (tag over type); then left of the bar and right of it (tag over type). `m.line` is the bounding box of the bar and crossing ticks only—never unioned with core-name text boxes—so `m.line.centre()` stays on the bar axis while core names stay `FixedText` obstacles | 5 |

A device's function text prints through its symbol's function-text slot, which every symbol of the starter IEC and ISO
sets has ([07a](07a-symbol-design-standard.md), "Text"); which of a device's symbols print it is §5.6's to say. A slot
hidden by Hide text stays hidden, and a symbol without a slot (an imported element) prints none.

The texts of one part on one side are a block: they keep their order and stand line under line. Where tags of a
row are wider than the row's pitch, every second one takes its "one line lower" place: two rows, as a
draughtsman staggers them.

**Cable-mark core designations (`Builder::cable_mark`, `mark_places`).** Crossings along a cable mark's bar are
ordered along the bar (`x` ascending on a horizontal mark, `y` ascending on a vertical mark) so adjacent core pitch is
known before core labels (`BN`, `BK`, `GNYE`) are placed:

- **Horizontal mark** (bar horizontal, crossing vertical core wires): when every adjacent core pitch leaves room for
  horizontal core text without reaching the next core wire or core label (more than 2 grid steps), each core
  designation stands horizontally (`Angle2::ZERO`, `Align::BottomLeft`) at `(p.x + CABLE_TICK + CABLE_TEXT_GAP,
  p.y − CABLE_TEXT_GAP)`. When adjacent core pitch is tight (1–2 grid steps, or a horizontal core name would reach the
  next wire), core designations turn 90° reading from the bottom (`Angle2(90_000)`) beside their own vertical wire
  (`p.x + CABLE_TEXT_GAP`) and stagger alternately above and below the bar (even index above at
  `p.y − CABLE_TICK − CABLE_TEXT_GAP`, odd index below at `p.y + CABLE_TICK + CABLE_TEXT_GAP`); where a tight grid
  still brings a wire behind the text box, a background wire knockout is drawn behind the core label so no wire strikes
  through it.
- **Vertical mark** (bar vertical, crossing horizontal core wires): each core designation reads horizontally
  (`Angle2::ZERO`) just above its own horizontal wire (`p.y − CABLE_TEXT_GAP`). When adjacent core pitch exceeds 2 grid
  steps, all stand right of the bar (`p.x + CABLE_TICK + CABLE_TEXT_GAP`, `Align::BottomLeft`); when adjacent core
  pitch is 1–2 grid steps, consecutive cores stagger alternately right and left of the bar (even index right,
  `Align::BottomLeft`; odd index left at `p.x − CABLE_TICK − CABLE_TEXT_GAP`, `Align::BottomRight`) so stacked labels
  never collide vertically.
- **Mark box (`m.line`) and label candidates:** `Builder::cable_mark` and `marks::draw_marks` build `m.line` from the
  mark bar and crossing ticks (`!piece.text`) alone, keeping core-name boxes (`piece.text == true`) out of `m.line`.
  Core-name boxes remain `FixedText` entries that `settle_labels` avoids, while `m.line.centre()` stays centred on the
  actual bar axis for both horizontal and vertical marks so `mark_places` places `CableTag` and `CableType` cleanly
  without colliding with core designations.

### 5.3 The choice

Labels are placed in the order of priority, then of their owner's place (top, then left), then of their ID. Each
takes its first place that is clear by `LABEL_CLEAR` of every part's body but its own, every wire, every fixed
text and every label placed before it, and inside the drawing area. A first place that leaves the drawing area is
tried next moved in to stand `LABEL_CLEAR` inside the area's line, but not where that sets it on its own part's body,
which its author kept it off: the tag and data of a symbol placed near the area's edge stand at the places of their
kind beside it, clear of the symbol and its pins' numbers. A label with no clear place
takes, of those inside the drawing area, its place on the fewest texts and then of least cost (C4, C5), and is then
counted: a text never stands outside the area. Where every place of a label leaves the area, its places moved in, onto
its own part's body too, are its places. There the first place of another text of the same symbol (its tag,
cross-reference, data, contact list) not yet placed costs nothing, as that text moves on, and a neighbour's first place
costs as a text: a symbol's texts stand by their own symbol before a neighbour's. A sensor mark's block with no clear
place stays at its first place in the area instead, where the check names it. One repair round follows: for each such label, each label
it lies on, and then each on the place it would take by cost alone, whatever stands there (that place may come clear),
is tried at each of its other clear places in turn, and the label without a clear place then at its first clear place; the first change that leaves fewer texts on texts, or as many at less cost, is kept, and while the label still lies on
another, the next one it lay on is tried. The result does not depend on the order of the page's lists.

A label leaves its first place only when something stands there. That alone does not keep a page still: a label
that is not at its first place is chosen again on every drawing against whatever was placed before it in the order,
and the first place of a label not yet placed may push it on, so one new text, body or wire moved texts that nothing
touched (on a full page many labels are off their first places). What keeps a page still is §5.5: a text of a symbol
stays where it stood, and the kept texts are placed before every other label.

**Contact test (`geom::texts_meet`).** Two text boxes (or a text box and a part body) meet whenever their closed
rectangles touch or overlap (`a.x0 <= b.x1 && b.x0 <= a.x1 && a.y0 <= b.y1 && b.y0 <= a.y1`, i.e., `gap(a, b) == 0`),
with no inward `grown(-1)` shrink. Flush contact and 1–2 tick overlaps are therefore rejected in `Ground::clear` and
`labels_clear` and counted as clashes in `unit_cost` and `measure` (`texts_on_texts`, `texts_on_parts`).
`measure::parts_on_parts` checks interior body overlap (`overlaps`) so abutting part outlines are not conflated with
text collisions.

**Crossing a wire vs sliding clear.** When a label has no fully clear place (`unit_cost`) or moves during repair,
crossing any wire costs strictly more than stepping down the label's candidate list to a slid clear position: the rank
penalty `k * LABEL_RANK` is bounded strictly below `TEXT_CROSSED`, so a label never stays across a wire when a clear
slid candidate exists further down its list. A wire segment leaving a pin (such as `-102K2:A1`) costs half again, so
that another wire is crossed before it. Texts on texts (the labels and fixed texts a place lies on) are compared
before any cost, so no wire, pair of wires or place far down a list is worse than a text on a text (06a-measure-model
§1.2, C4 and C5). Centred above a part is therefore a place also where a wire leaves it upward, the corners' last: a
block above a symbol stays there when a wire comes and every other place lies on a text.

**The row rule.** Like parts that stand level (one shape: the same body and pins, their origins on one
line) take one place for each of their texts: when the first of them comes in the order, the place the same number
down every one's list at which all of them are clear is taken for all, so the tags and cross-references of a row of
relays stand alike and a wire across one tag's first place moves the row's tags, not that one. Where their lists are
not alike (a wire leaves one of them upward) or no place is clear for all, each is placed on its own; texts wider than
the row's pitch keep the two-rows rule of §5.2. A sensor mark's block is no row's: it goes above its mark only where
its own place is taken.

**The stacked-marks rule.** A symbol's author may have set a mark's name above its arrow (an imported library, a
symbol of the person's own). Such a mark is three to four steps tall with its texts, and marks stacked two
steps apart (§4.4) would stand on each other's names. So the name of a mark whose texts, where their author put
them, reach another mark or its texts, or leave the drawing area, has the first place of its kind in §5.2 before
the author's: in line with the wire beyond the arrow. A mark that stands alone keeps its name where its author put
it, and so does a name its author set in line already (the starter symbols). The placer reads these first places (`first_places`), so it sets a stack by the texts as they will stand.

### 5.4 What is never moved

- **A text the person moved** keeps its place and angle with its part (through a turn of the part, its place on the
  page beside it, [06](06-commands-connecting.md) §3.4), and is a fixed text to everything else.
- **A kept text** (§5.5) stands where it was kept, beside its part as the part moves, until one of the four reasons of
  §5.5 moves it.
- **The pin texts of a drawn box** are as the scene draws them: inside the box, turned a quarter and reading from
  bottom to top on the upper and lower sides, horizontal on the left and right sides; a card drawn in one row prints
  its channels level in cells ([10](10-plc-and-bus.md) §3.6). The layout treats them as fixed texts and changes
  neither place nor angle.
- Free texts, captions of structure boxes and plug pin notes. A text of a symbol ([06](06-schematic-editor.md) §3.8)
  is the symbol's to the layout: a plan that moves the symbol moves it along.
- The texts a valve terminal prints with its cells: their numbers, the tags under them and in them, the marks at a cut
  edge ([11](11-valve-terminals.md) §3.2).

**A fixed text on a fixed text.** The measure compares every two fixed texts of a page, and one that lies on another is
a finding like a label on a text (EW-CORE-075), whichever of the program's texts they are: no pair is named in the
code. Two texts that a person or an import both set are their own affair (§5.5 rule 1), until the program prints a line
more of one. The place a command wrote is the program's, and such a text is counted. Two lines set line under line
share the fonts' line gap and lie on nothing: each text is judged by the outline of its letters, its box less an eighth
of a line over and under them, turned as the text is. So the gap lies across the way a text reads, at every turn and
mirror, two names end to end have none to share, and of two texts that read different ways the outlines themselves are
compared (`geom::letters_meet`).

**Where the placer may move a text.** The placer places only a text without a stored place: a slot text at
its symbol's slot (the author's place is its first place, which it leaves only when something stands there, §5.3),
and the texts the program derives (a strip's tag at its first terminal, a wire's number, a cable mark's tag and type
line). A text with a set place is never moved: a slot whose place the person set by dragging it, or the import set
from its drawing, a slot Drive a cylinder wrote a place for (a slot override with a position, all three), and every free
text. A text the program keeps (§5.5) stands at its
kept place and is not chosen again. The row offered two forms, a switch that
leaves a text where its symbol has it and the placer only for texts without a place; this is the second, for two
reasons. The stored place already says, text by text, that a text stands where someone put it, so a switch would say
it a second time, page-wide, and would also freeze the starter symbols' texts that the program places on a new symbol
drawn onto such a page; and a switch needs a member, a row in Properties and a default to choose. **An imported page
gets it with nothing set**: the QElectroTech import stores the place of every text it brings, a tag, a terminal's
number or a cross-reference as a shown slot at the place its drawing has it ([14](14-interop.md) §4.4.2), any other
text of an element as a text of its symbol; so the page prints them there, a move of an element and Arrange and route
keep each on its element, and only the texts the program derives are placed. *Not done:* a person who wants a starter
symbol's texts kept at its slots whatever stands there drags each once; Reset text positions gives them back.

*A data text on its own pin's line (decided 2026-11-22).* A symbol whose author set its make, type or rating
on the line of one of its pins prints it through that pin's wire only where the text's place is set. Without one the
text gives way to the wire as every label does (§5.3: a wire stands at its first place), and nothing is added for it.
A set place stays the person's, whatever runs through it (the paragraph above): a script or an import that pins
every text of a symbol where its author drew it keeps them there, and Reset text positions gives them to the placer.

### 5.5 A text stands where it stood

A symbol's text has **one place, the one it stands at on the page**, and that place changes for four reasons only: its
own symbol is drawn another way (rule 4), the edit sets something on it (rule 5), what kept it from its symbol's own
place leaves (rule 6), or a person takes it (rule 7). A change elsewhere on the page is none of them. The rules speak
of the place where a text *stood*, so a person never has to know which of the three kinds of rule 1 a text is.

1. **Free, kept, set.** A *free* text has nothing stored: §5.2 and §5.3 place it. A *kept* text has the place the
   program holds it at: the box it stood in, relative to its symbol's position, along the page's axes
   (`Representation.kept_texts`, one box a slot, [06a-measure-model](06a-measure-model.md) §2.5). A *set* text has the
   place or the angle a person or an import gave it (a slot override with `pos` or `angle`), and no edit of anything
   else moves it. The places Drive a cylinder writes ([11](11-drive-cylinder.md) §7.1 rule 9) are slot overrides too,
   marked `by_program`: they stand as still, but the checks count what they lie on. A drag, a typed place or a typed
   angle takes the mark away. A set place wins over a kept one. The program's places are a list of their own, because a slot
   override means "this place was chosen for the text" to everything that reads one: the cell a cross-reference prints,
   the fit of a drive drawn from its valve, a valve in its cell, the turn of a symbol.
2. **An edit elsewhere moves nothing.** After an edit in the window the program compares each page the edit changed as
   it printed before and as it would print after, the whole edit with its normalisers as one. A text that stood before
   is held at its place; a free one that §5.3 would now put elsewhere is kept there, with its block, in the same step;
   the comparison repeats until none would move. The others stay free. A page is changed where one of its records
   changed, and where a tag or a cross-reference it prints did (a contact placed on another page gives the coil a
   line). Held and kept texts are placed before every other label, so **the newcomer gives way**: first the texts of
   the symbols the edit left alone, then those of a symbol it moved, then those of a new one. The repair round of §5.3
   makes no room by moving a kept text. A new symbol in a row
   takes the place its row's kept texts have (the row rule), where that is clear.
3. **Words that change stay at their symbol.** A text whose words grow or shrink (a renumbered tag, a contact list, the
   other language, another size of its text style in the project) keeps the edge that faces its symbol: left of the body its right edge, right of it its left edge,
   over or under it its alignment; its top stays, over the body its bottom. A block at its symbol's own place keeps to
   that place, whose alignment says how it grows, as long as nothing new covers it there. A block grows and shrinks as
   one text does: a line that comes stands at its author's distance from its neighbour, where that is clear; else it
   takes its place in the block's order and the lines after it move by a line, where that is clear; else the lines stay
   and the new one takes a place of its own (§5.2). Where a line goes, the lines after it close up, no nearer than their
   author's distance; a line dragged out of the block closes nothing. A box is stored, and not a point, for this rule.
4. **A symbol drawn another way has its texts placed anew:** turned, mirrored, another variant or symbol, another set
   of texts, its drawing changed in Parts, a drawn box's outline changed, the page's grid changed, and a symbol that is
   new on its page (pasted, duplicated, from a macro, moved to another page). Its kept places go, in every program that
   makes the edit (normaliser `kept_texts`, [06](06-commands-connecting.md) §3.2). A page made by the edit itself (a copy
   of pages, a page macro, symbols moved to a new page) keeps them, so the copy looks like its source. A symbol moved on
   its page takes its texts along as they stand to it.
5. **A covered text steps aside.** Where the edit sets something on a text that stood clear of it (a wire through it, a
   body, a set text or a caption on it, the area's edge past it, a symbol so near that the text reads as that one's),
   the text goes with its block to the first *clear* place of its list, its symbol's own place first, and is kept
   there. It never goes onto another symbol's text, so no second one moves for it; only the texts that stay derived
   (below: a wire's number, a cable's tag, a strip's designation) are placed after it and make way.
   With no clear place it takes the one that §5.3 chooses, on the fewest texts and then of the least cost, beside
   every held text where it stands: none of them moves for it. It chooses before the texts of what the edit set down
   (the newcomer gives way), and it stays where it stood when its lines lie on fewer texts there than at the place
   chosen. What it still lies on the checks name (EW-CORE-070, -075, -076). A text a person set (rule 1) moves for
   nothing.
   A cable's tag or type or a strip's designation that the edit leaves with no clear place is set on a text in the same
   way: the one block in its way steps aside to a clear place of its own, where both then come clear; else the block
   stands. A text a person set is never the one sent aside, and where one lies in the way too, the block stands.
   What covered a text before the edit is no cause: the page is as the person left it. Over a text that did not move a
   wire is the same one where it runs along its old line, so a wire split by a node covers nothing new, and one drawn
   over the text another way is set on it anew.
6. **A text goes back to its symbol's own place** when the edit takes away what stood there: the thing is deleted or
   moved off, or the symbol is moved off it. It is judged with every other text where it stands, so one going back
   never sends another: a text the program itself moves in the edit has not left. In a row only the text whose own place
   was blocked goes back. A text whose own place was clear already is not sent there, and a drag of another text sends
   none. Without this rule each symbol set down and adjusted would leave its neighbours' texts pushed out for good.
7. **The person's hand.** A drag moves the text taken and no other: its block's other lines stay. A text set down on
   another makes that one step aside (rule 5). *Put the text back* takes the place, the angle and the kept place from
   every text of the selected symbols and leaves a hidden text hidden; it is offered where one of them is stored. All
   of a page selected and put back is that page placed anew, the texts the person dragged included: the way back from
   whatever the order of past edits made of it. Arrange and route places the texts of the symbols it moves anew; Route
   holds every text its wires do not cover.
8. **It is part of the edit.** The kept places are operations of the edit's own transaction: a preview shows them, one
   Undo gives back the page as it printed, Redo and the journal repeat them, and nothing of their own appears in the
   history. A list of changes (a preview's, the history's) does not name a symbol for a kept place alone. A gesture of
   several commands is compared command by command. The **window** does this, with its headless twin; `ew` does not,
   nor do the scripts and imports it runs, because a page made by a program is laid out from its records whatever the
   order of its lines. `ew` obeys the kept places it finds, and the window's next edit starts from the page as it
   prints then. The sample project is made without the step too ([18](18-tests-ci.md) §3.10). Where a preview has gone
   stale, its command is run again: the kept places are judged on the page as it is then.
9. **It is said where it is not seen.** When a text of a symbol the edit did not touch steps aside (rule 5), the edit's
   outcome says so, and the window shows it in a toast whatever the edit was: "Moved the texts of -201B5 to another
   place: something now stands where they stood." Several symbols are counted after the first in page order ("-201B5 and
   2 more symbols"). For the edit's own symbols nothing is said: those it changes, those of the functions and devices it
   changes, and those at the ends of its wires.
10. **One reader.** `settle_labels` reads the kept place and puts the text there; the canvas, the PDF, `measure` with
    its checks, `ew layout` and the router read its answer and never the stored list. A kept text at its symbol's own
    place counts as standing there (its rank is 0). A plan is judged by the page that will be drawn: in the window its
    texts are held as rules 2 to 6 hold them for the edit that stores it, by the same function, so a wire planned
    through a tag that can step aside counts nothing against the plan; in `ew` they are placed as `ew` places them.
11. **Files.** The list is optional: a project without it opens and prints as before, and a symbol gets one only when a
    window edit would move its text. An older program ignores it and places the text itself. In a merge
    ([05](05-versions-git-ewz.md) §11.2) it goes slot by slot and never asks the person: where the two sides keep one
    text at two places neither is kept, and the text is placed against what both sides drew. What two merged sides set
    on a kept text is no edit: the checks name it.

**What stays derived.** A wire's number, a tube's tag, a strip's designation and a cable mark's texts have no slot of a
symbol that could keep a place. They are placed after every symbol's text and may move as their wire or their
surroundings change.

**What a person may notice.** A text that stood at the third place of its list, stepped aside for a wire and lost that
wire again goes back only if its symbol's own place is clear; else it stays where it is. And only the texts an edit
would have moved are stored, so a later version of the placer may still place a free text of an old drawing
differently.

*Alternatives weighed.* **Everything derived** (the rule until now): lean, and it promised a still page that §5.3
cannot keep. **Every place stored,** as routes are: the first edit of an old page would write every symbol on it, and
every later one more lines to merge; what a person sees is the same. **The kept place in the slot override's `pos`,
marked as the program's:** every other reader of an override would have to ask for the mark, and a kept tag would
change the cell a cross-reference prints. **Placing in order of age,** older symbols first: nothing to store, but a
turned or deleted older symbol still moves the younger ones' texts, and every existing page changes once. **A covered
text stays** until the person moves it: truest to "stands still", but a tag with a wire through it cannot be read, and
on a full page each wire drawn would leave one to clean up; a draughtsman who draws a line through a text moves the
text.

The adapter is the scene's (`ew-scene`, `draft.rs`): it builds the page's `DraftPage` from
what the Labels layer draws, and `Session::page_draft` adds the supply ranks and the page's kind; `role` is
`Other` in the scene's draft. A symbol's slot, where its author put the text, is a label's first
place; there a label only must not lie on a fixed text or a text of its own part, and two texts of one part both at
their author's places do not count against each other. After §5.2's places each kind has a few more, tried in this order: one
line lower (a tag in a row); above the upper corners; a strip designation above it, ending at its left edge; a
mark's name one line higher; a drawn box's data under the earlier data, and above the box over its tag; a
terminal's name turned a quarter, and beside its body; a mark's cross-reference beyond the arrow, under then over
the wire. A mark's cross-reference reads its places by the name from the name's box where the name is placed, not
from its own height, and ends or begins with the name at the wire, so that it does not cross it. A mark's name
stands before its pin even where its own cross-reference, not yet placed, has its first place. A label stands nowhere it reads as another part's (nearer another part of the same body size than its
own), and a label of a part without pins stays inside its outline or clear of it. A place that is the free first
place of a label not yet placed is taken only when no other is clear. A text whose author's place lies on a text
of its own part placed before it has the place under that text second (line under line). A text of more lines than its
author's place holds (`overfull`: a value under a function text, a second line typed) is no longer where its author
put it: it may share the gap between two lines with a text of its own part and nothing more, its second place is the
line over or under the text it lies on, on its own side of it first, and two set texts of one part of which one is
overfull are a finding (C5) where they lie on each other. The name of a mark whose pin leaves up or down has the places
beside its body last, right then left. A clashing label is then moved by the repair round of §5.3.

### 5.6 The texts of symbols that stand together

*Designed and built 2026-12-23.*

**The cause.** A symbol's texts were worked out as if it stood alone on the page. Three poles drawn side by side printed
the device's name three times and every contact repeated what the device is for; a line without words left a hole; and a
row of lamps whose texts are wider than the row's pitch had no height at which all are clear, so the row rule (§5.3)
gave up. What was missing is one notion: **the row a symbol stands in**.

**The rules.** All are worked out from what is drawn, each time the page is drawn (`ew_derive::rep_row`,
`slot_words`, `slot_place`). Nothing is stored, and there is no setting and no check rule for them.

1. **A row of one device.** Symbols form a row when they draw one device on one page with one symbol, turned and
   mirrored alike, their origins on one line across their wires, each at most **four grid steps** (`ROW_PITCH`) from the
   next, and no symbol of another device has a connection point between them. Four steps is the pitch at which a tag of
   usual width no longer fits between two symbols; the poles of a starter breaker stand three apart. In no row: a drawn
   box, a terminal and a strip's segment, an interruption point, a contact image, a bus symbol, a cylinder sensor's mark
   and a valve in its cell, which have rules of their own.
2. **A row says a thing once.** Of the symbols of a row, in order from the left (a row of lying symbols: from the top),
   a slot prints only where no symbol before it prints the same words in a slot of the same kind: the tag, the
   cross-reference, the make, the type, the data and the function text stand at the first symbol. A pin's designation
   and a PLC address always print. A slot that is hidden prints nothing, and the next symbol that shows it does.
3. **A row is one place in a cross-reference.** The coil's list names a row once, by its first symbol: "∞ 101-E2,
   102-D4". Where the main symbol itself stands in the row, it does not list the row's other symbols and they do not
   refer to it. A contact image keeps a line for each contact.
4. **A contact leaves the function text to its device's main symbol.** A symbol of an auxiliary function whose kind of
   contact is normally open, normally closed or change-over prints no function text where the device's main symbol is
   drawn in the project with a symbol that has a function-text slot, shown or hidden. The contact keeps its tag and its
   cross-reference, which lead there. Every other symbol prints it: a solenoid, a lamp or a plug of a device whose main
   symbol stands on another page tells its reader something there. While the main symbol is not drawn, the contacts
   print it, a row once. A cylinder sensor's mark takes no text over from its device.
5. **Lines close up.** The texts of a symbol that hang under one another at its slots (one edge, one alignment, each
   slot at most a step and a half under the one before) are a column. The n-th of them that has words and is shown
   stands at the n-th slot of the column, so a column closes towards its symbol's tag, also where its texts stand over
   its points. A slot further from the one above it is a place its author chose for itself and does not move; neither
   does the tag or a pin's designation. A column with a set line, or with a line the program keeps elsewhere than its
   closed place (§5.5), stands as its author drew it: no line closes up past one that stays.
6. **A function text is as wide as its row allows.** Symbols with the same pins that stand level, each at most twelve
   steps (`TEXT_ROW_PITCH`) from the next, stand in a row for this rule, whatever their devices. The room of a text
   beside its symbol runs from the text's edge at that symbol to the nearest edge of the next symbol on that side, its
   body or its pins' numbers at their first places, less `LABEL_CLEAR` at both ends; for a text centred on its symbol it
   is the distance to the next, less the same. The smallest room of the row counts for all of it. A wider line is broken
   at its words into the fewest lines that fit, and among those breaks into the one whose widest line is shortest:
   "Running / (green lamp)". A line that ends inside brackets counts as an eighth of the room wider, so of two nearly
   equal breaks the one before the bracket is taken: "Fault / (red lamp)". Further lines grow away from the tag. A text
   that would need more than three lines, or has a word wider than the room, stays as it is, and §5.3 places it. A
   card's cells break their texts by the same function. Never broken: tags, addresses, types and data; a text with a
   value line under it ([11](11-printed.md) §8.4); a text that reads upward; the texts of a drawn box, a bus symbol, an
   interruption point and a sensor's mark; a text a person or a drive's column placed, which prints on the lines it was
   typed in.
7. **A person's word goes first.** A text a person or an import set (a slot override with a place, an angle or
   `visible: true`) prints whatever rules 2 and 4 say. It is then the row's: the free texts of its kind in the row print
   no second one. An imported page, whose texts are all set, prints as its drawing has it.
8. **It holds for every symbol.** The rules read a symbol's pins, slots and function, never its library or key: a
   contact, a pole or a lamp a person drew in the symbol editor, with his own slots, is in a row, closes up and wraps
   like a starter symbol.

**What a person sees and does.** He places the first pole: name and reference. The second and third beside it print
their pin numbers only; a pole placed on the left becomes the first and carries the name. A pole he moves more than four
steps away, turns, mirrors, moves off the line, or parts from the row by another device's symbol prints its own name and
reference again, at the place kept for it where there is one. **Hide text** in the menu of a right click on a text hides
that slot at the symbol clicked and at each symbol of its row whose text the program places, in one undo step; a text a
person or an import set at another symbol stays (rule 7) and is hidden by its own click. **Properties** of a symbol
lists, under On page, the texts it has words for and does not print because the row prints them, the main symbol prints
them or a person hid them, each with that reason and **Show it here**, which sets `visible: true` for this symbol. A
text the symbol's author hid is no text of the page and is not listed. Put the text back takes that word away again
where the symbol would show the slot anyway, so that the rules decide; a hidden text stays hidden.

**Elsewhere.** The checks and the lists say what they said: a text the page cannot place clear is a counted finding
(EW-CORE-070, -075, -076). The cell a cross-reference names does not move: a symbol whose anchor is a slot is read at
its author's slot. A DXF gives every symbol of a row its tag attribute, invisible where the page prints none
([09](09-output.md) §4.9), so a CAD program's lists find each pole's device.

**A project made before it** prints otherwise once, when it is first opened with this version: poles name their device
once, contacts lose the function text, lower lines move up, and wide function texts of a row wrap. No record changes, a
set text never moves, and a kept text (§5.5) stays at its place, so a row whose texts were kept at several heights
stays so until a person takes Put the text back for it. (A kept block above its symbol grows upwards where its text
breaks: its tag rises a line.) A page's revision status does not change for it
([15](15-revisions-collaboration.md) §5.6).

**Why not otherwise.** Hiding the tag of a pole when it is placed beside another leaves a stale flag after the first
move, and old pages keep three names. Setting a row's function texts on one line under the lowest wire puts them eleven
steps from their lamps, against §1.3's "within one step of what it names". Another order of the starter symbols' slots
leaves the hole wherever a middle line is empty, and a person's own symbols keep theirs.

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

---

## 7. The window

### 7.1 The two buttons

In the Connect group of the command bar, after the Wire tool, and in the context menu of a selection:

| Action | English | Dutch | Tooltip (English) |
|---|---|---|---|
| `layout.route` | Route | Routeren | Route the wires of the selection, or of the page. Parts stay where they are. |
| `layout.arrange` | Arrange and route | Schikken en routeren | Line up the parts of the selection, or of the page, and route their wires. You see the result before anything changes. |

With a selection, each works on the selection (§3.2, §4.9); with none, on the page. On a page that is not a
schematic, fluid or bus page they are disabled. Route both routes the unrouted and improves what the program routed,
so no second button says which.

### 7.2 Route

1. The plan is computed.
2. *Nothing to do:* a toast, "Nothing to route: every wire runs as well as the rules allow."
3. *No wire of the person's would change:* the plan is applied at once (one undo step). A toast names the wires,
   "Routed 5 wires: 102.3, 102.7, 102.9 and 2 more", with Undo; the wires are drawn as selected while the toast is
   up; wires left unrouted are named with what is in their way.
4. *A route the person shaped would change* (it is broken, §3.2): a preview card as in §7.3 with those wires as
   ticked rows; nothing changes until Apply.

On a selection the toasts of 2 and 3 say so and how to route the page: "Routed 1 selected wire: 1.8. Select nothing to
route the whole page.", "Nothing to route among the 14 selected items: no wire would run better. Select nothing to
route the whole page."

### 7.3 Arrange and route: the preview

Always a preview (ADR-0008's fork). The canvas shows the page as it would become: the parts that move tinted,
their old places as faint outlines joined to the new ones by a dotted line, the new routes drawn; holding **B**
shows the page as it is. The Preview tab holds the card:

- the lead: "Arrange and route: page 102. 14 parts move, 3 of them across the sheet; 9 wires are routed, 2 of them
  drawn by you. Nothing has changed yet.";
- now and then, from the measure: crossings, bends, wires straight, wires through texts, faults;
- **Parts:** a ticked row per part that moves, with its tag and its move in words ("6 steps right, 31 up"), the
  parts that move further than a third of the sheet first;
- **Wires you drew yourself:** a ticked row per route of the person's that would change (every wire of the scope is
  a job, §3.2); the heading's own tick unticks them all, or ticks them all again;
- **Left as it is:** parts kept in place, parts without room (with the reason), wires without a way;
- **Apply** and **Cancel**.

Unticking a row plans again with that part fixed, or that wire kept, and the canvas follows. An unticked row
stays out of every later plan of that preview, and a plan made again brings in no wire of the person's that the
card did not list: those keep their routes too, so unticking the heading means that none of his wires changes.
When the unticked rows leave nothing to apply, the card closes and the toast says so ("Nothing is left to apply:
every change of this preview is unticked"), not that the page is already arranged. Apply stores what
is shown, in one `layout.apply`; one Undo takes all of it back. After Apply a toast says "Arranged page 102: 4
parts moved, 9 wires routed" with Undo. The undo step is named "Arrange and route" when parts moved and "Route wires"
when none did (Route's plan offered instead). The canvas that showed the whole page when the card opened shows it
whole again once the card is gone, whatever zoom was taken while it was open.

`layout.arrange` beside Route in the Connect group and in the menu of a symbol and of a selection
of symbols; `ew route --arrange`. The card (the Preview tab) has the lead, the figures now and then, a ticked row
per symbol that moves (far moves first, its move in steps) and per wire you drew that gets a new route, and "Left as it
is": kept symbols with their pin, symbols without room with the side, wires without a way and nets wired against
their order. A tick (`layout.arrange_tick`) plans again with every unticked symbol where it stands and every unticked
wire as it runs; unticked symbols stay listed. The canvas paints the page the preview's candidate would leave
(`Session::preview_page`, read once per plan) with each moved symbol's new place tinted, its old one a faint dashed
outline and a dotted line between; while B is held it paints the page as it is (B, the black box tool's key, does
nothing else while the card is open). The toast after Apply: "Arranged folio 102: 4 symbols moved, 9 wires routed."

The jobs are every wire of the scope (§3.2), and Route's plan of the same jobs is the plan to
beat. The lead counts the wires you drew that get a new route ("9 wires are routed, 2 of them drawn by you"); the
heading "Wires you drew yourself" is a tick of its own (`layout.arrange_tick {all}`) that unticks every row under it,
or ticks them all. Such a wire's row belongs to the card even where Route alone keeps the wire as it runs (Route
keeps a drawn wire; Arrange's plan gives it a new route where that beats Route's plan): with every symbol unticked the
card can still list them, as the sample's folio 103 lists -X1031:SH/b → -103M1:PE. The history names a
`layout.apply` with symbol moves "Arrange and route" (`ARRANGE_STEP`), one
without "Route wires". A canvas fitted when the card opened fits again at the first new size of its pane after the card
is gone. The card's proposal is the whole page: a zoomed page is fitted when the card opens, and so fits into what the
Preview pane leaves; the card's figures and rows scroll with its lists inside the pane.

A tick plans again with the unticked rows and, of the wires the person drew,
every one the card does not list kept as they run (cabinet's `act_layout_arrange_tick` reads them from the page's
draft); when nothing is left to apply the card closes with `toast-arrange-none-left`.

### 7.4 The Wire tool, connecting on placement, moving

- **The Wire tool** stays as it is for the person: click a pin, click a pin, the tool finds the way; a click on
  the grid fixes a bend. A wire starts at a pin, a junction or a wire: a first click in free space is refused in
  those words (beside a pin the hint says the click missed it). Its way is `ew_drafting::route_wire`, the search of §3.6 against the occupancy of the
  page, so the tool and the Route command cannot disagree. A wire does not go round a tag that has another free
  place (the tag steps aside when the wire is stored, §5.5 rule 5), and a wire drawn to a pin that
  already has a wire may share that wire's run (§3.4). A route found between two clicks is marked `computed`; one with a fixed bend is the person's. A wire that ends
  on a wire is joined in the bevel form (§7.6).
- **Connecting on placement and on a move** stays as it is: straight wires between pins in line, shown before the
  part is set down, never changing a connection. It needs no router. The placement's toast names the wires it made
  after what it placed, "Placed -101K2 at 101-E4 and connected 13 to -101K1:14", two or more by their count and the
  first ("… and connected 3 wires: 13 to -101K1:14 and 2 more"), a terminal's by the terminal, its clamp and, where the strip's sides are told apart, its side ("… and connected BK to
  -X1041:3/b, its field side", [08](08-connections-terminals-cables.md) §6.3), and ends with the way
  to place without them ("Alt+Click or Ctrl+Enter places without connecting"); a Terminal… row shows
  every terminal it lays with the wires each would get alone, and names the wires of all its terminals. That toast has a key of its own, so the next placement's toast leaves it up, and the next
  placement that made wires adds its sentence to it.
- **A move by hand** keeps its re-solve at release: wires follow their ends, and those left broken or with more
  bends are routed (§3.2) and stored with the move. It uses `route` with those jobs. A wire whose two ends go by the
  same step keeps its shape: it is a job only where it now meets something that stayed. A turn, a mirror or a variant
  by hand routes the wires at the turned symbol's pins as Route routes a selection's, where that runs better, in the
  same undo step.
- **`ew route`** on the command line runs Route for a page or a selection (`--arrange` runs Arrange and route);
  `--dry-run` prints the plan.

Route is `layout.route` in the Connect group, and in the menu of a wire and
of a symbol; its toast lists the wires without a way and the nets whose order runs against their places. A
page-wide Route says how many routed wires it left as the person's (every wire of a file without the mark counts as
his); where routing them anew would make the page better, the toast offers Route these too…, which opens the preview
card of §7.2. The Wire
tool's dot key is `.` (`tool.wire_dot`, with a hint while the end is on a wire); the junction editor (Enter on a
selected junction) gives the dot to a junction that exists. A move's re-solve keeps every junction where its
command leaves it ([06](06-commands-connecting.md) §3.4). Paste and the grid fit route their wires on the same core and store one `layout.apply`.
`ew route` stores Route's plan; its JSON keeps the reason key `symbols` for parts. The scene draws the parting of a
shared run (§3.4): of two wires that turn away from each other there, the one turning right or down takes the bevel;
of one going on and one turning, the turning one; a run or a way on shorter than a step keeps its corner. A
symbol dropped on a shared run is refused ("two wires run here; place the symbol where they have parted").

*The straight line.* Between two ends on one line the tool takes the straight line where it crosses
nothing (`ew_drafting::route`, `crosses_nothing`): it leaves a pin end along its side and enters the other against
it, takes no turn back after a fixed bend, and on it lies no pin or junction but at its ends, no wire (along it, across
it, or meeting it but at its ends), no body but its ends' own parts' (nor a body's edge) and no text that cannot step
aside, nor along the wire's own route so far. A pin's stub and the step round a body close nothing here, as they do
to the search (§3.6): a person who draws
a rail one step over a row of pins gets it as drawn, and each tap he then draws drops down a stub onto it. Where something stands on the straight line the tool goes round, and its hint says so ("Something stands on
the straight line between these two points, so the wire goes round it"). Route keeps such a rail and its taps: no way
round costs less (§3.9).

*Never back over itself.* After a fixed bend the tool's way on runs along none of the wire so far: the
router takes the wire's route up to the bend (`route_wire`'s `before`) as a wire laid, which the way on may cross but
not run along, nor pass through its bends, so no way on runs down, back and up onto the bend's own line and along the
first leg; where no other way leads on, the wire is routed anew from
its start, as for any bend from which no clear way leads. No route the search finds, for Route or for the tool, holds
a point twice in a row or turns back along the line it came by: a debug build asserts it on what the search returns
(`search::route`, `geom::tidy`), so that the phase that would make one is found, not cleaned after it. A route put
back from the page or kept (a job without a way keeps its stored route, §3.8) is the person's or an older version's
and is laid as it stands.

### 7.5 Cards drawn from the station view

The router and the placer work with a card as it is drawn, whatever its form. "Draw on a page" draws a card as **a
low, wide box with its channel pins in one row on one edge, `CARD_PIN_PITCH` (8 steps) apart**: the upper edge for
inputs, with the card set at the foot of the drawing area; the lower edge for outputs, with the card set at its head;
a card with both gets two boxes. Stretching a box spreads its pins at one common pitch. The pin texts stay as the
program draws them on a box.

- **What a card is.** A device of the station whose part's pin map gives its channels pins: inputs are digital and
  analogue inputs, counters, IO-Link and multi-function ports; outputs are digital and analogue outputs. Its box is
  `pins × CARD_PIN_PITCH` and two steps wide, the row centred (half a step to the left), `CARD_HEIGHT` (6 steps)
  high; its other pins (the supply) stand down its left side `MARK_PITCH` apart, the lowest that far above the lower
  edge of a card of inputs and the highest that far under the upper edge of a card of outputs. The CPU and any
  device without channel pins keep their box; so does a box a person draws (the Black box tool).
- **Where it stands.** The other boxes stand from the next free place, in slot order; then each card's box takes the
  first place that keeps a gap from what the page draws, a card of inputs as near the foot as there is room and one
  of outputs as near the head, each line from the left. On its line a card of inputs takes the first place beside the
  boxes drawn with it that are no card (the controller's), a gap off, before one under them, so the supply wires
  from the head cross none of its channels. A card that finds no room waits for another page, which a toast and the
  To do list say.
- **Wide cards.** A row wider than the drawing area takes as many pins as fit, `CARD_PINS_MOST` (8) at most, a byte
  a box (a share); each further share stands on a page of its own made after the page before, at the first share's
  place, page k holding input share k at the foot and output share k at the head ([10-plc-behaviour](10-plc-behaviour.md)
  §3.6), and the toast after the draw names the card's pages.
- **A part that lays out its box** ([07](07-symbols-parts-macros.md) §2.5: a person placed its pins in the box) is
  one box as the part lays it out where it fits the drawing area, placed as a card of outputs is; so is it placed by
  Place here, with one click. A card's box wider than the area is drawn in shares, as a wide card.
- **Further boxes.** `plc.draw_station` draws a box of a card whose black-box function a page draws already as
  another drawing of it when none of its pins is drawn yet, which also gives a card with inputs and outputs its two
  boxes in one step.
- **Why 8 steps.** A sensor with its tag and address is six to seven steps wide, so at a smaller pitch no row of
  devices can stand in line with a card's channels and every wire steps; at 8 steps a device stands over each pin,
  and a card of eight channels (66 steps) still fits beside the controller's box at the head of an A3 sheet. The
  price: a card of sixteen channels does not fit one A3 page, and a card of inputs, which is set at the foot from the
  left edge, finds no room on a page where a symbol stands within two gaps of the foot (the To do list then offers
  another page). The pins of a card at the head and one at the foot stand on columns two steps apart where the
  controller's box is not a whole number of pitches wide; the command draws them so, and Arrange and route steps the
  card aside (§4.4), for a card the person drew as well.

**The starter symbols' slots.** The starter symbols that have a pin leaving upward (not the terminals, the earth
symbols and the valve solenoid) carry the tag right-aligned one millimetre left of their graphics with its foot one
step under the upper pin, then the PLC address, make, type, rating, function text and cross-reference line under line
6 mm apart (a coil's contact list last): 4 mm on the QET grid, which scales places and not texts, as in the reference
set; there the lines are one block, on the native grid each line is placed alone. The interruption point and the
supply mark have their name in line with the wire, so that marks stack two steps apart; the interruption point's two
forms keep their cross-reference under the arrow: under the wire on the wire's side, a wire that turns at once (a
supply mark's drop) ran through it. The text placer has two places for this: a part's right corners stand beyond its
pin numbers, and a mark's cross-reference may stand centred under or over its arrow.

### 7.6 Joining wires: the bevel by default

A wire that ends on a wire is joined in the **bevel form** by default: in the Wire tool, in the interruption-point
tool, and wherever a command joins a wire to a wire. The dot is there on request: a key while the tool's end is
on a wire, and the Form row of the junction's Properties (`junction.edit`).

**What this changes in the wire list.** The form of a junction says how the shop wires
([06](06-schematic-editor.md) §3.5). A dot is a star: every branch is a wire of its own from the terminal where
the potential arrives, so that one terminal carries them all. A bevel is a chain: the wires run from terminal
to terminal in the junction's sequence, two on each terminal between the first and the last, and the bevel shows
which terminal carries two (the one it leads into). So a tap drawn in a new drawing gives as many wires as
before with other ends: a potential looped from device to device, where the star gave several wires on the
feeding terminal. The junction's Properties show the wires it produces, and the sequence can be
reordered there.

**Drawings made before keep their junctions as stored.** The default is written into a junction when it is
made; it is never read into a junction that exists, and a junction stored without a form reads as a dot, as
before. Importers keep what their source says. The layout draws both forms and changes neither (§2.3).

---

## 8. One router, one text placer, one measure

There is one router, one text placer and one measure: `ew_drafting::route`, `ew_drafting::settle_labels` and
`ew_drafting::measure`, read through `Session::page_draft` and stored by `layout.apply`; Route is `layout.route` (§7.2).

**As ADR-0033 decided:** a stored route is the drawing and no reader routes; a route is the full vertex list; an
unrouted wire is a dashed line and is reported; commands store and never route; the two forms of the interruption
point; connecting on a move.

**The checks.** EW-CORE-067, -068, -069, -070, -072 and -073 read the measure; -068 allows a shared run (a run from
the pin of both wires while both go the same way, §3.4). EW-CORE-074 "Wires meet without joining" (F6), -075 "Text on
a text", -076 "Text on a symbol" and -077 "Symbol on a symbol" (F7, a conflict warning) are rows of
[15](15-checks-revisions-collaboration.md) §4.2. EW-TERM-006 is unchanged. `ew route` stores `layout.apply`.

### 8.1 What is left out

- **Turning or mirroring a part,** spreading a circuit over the sheet, writing headings.
- **Proposing interruption points** for a wire with no good way (D-5): the plan names the wire; the person
  splits it.
- **Moving a part to another page,** or making pages.
- **Settings** for the numbers of §1.5, and kept places for the texts that belong to no symbol's slot (§5.5).

---

## 9. Proof

### 9.1 The pages

1. **Seven fixtures in the repository,** built in code in `ew-drafting`'s tests after the kinds of §1.4, with
   invented devices: supply and power (three feeders under four rails that run from marks at the left to marks
   at the right), control circuit (four paths between two trunks, with a holding branch and contact lists), PLC
   inputs (a card row at the foot, eight signals from a staircase of marks, and the same with four devices over
   terminals), PLC outputs (a card row at the head, eight loads over one trunk), bus layout (a line of four
   stations and a switch), pneumatic circuit (a valve terminal with two actuators and a service unit),
   distribution (two terminal strips with stacks of marks). Each exists in two states: **untidy** (the parts shifted off their lines by a fixed pattern, two of them on the wrong side
   of their pin, every wire unrouted) and **as wired by hand** (parts in place, routes drawn as a person would).
   Beside them, small pages that each state one property of a kind (§9.3 row 4): a strip with scattered marks, a
   potential wired from pin to pin, a card with field devices through terminals and a supply terminal, a valve
   terminal with two cylinders through flow controls, a part wired by a hairpin.
2. **A full sheet:** generated in the test: twelve feeders and forty control paths on one A3 page, about 300
   wires.
3. **The private pages,** measured outside the repository by whoever holds them: the pilot user's supply page,
   and the pages of the person-like test runs of each kind.

### 9.2 The measures, before and after

For each page `ew layout` prints faults, unrouted wires, cost, crossings, bends, wires straight, turn-backs,
detour and labels moved. The tests hold:

- every fixture, untidy, after Arrange and route: no fault, no unrouted wire, no turn-back, no wire across a
  text, no text on a text; every wire between two pins that face each other is straight; every net with three or
  more taps is a trunk with straight drops;
- every fixture, as wired by hand, after Route: an empty plan (nothing better is found), and after Arrange and
  route: an empty plan;
- the full sheet: Route and Arrange and route end, with no fault.

The private pages are measured outside the repository: no page worse in any figure.

### 9.3 The tests of each part

No test pins the total of a growing set, a generated name or a path; each states a property of a small page.

| Row | Part | Tests |
|---|---|---|
| 1 | the text placer (§5) | Two parts whose tags' first places overlap (including flush contact and 1–2 tick overlaps): both tags are clear. A wire across a tag's first place (including a pin's wire): the tag slides clear rather than crossing the wire. A wire number on a short segment slides off the midpoint before collapsing, and a T-split trunk or chained bevel drop prints its lead wire number once. Horizontal and vertical cable marks stagger core designations at 1–2 step pitch and keep core boxes out of `m.line` so `CableTag` and `CableType` settle clear. A moved text and a box's pin texts are where they were. A page stands still (§5.5): on a page whose texts stand off their first places, a symbol, a wire or a text added clear of them moves none of them, and the newcomer's own text gives way; a wire through a kept text sends its block to its first clear place, and to none where none is clear; the wire taken away, the text is back at its symbol's own place; a longer tag left of its symbol grows to the left; a drag moves one line of a block; a turn forgets the kept places, and Undo gives back the page as it printed. The measure counts a turn-back on a wire drawn round a caption. The name of a mark stacked under another stands in line beyond its arrow, and a mark alone keeps its author's place |
| 2 | the net router and its trunks (§3.4) | A potential wired from pin to pin over three parts is one line with two drops. A T junction moves onto the trunk and keeps its three wires and its sequence. A wire the person shaped is in no page-wide plan; a broken one is, flagged. The same page with its lists shuffled gives the same plan. A plan never changes which pin a wire ends at. A junction with two drops stands over one of them and its net has no fault. A tap may stand on a line across between a pin and the pins that face it |
| 3 | the tracks (§3.5) | Two-pole device over a two-pole device of another pitch: one pole straight, one step, no crossing. Five sensors over pins two steps apart: five wires step in and none crosses |
| 4 | the placer (§4, §1.6) | A sensor below a card whose pin faces up stands above it after the run. A circuit that stands above the trunk that feeds it stands below it after the run; an actuator below its valve stands above it. Two circuits whose drops cross change places, two whose drops do not cross keep theirs. A part with no wire does not move. `rules_kept` holds on every plan. A second run gives an empty plan. Unticking one part gives a plan in which it has not moved and nothing overlaps. One Undo restores every place and route. The marks of a strip, scattered, stand in stacks and their wires nest: one corner each, none crossing. The parts a potential feeds from pin to pin stand level under one rail. Field devices stand in a row over their terminals, the terminals in line over their pins, the supply's riser beside the row: no crossing. On a valve terminal the cylinders stand above in the valves' order, the service unit below, no tube crossing. A part wired by a hairpin stands at its host, off the pin's line. A strip is one row for A4, a hairpin is not bound by E4, and a chain may take the chain gap and open by a row's pull and no more. When every row of the preview is unticked the toast says that nothing is left to apply |
| 5 | keep in place (§2.4) | A locked part is in no plan; it is a host for the others |
| 6 | the guides (§6) | A pointer 0.7 step from an In-line guide's line puts the part on it; 0.8 step does not; with Alt neither guide nor nudge |
| 7 | cards drawn from the station view, and marks (§7.5, §5.3) | An input card drawn from the station view has every channel pin on its upper edge, `CARD_PIN_PITCH` apart. Two marks of the starter library stack two steps apart without their texts meeting |
| 8 | one number for a grid position (§2.1) | On a page of the QElectroTech grid a pin's point equals `Grid::at` of its position |
| 9 | the points of a move (§6.1) | On a page built in the test: a point whose first place pushes a strip's tag onto a terminal's name takes the next place where both read; a page that is as good as before is read once and changed nowhere; one with no clear place ends, no worse than it began, and the outcome counts its new faults in both languages. A core cut on the far side of its cable's mark still crosses it and prints its name there, with the arrow off the mark, also where a place past the mark is clearer. A cable moved whole takes its mark along, to a page that is there and to a new one, one moved with one end is marked on both pages, and a core on a page whose wires have no route is said and named. A second wire of one pin prints its number clear on the page reached. The same for a tube and for a move to a new page. One Undo gives back both pages as they printed; the preview's page is the page Apply makes. A session that holds texts and one that holds none both keep the page's faults where they were |

### 9.4 A person-like test run

A run is told, in a person's words and with no word about the router: "Draw this supply page and this input page
from the list of devices and connections. Put the parts roughly where you think they belong; do not line them up.
When a page looks untidy, use what the program offers to tidy it. Say what you expected each button to do before
you press it, and afterwards whether you can find every device again." The run is judged on whether it finds the
two buttons without being told, whether it accepts the preview, how many parts it then moves by hand, and the
page's figures at the end.

### 9.5 What the cost grows with, and where the work is bounded

Not measured: no timing test goes into the repository.

- The text placer: labels × places × the things near a place (a grid of buckets over the page).
- The placer: one run of the router over the page for every plan it weighs. A run weighs the whole arrangement,
  at most `BRANCHES` trees, at most twice `BRANCHES` plans without or with one branch, and at most `BRANCHES` more
  for the price; a press makes at most `ROUNDS` runs. Setting the arrangement: relations and a sort per row; for
  each tree at most `ANCHORS` anchors, each with at most 4 × `REACH` steps of its root; the text placer once per
  row and per pitch of a stack, on a page of those parts alone; the trees are set again for each unit found in the
  way, `RESETS` times at most after the first (`RESETS` + 1 settings). On a page where a card would step along its edge the whole run is made three times
  (§4.4). So the work of a press grows with the wires of the page times a bounded number of
  plans, and with the number of trees times the steps tried for each.
- Trunks: nets × candidates (a handful) × taps. Tracks: per channel a sort of its wires.
- The search: per remaining wire, the nodes of its area (at most `MAX_NODES`, five states each) times a
  logarithm; areas grow from the ends' box only when no route is found; `PASSES` passes.
- The occupancy is built once per run and changed per wire, not rebuilt per wire.
- The points of a move (§6.1): four readings of each page of the move (before it, with the planner's first choice,
  and once more before and after for the count), one more where a mark may lie the other way, and at most 300 more of a
  page that has new faults; each reading is the text placer and `measure` once.

On a full sheet the search has the most work; the straights, trunks and tracks take most wires away from it, so no
wire is searched against every other.

---

## 10. Libraries

None is added. `petgraph`, `pathfinding` and `rstar` would fit by licence, but the page is small, the search exists,
and a bucket grid serves the text placer; `rust-sugiyama` is not used because the placer is not a layered layout.
Nothing is ported from libavoid, ELK or OGDF.

---

## 11. Where this design is unsure

1. **Only the texts an edit would have moved are kept** (§5.5). It leaves old pages and their files alone; it means a
   free text can stand elsewhere after an upgrade of the placer, as before. If that turns out to matter, the step that
   keeps a would-be mover can keep every text of a changed page, and no rule here changes. The other doubt is rule 6: a
   text that goes back by itself is still a text that moves by itself, in view of the thing just taken away.
2. **Shared runs** (§3.4). They follow the reference drawing's notation and make pin-to-pin potentials readable,
   but a reader must take the bevel as "two wires part here". If that is misread, the fallback is hops on their
   own tracks, which the tracks of §3.5 already give.
3. **One arrangement and its parts are weighed, not every arrangement** (§4.7). The placer proposes one
   arrangement from the pins and routes it, its trees, and it without or with one branch. Where a page would gain
   only by two changes that each lose alone, or by an order of its circuits that the trees' steps do not give, the
   plan is missed and Route's is offered: a good arrangement can be missed, never a bad one taken. The price of a
   move (2 per part) is a first value; it counts a part, not its distance. A page wired against its symbols
   (§4.8) gets Route's plan and no move; wires that have to go round their own card are nested by the router as
   rings (§3.5).
4. **The weights** (§1.2) are first values. The text weight is one number for a wire across a text, where a rule of
   thumb would need two; the private pages named in ADR-0033's amendments are its test.
5. **The rules of §1.6 are few on purpose.** They say what binds on every page of a kind. What a draughtsman
   also does (the loads at the foot of the sheet, like circuits drawn alike) is left to the measure and the
   person; a rule is easy to add when pages show the need. A part whose role the adapter cannot tell is bound
   by the general rules only, except that a one-pin end symbol that is no mark stands beside the pin it is wired to
   on a short hook, as an earth symbol does.
6. **No readability study of circuit diagrams exists** (research §9): the ranking of crossings, bends and length
   comes from general graphs and from the trade's practice.
7. **Bevels by default** (§7.6) make every joint of a new drawing a chain in the wire list. It is the pilot's
   choice and the trade's notation; a user who wires in stars asks for the dot each time, until a setting is
   wanted.
8. **The reference set is one hand.** The defaults taken from it (two steps between wires, five between devices)
   and the card pitch of §7.5 are constants, and a second user may want settings.

