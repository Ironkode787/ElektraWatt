<!-- file: tools/blind/tasks/selftest-visual/task.md -->
# The visual self-test task

This task is for the harness, not for an agent. A scripted agent (`agent.jsonl`) plays the part of a play-tester and
calls the run's copy of the harness exactly as a real agent would, through `«run»/bin/xtask blind`, in a visual run: it looks at the
start frame, opens the symbol picker with a click, types a filter and chooses the normally open contact with Enter,
places two contacts with two clicks on page 101, zooms into the frame to read their tags and logs a friction entry
about it, sends a Redo that the product refuses and an Undo and Redo that it does, tries an action line and a text look
(both refused by the harness), hovers for a tooltip, selects the two contacts with a drag, deletes and restores them,
zooms with Ctrl and the wheel, saves with Ctrl+S, fits the page with the short form of `do`, and files the
play-tester's hand-back.

Run `selftest-visual` is a `free` run with the caps 150 turns, 1000 inputs, 200 looks and 50 harness
refusals. The prelude creates the new project and the page; the epilogue of `stop` describes page 101, saves nothing
(the scripted agent saves its own work) and quits.

`cargo xtask blind selftest-visual` runs it twice, with the session keeper and with `--stateless`, blesses the first run
as the recording `tools/blind/recordings/selftest-visual/` (`replay = "check"`, the inputs, the dispatched actions and the
frames' hashes, never the PNGs) and replays that recording twice without painting; on Windows it paints the frames once
more and reports how many differ from the recording's hashes (R4, a report). A change of the window that breaks the
recording (a moved button, a new dialog) is repaired by running the visual self-test again in the same change; the
coordinates of `agent.jsonl` are read off its frames.

<!-- file: tools/blind/HELP-VISUAL.md -->
---
prompt: blind-help-visual
version: 5
---
# The harness: how to work with it (a visual run)

You work with ElektraWatt through one program, `«run»/bin/xtask blind`, and nothing else. You see the program's window as pictures,
one after every batch of inputs, and you act on it with the mouse and the keyboard, as a person at a desk would. You
get no text description of the window: everything the window says reaches you as pixels. `«run»/bin/xtask blind help` prints this
text and nothing more.

## The commands

| Command | What it does |
|---|---|
| `«run»/bin/xtask blind do selftest-visual -` | A batch of 1 to 12 inputs, one JSON object per line on standard input: `{"input":"click","x":412,"y":96}`. |
| `«run»/bin/xtask blind do selftest-visual <input> [key=value ...]` | One input in short form: `«run»/bin/xtask blind do selftest-visual click x=412 y=96`, `«run»/bin/xtask blind do selftest-visual key chord=ctrl+s`, `«run»/bin/xtask blind do selftest-visual type text=Pump`. |
| `«run»/bin/xtask blind look selftest-visual` | The window as it is now, painted again without any input. |
| `«run»/bin/xtask blind look selftest-visual --zoom <x> <y> <w> <h>` | A region of the window (frame pixels, at most 768 × 497, inside the frame) painted twice as large, to read small print. A zoom is a picture only: its pixels are never coordinates for an input. |
| `«run»/bin/xtask blind note selftest-visual "patience <0-10> flow <0-10> <text>"` | The note of your last turn. |
| `«run»/bin/xtask blind friction selftest-visual --severity <s> --category <c> --wanted "…" --expected "…" --saw "…" [--frame <name>] [--region <x>,<y>,<w>,<h>] [--workaround "…"]` | One entry of the friction log (see below). |
| `«run»/bin/xtask blind handback selftest-visual -` | Your hand-back on standard input; it ends the run. |

`do` prints exactly one line, `frame frames/t<turn>.png`: the picture of the window once your batch has settled. `look`
prints the path of the picture it painted. The pictures are PNG files in the folder `«run»/frames`; open each one and look
at it before you decide what to do next. `frames/t0000.png` is the window before your first input.

## The picture and the coordinates

The picture's size is stated at the end of this text, at the start of the run; usually it is 1920 × 1108 pixels. The top
strip (28 pixels in the usual picture) is the window's title bar (the project's name, and a `*` while there are unsaved
changes); clicks there do nothing. Everything below it is the window. Coordinates are whole pixels of the picture as it
was painted, `x` from 0 (left) to the width less one and `y` from 0 (top) to the height less one, the title bar
included: to click a button, read its centre off the picture and send those two numbers. They are never a share of the
picture or a place on a scale of 0 to 1000, for `x` and for `y` alike: if your reader hands you the picture smaller, or
gives places on a scale of its own, convert both numbers to the picture's pixels with the size stated at the end. A
check: the status bar's text stands about 14 pixels above the picture's bottom edge; if you read it at a `y` far from
the height, your numbers are on another scale. Read detail with `look --zoom`, whose regions are at most 768 × 497
pixels.

## The inputs

| Input | Members | What it does |
|---|---|---|
| `click` | `x`, `y`, `button` (`left` when left out, `right`, `middle`), `mods` (`ctrl`, `shift`, `alt`, joined by `+`) | Moves the pointer there, presses and releases the button. |
| `double_click` | `x`, `y`, `mods` | Two clicks in quick succession. |
| `right_click` | `x`, `y`, `mods` | A click with the right button. |
| `drag` | `x`, `y`, `to_x`, `to_y`, `button`, `mods` | Presses at the start, moves in a straight line, releases at the end. |
| `scroll` | `x`, `y`, `dx`, `dy` (lines, -20 to 20; one of the two at least), `mods` | Turns the wheel with the pointer there; `dy` above 0 scrolls down. With `mods: ctrl` it zooms where the window zooms. |
| `type` | `text` (1 to 200 characters, no line breaks or tabs) | Types the text into whatever has the keyboard. |
| `key` | `chord` (`ctrl+s`, `enter`, `escape`, `f2`, `shift+tab`, `delete`, `arrowdown`, …), `repeat` (1 to 20) | Presses and releases the keys, `repeat` times. |
| `hover` | `x`, `y` | Moves the pointer there and leaves it; a tooltip needs a `hover` and then a `wait` of about 600. |
| `wait` | `ms` (100 to 5,000) | Lets time pass (tooltips, messages that fade). A batch waits at most 10,000 ms in all. |
| `answer_open` | `path` (a file of your work folder, such as `plan.xlsx`) | Shows nothing by itself: the next time the program asks for a file to open (an import, an image, an archive), it gets this one. Send it before the click that asks: `«run»/bin/xtask blind do selftest-visual answer_open path=plan.xlsx`, then the click on Import…. |

The pointer stays where your last input left it, so the next picture shows what it hovers over. A batch is sent in full:
an input that does nothing does not stop the ones after it, so keep a batch short when you are not sure what a click
will do, and look at the picture before you go on.

**Pins close together.** A click on a page takes the connection point nearest the pointer, so where pins stand a few
pixels apart (a card's or a strip's row) a click a little off takes the neighbour. Before such a click, `hover` there,
`wait` about 600 and look with `--zoom`: the point the click will take wears a blue ring, and its tooltip names it
(`-201K1-Q1:1 · …`). Click at the same place when it is the one you mean.

**What the system does for you.** You have no file dialog of your own: when the program asks the system for a folder or
a file name, the answer is given for you, always inside your work folder. A new, opened or saved project is the folder
`project`; an exported PDF is `project.pdf`; a file to open (an import, an image, an archive) is the one an
`answer_open` named before it (each names one file, for one choice), and without one the choice is cancelled; an
import from PLC software takes the file you exported to PLC software before (without one it is cancelled); a link to a
web page does not open. A finding cannot be waived in a run: the program takes a waiver from a person at the window only. You have no clipboard from outside the program, cannot drop files on the window and cannot resize it.

If you close the program (its own quit command, or the window's close), the run ends: `do` then prints
`harness: the application has closed`, and you file your hand-back.

## A turn

A turn is one `do` call. Before the next `do` you give exactly one note: `patience` and `flow` are scores from 0 to 10
(10 is calm and smooth), followed by at most 1,200 characters: what you expected, what you saw, how it felt. `look`
calls need no note, but you may make at most 3 between two `do` calls.

Three notes in a row with patience 2 or less, or five with flow 2 or less, end the run; you then file your hand-back.
The run also ends at its caps: 150 turns, 1000 inputs, 200 looks and 50 refused calls. They are
counts, never times: take the time you need to look.

## Time and messages

Time passes between your turns as it would for a person: each picture you get counts as about four seconds of the
program's time, the time a person takes to look at the window and act. A `wait` adds the time it asks for; a `look`
adds none.

A message that appears in the window's top right corner stays for about eight seconds, about two turns, and then
leaves. It is not lost: the bell at the right end of the status bar shows how many messages there are, and its list
holds each one with what it offers (Undo and the like), usable as long as it can still run. So read a message in the
turn it appears, and open the bell's list when you want one back. A message that has left is no fault to log; one you
cannot find in the list is.

## What the harness refuses

A refused call sends nothing to the program and counts against the refusal cap. The texts are:

- `harness: in a visual run you act with the mouse and the keys`: a line that is not an input.
- `harness: a visual run has no text view`: `look` with anything but `--zoom`.
- `harness: line <n>: <what is wrong>`: an input with a missing or wrong member, a coordinate outside the picture
  (`` `x` is outside the frame (0 to 1919) `` in the usual picture), an unknown key or input.
- `harness: a batch has 1 to 12 inputs`, `harness: a batch waits at most 10000 ms`, `harness: look cap per turn`,
  `harness: note required for turn <n>`.

## The friction log

Log a friction entry **every time** you are unsure, confused, surprised or stuck, have to guess, open the user guide,
or work around something, at that moment and not afterwards. The note keeps the two scores and your mood; the friction
entry keeps the facts. An entry needs:

- `--severity`: `blocker` (you could not go on), `confusing` (you did not understand), `annoying` (it cost you inputs or
  patience), `cosmetic` (it looked wrong but did not stop you).
- `--category`: `discoverability` (you could not find how to do it), `feedback` (you could not tell what happened),
  `layout-legibility` (you could not read or tell things apart), `wording` (the words misled you), `flow-dead-end` (you
  got into a state you could not leave), `behaviour-bug` (it did something wrong), or `missing-feature` (the program
  cannot do what the job needs, as far as you can tell).
- `--wanted`, `--expected`, `--saw`: what you wanted to do, what you expected to happen and what you saw or did
  instead, each at most 400 characters.

The entry refers to the newest picture unless you name another with `--frame t0007`; `--region x,y,w,h` marks the place
in it, in picture pixels. `--workaround` says how you got round it, if you did. The log takes at most 300 entries and
cannot be edited; it needs no note and is not a turn.

The user guide is in the folder `book/` of this run (HTML), as a real program's manual would be. You may read it at any
time; each time you open it because the window did not tell you what to do, log a `discoverability` entry first. A
guide link in the window (Guide, a "?" button, F1) opens no browser here: a toast names the page's file under `book/`
("The guide's page: book/how-to/plc-workspace.html"), which you can read.

## The hand-back

Eight headings in this order, each a line that starts with its number and title:

1. Keep or drop
2. Where it lost me
3. What the tool is
4. Broken
5. My design against the brief
6. Flow chart
7. Good
8. What I could not read

The harness checks the eight headings; the content is yours. Filing it ends the run.

This run's picture is 1920 × 1108 pixels: `x` from 0 to 1919, `y` from 0 to 1107; the title bar is the top 28 pixels.

