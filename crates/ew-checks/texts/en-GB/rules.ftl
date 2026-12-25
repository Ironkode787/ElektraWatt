# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The rule messages in en-GB (doc 15 §3.8): the mandatory language and the fallback of every other.
# Every registered rule has `rule-<id lower case>` with `.title` (the catalogue title) and `.hint`. A rule whose
# findings carry arguments also has the message's value, which renders the finding's message byte for byte. An
# integrity rule of opening a project (`INTEGRITY`) has its `.title` and `.hint`, since its findings reach the Messages
# pane.

## EW-CORE: integrity, pages, cables, parts, interruption points, texts, the rule system

rule-ew-core-001 =
    .title = Manifest damaged
    .hint = Save the project to write a new manifest, or take either side's version from git.

rule-ew-core-002 =
    .title = Mixed generation
    .hint = Restore the project's files from one save (git, the sync client or a backup), or replay a crashed session with ew recover.

rule-ew-core-003 =
    .title = Listed file missing
    .hint = Restore the file from git, the sync client or a backup, or let a cloud folder finish downloading and open the project again.

rule-ew-core-004 =
    .title = Orphan file
    .hint = Compare the file with the project, merge what you need as an external change, then delete the file.

rule-ew-core-005 =
    .title = JSON syntax error
    .hint = Repair the project with ew fmt --repair, or correct the line in a text editor.

rule-ew-core-006 =
    .title = Git conflict markers
    .hint = Resolve the conflict in git, or settle its conflict records with ew merge resolve.

rule-ew-core-007 =
    .title = Schema violation
    .hint = Correct the line in a text editor by the format's reference, or restore it from git.

rule-ew-core-008 = { $form ->
        [duplicate_number] { $module } holds a second channel numbered { $number }; the module keeps one channel per number, so this one prints nowhere
        [channel] channel { $channel } belongs to { $module }, which is not a PLC module; delete the channel or make { $module } a module again
        [end] a line ends at { $device }, at a pin it does not have: the line is not drawn; delete it and draw it again
       *[form] folio { $page }: { $names ->
            [both] the frame for page type { $type } names form copy { $type_copy }, and the default frame names form copy { $default_copy }
            [type] the frame for page type { $type } names form copy { $type_copy }
           *[default] the default frame names form copy { $default_copy }
        }, which the project does not hold; the page takes the next frame
    }
    .title = Dangling reference
    .hint = Restore the referenced record, or remove the reference with the quick fix.

rule-ew-core-009 =
    .title = Duplicate record ID
    .hint = Delete the extra line in a text editor, or give its record a new ID where both are wanted.

rule-ew-core-010 =
    .title = Record in the wrong file
    .hint = Save the project: the save moves the record to its file.

rule-ew-core-011 = { $form ->
        [file] { $file ->
            [page] the file of folio { $name }
            [layout] the layout file of { $name }
            [a-layout] a layout file
            [a-page] a page file
            [import] an import's file
           *[path] { $name }
        }: the merge could not read { $side ->
            [ours] ours
            [theirs] theirs
           *[other] one side
        }; its lines are held in a conflict record
       *[record] { $target ->
            [project] the project
            [device] device { $tag }
            [page] folio { $page }
            [function] a function of device { $tag }
            [connection-on] connection from { $from } to { $to } on folio { $page }
            [connection] connection from { $from } to { $to }
           *[other] { $kind }
        }: { $side ->
            [ours-deleted] ours deleted it and theirs changed { $members }
            [theirs-deleted] theirs deleted it and ours changed { $members }
           *[differ] ours and theirs differ in { $members }
        }
    }
    .title = Conflict records present
    .hint = Take ours or theirs for each conflict with ew merge resolve, or delete the record that conflicts.

rule-ew-core-012 =
    .title = Structural invariant violated
    .hint = Let the next change of the record restore the invariant, or restore the file from git.

rule-ew-core-014 =
    .title = Library copy modified
    .hint = Embed the copy again from the library, or keep the change on purpose.

rule-ew-core-015 =
    .title = Asset missing
    .hint = Import the asset again or restore the file from git, and delete the damaged file.

rule-ew-core-016 =
    .title = Data from a newer format
    .hint = Open the project in the newer ElektraWatt that wrote it, or upgrade ElektraWatt.

rule-ew-core-017 =
    .title = Malformed known variant
    .hint = Enter the value again in Properties, which shows the raw value.

rule-ew-core-018 =
    .title = Unknown derivation profile
    .hint = Open the project in a build that ships the profile.

rule-ew-core-019 =
    .title = Reader limit exceeded
    .hint = Split or repair the file outside ElektraWatt, and check where the project came from.

rule-ew-core-021 = folio { $page } lies outside the folio range { $from }–{ $to } of section { $section }; renumber the page or move it to the section whose range holds { $number }
    .title = Folio outside its section
    .hint = Renumber the page into its section's folio range, or move it to the section that owns the range.

rule-ew-core-022 = folio { $page } is printed by { $count } pages ({ $kinds }); give each page its own folio
    .title = Folio collision
    .hint = Give one of the pages another folio; two pages never share a folio.

rule-ew-core-023 = folio { $page } overrides the project description in its title block with “{ $text }”
    .title = Title-block override
    .hint = Remove the override to print the bound project value again, or keep it if the page needs its own text.

rule-ew-core-025 = the table of contents did not settle its page count; it uses { $pages } pages and its last page lists every remaining row
    .title = TOC fixpoint not reached
    .hint = Shorten the generated table of contents or its page entries so that its page count settles.

rule-ew-core-026 = { $family ->
        [terminal_diagram] strip { $device } is in no terminal diagram
        [cable_overview_diagrams] cable { $device } is in no cable overview and diagrams
       *[plc_overview] PLC station { $device } is in no PLC overview
    }: no report block of that kind covers it; add one or include it
    .title = Report coverage gap
    .hint = Add a report block of that kind, or exclude the records from the report on purpose.

rule-ew-core-027 = the list on page { $list } prints { $pages } outside the page range { $from }–{ $to } of section { $section }; widen the section's range or start the list on an earlier page
    .title = List page outside its section
    .hint = Widen the section's page range in Edit section…, or give the list an earlier First page, so its pages fit.

rule-ew-core-028 = title page { $page } prints empty cells: { $cells }. Fill them in with Title block fields…
    .title = Empty cells on the title page
    .hint = Title block fields… lists what the title page prints; a field typed there fills its cell on every page.

rule-ew-core-031 = core { $core } has the colour { $colour }: { $codes } is not an IEC 60757 code or a company code of the colour profile
    .title = Invalid core colour
    .hint = Choose a colour code of the core colour standard, for example BN instead of BR.

rule-ew-core-032 = core { $core } { $form ->
        [foreign] is not a core of the cable part { $part }
       *[differs] differs from the core { $def } of the cable part { $part }: { $colour ->
            [yes] { $sep_colour }colour { $colour_core } ≠ { $colour_part }
           *[no] {""}
        }{ $csa ->
            [yes] { $sep_csa }cross-section { DECIMAL($csa_core) } ≠ { DECIMAL($csa_part) }
           *[no] {""}
        }{ $kind ->
            [yes] { $sep_kind }kind { $kind_core } ≠ { $kind_part }
           *[no] {""}
        }{ $pair ->
            [yes] { $sep_pair }pair { $pair_core } ≠ { $pair_part }
           *[no] {""}
        }
    }
    .title = Core differs from the part
    .hint = Use the core as the cable part defines it, or choose the part that has this core.

rule-ew-core-033 = { $cable } has no length yet: type it in its Properties, or route the cable in the layout
    .title = Cable without length
    .hint = Type the length in the cable's Properties, route the cable in the layout, or choose a cable part with a fixed length. It is an error only in the check for delivery.

rule-ew-core-034 = { $form ->
        [field] the { $count ->
            [one] wire
           *[many] wires
        } from { $inside } to { $outside } { $count ->
            [one] is in no cable: { $wires }; make it a core of one
           *[many] are in no cable: { $wires }; make them the cores of one
        }
       *[external] the external connection { $far ->
            [unknown] from a place not known to { $inside }
           *[known] { $connection }
        } has no cable: { $count ->
            [one] wire { $wires } is
           *[many] wires { $wires } are
        } not a cable core; add the cable and assign its cores
    }
    .title = External connection without cable
    .hint = Add the cable that leaves the location and assign its cores to the wires.

rule-ew-core-036 = core { $core } is assigned to { $count } wires ({ $wires }); a core carries one wire
    .title = Core assigned twice
    .hint = Assign the core to one connection only, or use another core of the cable.

rule-ew-core-037 = shield { $core } is connected at neither end; connect it at one end or both
    .title = Shield not connected
    .hint = Connect the shield to an earthing point, or mark it as not connected on purpose.

rule-ew-core-038 = { $cable } { $by ->
        [tick] is ticked Pre-assembled
       *[length] takes its length from its part, as a pre-assembled cable does
    }, but its part { $part } is sold by the metre: it is not cut, and no gland and no ferrules at its sensor are listed for it
    .title = Pre-assembled cable from the reel
    .hint = For a cable from the reel, take the tick Pre-assembled off and type its length. For a cable whose maker made the ends, choose its own part, sold by the piece.

rule-ew-core-041 = { $device } has no part, so the parts list cannot order it. { $form ->
        [lead] Choose one in its Properties (Part), or, if the cable comes with { $of }, tick Pre-assembled.
       *[device] Choose one in its Properties (Part).
    }
    .title = Device without part
    .hint = Open the message: the device's Properties open. Choose its part there (Part), from the library or a part of your own.

rule-ew-core-042 = part { $part } of { $device } has no { $missing ->
        [description] description
        [manufacturer] manufacturer
       *[both] description, no manufacturer
    }
    .title = Incomplete part data
    .hint = Complete the part's data in the library and update the embedded copy.

rule-ew-core-043 = placeholder part “{ $part }” (part number TBD) is used by { $users }; choose the part before release
    .title = Placeholder part
    .hint = Replace the placeholder with the real part before the release.

rule-ew-core-044 = { $form ->
        [bus] { $end ->
            [connector] a connector
            [device] a device:{ $port }
            [ip] end { $port }
            [segment] a segment end
           *[named] { $port }
        }: the station address is TBD; enter it before release
        [start] { $module }: the { $which ->
            [input] input
           *[output] output
        } start address is TBD; enter it before release
       *[channel] { $module }: the address of channel { $number } is TBD; enter it before release
    }
    .title = Open Tbd value
    .hint = Enter the value that is still marked TBD before the release.

rule-ew-core-045 = { $form ->
        [pins] { $device } has { $count } contacts with the same pins { $pins }: a wire at one of them is listed at the other too. Give each contact pins of its own.
       *[count] { $device } uses { $need_no } NO, { $need_nc } NC, { $need_co } changeover contacts; its parts have { $have_no } NO, { $have_nc } NC, { $have_co } changeover
    }
    .title = Auxiliary contacts exceed the part
    .hint = Remove contacts from the drawing, or choose a part with enough main and auxiliary contacts. Two contacts with the same pins: choose a part, which gives each contact its own, or type other pins in Properties ▸ Connection points.

rule-ew-core-047 = { $form ->
        [cable] { $device } connects nothing: no wire is on its cores, and the lists still count it. Put wires on its cores, or delete it.
       *[device] { $device } is not drawn on any page, so its tag shows ? where the page number belongs{ $part ->
            [yes] , and the parts list still counts it
           *[no] {""}
        }. Draw it on a page, or delete it if it is not needed.
    }
    .title = Device not drawn or not connected
    .hint = Open the message: the device's Properties open. Place it on a page from the Devices list (drag it onto the page), or delete it. For a cable, put its cores on wires (Draw ▸ Connect ▸ Connect cores…), or delete it.

rule-ew-core-085 = { $device } names the variant { $variant }, which { $part } does not hold
    .title = Variant not in the part
    .hint = Choose a variant the part holds in Properties ▸ Parts ▸ Variant; the lists print the part until then.

rule-ew-core-048 = { $device } is covered by { $form ->
        [covered-twice] { $count } order codes of { $assembly }; its parts would print { $count } times
       *[uncovered] no order code of { $assembly }; the assembly BOM lists its own parts beside the configured products
    }
    .title = Order codes do not cover the children
    .hint = Add the missing children to an order code of the assembly, or remove them from the assembly.

rule-ew-core-051 = interruption point { $name } { $form ->
        [no-cp] has no connection point; it pairs with nothing
        [target] at { $at } is a target without a source: place its source where the potential leaves, or turn this mark into the source
        [source] at { $at } is a source without a target: place a target where the potential arrives, or turn this mark into a target
       *[unpaired] has no partner; its wire stays open-ended
    }
    .title = Unpaired interruption point
    .hint = A potential comes from one source and goes on at its targets, each a point of the same name: place the one this mark lacks, or change its Direction in Properties.

rule-ew-core-052 = interruption point { $name }: { $form ->
        [flagged] { $count } points are flagged as star source; keep the flag on one of them
       *[sources] { $count } source points and no star source; set all but one to target, or flag one as the star source
    }
    .title = Ambiguous interruption point
    .hint = Keep one source per name: set the other sources to target, or flag exactly one point as the star source.

rule-ew-core-053 = { $item }: { $form ->
        [outside] outside the frame (the target's anchor has no cell)
       *[empty] empty cell (cell { $cell } holds no graphics of the target; its anchor policy places the anchor outside them)
    }
    .title = Cross-reference cell invalid
    .hint = Restore the default anchor policy, or move the anchor into a cell that holds the graphics.

rule-ew-core-061 = { $name } prints { DECIMAL($height) } mm high, too small to read on paper ({ DECIMAL($minimum) } mm at least). Make it larger in Text styles.
    .title = Text below minimum height
    .hint = Open the message: Text styles opens at the style. Make it at least 1.2 mm high there, or press Set to 1.2 mm.

rule-ew-core-062 = The text “{ $text }” of { $device } is too long for its cell { $place ->
        [off-grid] on folio { $page }
       *[cell] at { $cell }
    }: it prints lower than { DECIMAL($minimum) } mm, the smallest height that can be read, or runs out of the cell. Shorten it, or set a space in its long word.
    .title = Text too long for its cell
    .hint = Shorten the function text of the device wired to that input or output, or set a space where its long word may break; or give the card's pins more room.

rule-ew-core-063 = a text on folio { $page } has the size { $style }, which no text style binds; give it a text style
    .title = Unstyled text size
    .hint = Give the text one of the project's text styles instead of a free size.

rule-ew-core-065 = description “{ $text }” of part { $part }{ $form ->
        [rating] {" "}holds the rating { $matches }: move it to the technical data
       *[unit-format] : unit formatting { $matches } (a space between number and unit, units as written in SI)
    }
    .title = Description lint
    .hint = Move ratings and technical data out of the description into their typed fields.

rule-ew-core-067 = { $line ->
        [tube] Tube
       *[wire] Wire
    } { $wire } crosses { $point ->
        [junction] the junction in { $pin }
        [junction-off-grid] a junction
       *[cp] { $pin }
    } without joining it, so on paper it looks connected. Route it again so that it passes beside.
    .title = Wire through a connection point
    .hint = Open the message: the wire is selected on its page. Press Route, or drag its round handles so that it keeps clear of the point.

rule-ew-core-068 = { $line ->
        [tube] Tube
       *[wire] Wire
    } { $wire } lies on top of { $other } on page { $page }, so on paper the two cannot be told apart. Route one of them again.
    .title = Wire along another wire
    .hint = Open the message: both wires are selected on their page. Press Route, or drag one wire's handles, so that each runs on a line of its own.

rule-ew-core-069 = { $line ->
        [tube] Tube
       *[wire] Wire
    } { $wire } runs through { $symbol ->
        [ip] interruption point { $device }
       *[device] { $device }
    }.
    .title = Wire through a symbol
    .hint = Select the wire and use Route, or move the symbol out of its way.

rule-ew-core-070 = { $line ->
        [tube] Tube
       *[wire] Wire
    } { $wire } runs through { $owner ->
        [free-text] the free text “{ $text }”
        [structure-box] the caption “{ $text }” of a structure box
        [ip] the text “{ $text }” of interruption point { $device }
        [wire] the number “{ $text }” of { $device }
        [mark] the cable mark “{ $text }”
       *[symbol] the text “{ $text }” of { $device }
    }.
    .title = Wire through a text
    .hint = Select the wire and use Route, or move the text.

rule-ew-core-071 = a graphic line ends on { $cp }, which joins nothing electrically; draw a connection instead
    .title = Graphic line on a connection point
    .hint = Replace the graphic line by a connection, so that it takes part in the connectivity.

rule-ew-core-072 = { $place ->
        [off-grid] A junction on folio { $page } joins four wires: draw two T junctions instead.
       *[cell] The junction at { $cell } joins four wires: draw two T junctions instead.
    }
    .title = Four-way junction
    .hint = Move one branch to a junction of its own a grid step away, so that each junction joins three wires.

rule-ew-core-073 = { $line ->
        [tube] Tube
       *[wire] Wire
    } { $wire } has no route: it is drawn as a dashed line.
    .title = Unrouted wire
    .hint = Run Route; where it finds no clear way, drag the wire's handles or move the symbols.

rule-ew-core-074 = { $line ->
        [tube] Tube
       *[wire] Wire
    } { $wire } and { $other } turn on one point { $place ->
        [off-grid] on folio { $page }
       *[cell] at { $cell }
    } without a junction, so on paper they look joined. Route one of them again.
    .title = Wires meet without joining
    .hint = Open the message: both wires are selected. Route one of them again, or drag a bend a grid step away.

rule-ew-core-075 = { $owner ->
        [free-text] The free text “{ $text }”
        [structure-box] The caption “{ $text }” of a structure box
        [ip] The text “{ $text }” of interruption point { $device }
        [wire] The number “{ $text }” of { $device }
        [mark] The cable mark “{ $text }”
       *[symbol] The text “{ $text }” of { $device }
    } lies on the text “{ $other }” { $place ->
        [off-grid] on folio { $page }
       *[cell] at { $cell }
    }, so neither can be read. Move one of them.
    .title = Text on a text
    .hint = Drag one of the texts to a free place, or move its symbol; a text you moved stays where you put it. A wire's number and a cable's texts cannot be dragged: they take a free place when you move the wire or the other text. A wire's number needs a wire longer than itself: move the parts further apart, or use Arrange and route.

rule-ew-core-076 = { $owner ->
        [free-text] The free text “{ $text }”
        [structure-box] The caption “{ $text }” of a structure box
        [ip] The text “{ $text }” of interruption point { $device }
        [wire] The number “{ $text }” of { $device }
        [mark] The cable mark “{ $text }”
       *[symbol] The text “{ $text }” of { $device }
    } lies on { $symbol ->
        [ip] interruption point { $part }
       *[device] { $part }
    } { $place ->
        [off-grid] on folio { $page }
       *[cell] at { $cell }
    }. { $owner ->
        [wire] Move the symbol or the wire.
        [mark] Move the symbol or the wire.
       *[text] Move the text or the symbol.
    }
    .title = Text on a symbol
    .hint = Drag the text to a free place, or move the symbol it lies on. A wire's number and a cable's texts cannot be dragged: move the symbol or the wire. A wire's number needs a wire longer than itself: move the parts further apart, or use Arrange and route.

rule-ew-core-077 = { $symbol ->
        [ip] Interruption point { $device }
        [sensor-mark] The mark of sensor { $device }
       *[device] { $device }
    } { $form ->
        [outside] stands outside the drawing area of page { $page }. { $symbol ->
            [sensor-mark] Drag the mark into the frame; it stays where it is put.
           *[device] Move it into the frame.
        }
        [pin] stands on { $other_symbol ->
            [ip] interruption point { $other }
           *[device] { $other }
        }, and the page shows no { $line ->
            [tube] tube between them. Move one of them three grid steps off and draw the tube.
           *[wire] wire between them. Move one of them three grid steps off and draw the wire.
        }
       *[part] lies on { $other_symbol ->
            [ip] interruption point { $other }
            [sensor-mark] the mark of sensor { $other }
           *[device] { $other }
        }. { $symbol ->
            [sensor-mark] Drag the mark to a free place; it stays where it is put.
           *[device] Move one of them.
        }
    }
    .title = Symbol on a symbol
    .hint = Open the message: the symbols are selected. Drag one of them to a free place.

rule-ew-core-081 = waiver { $waiver } for { $rule } { $form ->
        [not-evaluated] was not evaluated: the rule did not run in scheme { $scheme } ({ $mode } mode)
       *[unmatched] matches no finding; remove it or correct its target
    }
    .title = Waiver matches nothing
    .hint = Remove the waiver, or correct its target to the finding it was meant for.

rule-ew-core-083 = rule { $rule } { $form ->
        [prevent] could not validate the edit: it stopped with an internal error, so the edit is not committed; report the defect
       *[scope] could not be evaluated for { $scope }: it stopped with an internal error, so its findings there are missing; report the defect
    }
    .title = Rule not evaluated
    .hint = Report the defect; the rule's findings in that scope are missing until it is fixed.

rule-ew-core-086 = { $form ->
        [page] Page { $page } has no location, so the devices drawn on it have none either: { $devices }{ $more ->
            [none] {""}
           *[other] {" "}and { $more } more
        }. They are in no cabinet's layout, and the check does not judge them for { $rules }. Give the page a location in its Properties.
        [voltage] { $potentials }{ $more ->
            [none] {""}
           *[other] {" "}and { $more } more
        } { $count ->
            [one] has
           *[many] have
        } no voltage, so the check does not judge the project for { $rules }. { $how ->
            [gives] Set what the output gives in Parts, at the card's pins.
            [both] Type it at Voltage in the potential's Properties, or set what the output gives in Parts.
           *[voltage] Type it at Voltage in the potential's Properties.
        }
       *[device] { $device } has no location: it is in no cabinet's layout, and the check does not judge it for { $rules }. Give it one in its Properties, or with Location… in the Devices list.
    }
    .title = Not judged
    .hint = Give the project what the check needs: a location for a page or a device, a voltage for a potential.

## EW-FL: fluid power

rule-ew-fl-001 = { $form ->
        [many] { $valve }: working ports { $ports } are open; connect, plug or blank them
       *[one] { $valve }: working port { $port } is open; connect, plug or blank it
    }
    .title = Working port open
    .hint = Draw the working line, or close the port with a plug, a silencer or a blanking.

rule-ew-fl-002 = { $form ->
        [excess] { $valve }: solenoid { $solenoid } is bound to { $count } channels: { $channels }
        [undeclared] { $valve }: { $channel } drives a coil that the part does not declare
       *[unbound] { $valve }: no PLC output drives solenoid { $solenoid }; bind one to it
    }
    .title = Solenoids and their outputs
    .hint = Give each solenoid the valve's part names one PLC output (on a valve terminal with a bus node, a channel of the valve terminal; on a multipin valve terminal, the output wired to its plug pin), and no output to another coil.

rule-ew-fl-004 = { $form ->
        [blank] { $module }: position { $position } is closed by a blanking plate, { $device }
       *[valve] { $module }: position { $position } holds a spare valve, { $device }
    }
    .title = Spare positions
    .hint = Keep the spare valve or blanking plate deliberately, or put a used valve at the position.

rule-ew-fl-005 = the fluid net at { $at } carries { $media } directly; keep one medium per net
    .title = Two media in one net
    .hint = Remove one of the medium definitions, or separate the nets.

rule-ew-fl-006 = { $form ->
        [od] tube { $tube } is { DECIMAL($od) } mm outside, but port { $port } takes { DECIMAL($port_od) } mm
        [thread] tube { $tube }: fitting { $part } at { $port } is for { $fitting_thread }, the port is { $port_thread }
        [stem] tube { $tube }: fitting { $part } at { $port } has a stem of { $fitting_thread } mm, the port takes { $port_thread } mm
        [holds] tube { $tube }: fitting { $part } at { $port } takes { $fitting_thread } mm, the stem of the port is { $port_thread } mm
        [fitting_od] tube { $tube }: fitting { $part } at { $port } takes a tube of { DECIMAL($fitting_od) } mm, the tube is { DECIMAL($od) } mm
        [tee] the tee of tubes { $tubes }: { $part } is no fitting for tubes of { $sizes } mm
       *[rating] tube { $tube } is rated { DECIMAL($rating) } bar, below the { DECIMAL($pressure) } bar its net carries
    }
    .title = Tube does not fit
    .hint = Choose a tube that matches the port and the pressure of its medium, or change the fitting in the Tube table, a tee's in its Properties.

rule-ew-fl-007 = { $missing ->
        [material] tube { $tube } is { DECIMAL($size) } mm but has no material; give the default tube of its medium or of the project a material, or set it on the tube
       *[spec] tube { $tube } has no tube specification; give the medium or the project a default tube, or set it on the line
    }
    .title = Tube without specification
    .hint = Give the medium or the project a default tube, or set it on the tube.

rule-ew-fl-008 = { $form ->
        [gallery] { $terminal }: gallery { $gallery } ({ $count } exhaust ports) has no silencer, collector line or closure
       *[ports] exhaust { $ports } has no silencer, collector line or closure
    }
    .title = Exhaust open
    .hint = Fit a silencer, draw a collector line or close the exhaust.

rule-ew-fl-009 = { $device }: the coil is for { $voltage }, but { $feeds } { $count ->
        [one] feeds it
       *[many] feed it
    }.
    .title = Coil voltage
    .hint = Choose a part whose coil is for the voltage that feeds it, or feed it from a potential of the coil's voltage.

rule-ew-fl-010 = { $form ->
        [valve] { $device }: no compressed air reaches port { $port }. Draw the supply line to it, or use Define medium at port there.
       *[gallery] { $device }: no compressed air reaches its valves, because nothing feeds the valve terminal's supply. Draw the supply line to its supply port, or use Define medium at port there.
    }
    .title = No supply
    .hint = Draw the line that brings the air from the supply to the port, or right-click the port and choose Define medium at port.

rule-ew-fl-011 = { $valve } drives { $target }, but its working-port lines reach { $device }
    .title = Drives target mismatch
    .hint = Link the valve to the device its lines reach, or draw the lines to the device it drives.

rule-ew-fl-012 = { $form ->
        [role] working port { $working } is joined to { $other } with no valve between them
       *[valve] { $ports } are ports of one valve and are joined
    }
    .title = Port-role conflict
    .hint = Draw each working line to a consumer, and join no two ports of one valve.

rule-ew-fl-013 = { $form ->
        [both] { $parent }: position { $position } holds both { $a } and { $b }
        [modules] { $parent }: position { $position } holds both { $a } and { $b }
        [outside] { $module }: position { $position } is outside its { $count } valve positions
        [outside_free] { $module }: position { $position } is outside its { $count } valve positions; free positions: { $free }
        [outside_full] { $module }: position { $position } is outside its { $count } valve positions; every position is taken
       *[empty] { $module }: position { $position } is empty; fit a valve, or a blanking plate (right-click the position: Blanking plate)
    }
    .title = Occupancy
    .hint = Give each valve position one valve or blanking plate (right-click the position: Blanking plate), and each module its own position.

rule-ew-fl-014 = tube { $tube } crosses from { $from } to { $to } without a bulkhead
    .title = Tube crosses a location
    .hint = Add a bulkhead fitting where the tube leaves the location, or accept the crossing.

rule-ew-fl-016 = { $form ->
        [estimate] tube { $tube } is { DECIMAL($length) } m by estimate: type the length it is cut to
        [no_location] tube { $tube } has no length: type it in the Tube table; { $end } has no location for an estimate
       *[missing] tube { $tube } has no length: type it in the Tube table, or give its two locations an estimate in Fluid settings…
    }
    .title = Tube without a length
    .hint = Type the length in the Tube table or in the tube's Properties. An estimate from Fluid settings… serves while drawing; a release asks for the typed length.

rule-ew-fl-017 = { $form ->
        [leaves] { $sensor } ({ $position } on { $actuator }) is wired to { $terminals } and from there to no input in this project: right where another control reads it, else wire those terminals to an input
       *[open] { $sensor } ({ $position } on { $actuator }) reaches no input: plug it into an input, or draw it on an electrical page and wire it
    }
    .title = Sensor without an input
    .hint = Plug the sensor into a free input (the link on its Input row), or draw its electrical symbol on an electrical page and wire it to an input.

rule-ew-fl-018 = { $actuator } moves { DECIMAL($load) } N, { $share } % of its { $force } N advancing at { DECIMAL($pressure) } bar, above the project's { DECIMAL($warn) } %: choose a larger piston or a higher pressure
    .title = Load above the warning share
    .hint = A cylinder needs force to spare for friction and speed. Replace part… gives it a larger piston; the share warned above is in Fluid settings….

rule-ew-fl-019 = { $unit } passes { $approx ->
        [yes] ≈ { DECIMAL($passes) }
       *[no] { DECIMAL($passes) }
    } Nl/min, leakage { DECIMAL($leakage) } % included, above its nominal flow of { DECIMAL($qn) } l/min: choose a unit with a larger nominal flow, or lower the cycles
    .title = Unit too small for its air
    .hint = The figure is the average demand at the cycles typed in the Actuator table; the Air consumption and force tab lists what it passes.

rule-ew-fl-020 = { $actuator } needs { $need } Nl/min to move at { DECIMAL($speed) } mm/s at { DECIMAL($pressure) } bar; its valve { $valve } gives { DECIMAL($qn) } l/min: a valve with a larger flow, or a lower speed
    .title = Valve flow below the speed's need
    .hint = No speed is predicted: the flow the speed needs and the valve's nominal flow stand side by side in the Actuator table.

rule-ew-fl-021 = { $form ->
        [area] positions { $first }–{ $last } of { $terminal } leave the drawing area of { $page }: { $fit } fit there{ $after }
        [area_none] positions { $first }–{ $last } of { $terminal } leave the drawing area of { $page }: none fits there{ $after }
        [area_one] position { $first } of { $terminal } leaves the drawing area of { $page }{ $after }
        [page] { $terminal } has two parts on { $page }: each part stands on a fluid page of its own{ $after }
        [first] { $terminal } is drawn in one part, which begins at position { $first } ({ $page }): a valve terminal's first part begins at position 1{ $after }
       *[order] { $terminal } is drawn in parts that do not each begin after the one before ({ $pages }){ $after }
    }
    .title = Valve terminal not drawn whole
    .hint = A valve terminal's parts each stand on a fluid page of their own; Start a part here on a position in its view sets where a part begins.

rule-ew-fl-022 = tube number { $number } is on { $count } tubes: { $tubes }
    .title = Tube-number conflict
    .hint = Let one of the tubes keep the number; on each other one, type another Tube number in Properties, or empty it.

rule-ew-fl-023 = { $device } gives no medium, so nothing behind it has a pressure: choose its Medium in its Properties
    .title = Air supply without a medium
    .hint = Select the supply and choose its Medium in Properties, or right-click it and use Medium. The forces, the air consumption and the tubes' pressure ratings are read from it.

rule-ew-fl-024 = { $form ->
        [itself] { $sensor } is mounted on itself, so the mount counts for nothing: remove it
       *[round] { $sensor } is mounted on { $actuator }, which takes its place from { $sensor }, so the mount counts for nothing: remove it
    }
    .title = Mount that goes round
    .hint = The program makes no such mount: the file was changed outside it, or by an older version. The quick fix removes it. Add sensors… on the cylinder mounts a sensor.

rule-ew-fl-025 = { $device } has no set pressure, so what is behind it is counted at { DECIMAL($pressure) } bar, the pressure in front of it: type its Set pressure in its Properties
    .title = Regulator without a set pressure
    .hint = Select the regulator or the service unit and type its Set pressure in Properties. A regulator that passes the full pressure on takes that pressure as its set pressure.

rule-ew-fl-026 = { $form ->
        [medium] { $device } is set to { DECIMAL($set) } bar, but behind it stands the medium { $medium }, which counts there: change the pressure of that medium, or choose None as the Medium of the tube behind { $device }
       *[inlet] { $device } is set to { DECIMAL($set) } bar, but only { DECIMAL($pressure) } bar reaches it, so { DECIMAL($pressure) } bar is behind it: type a lower Set pressure, or give its supply a higher pressure
    }
    .title = Set pressure without effect
    .hint = A regulator lowers a pressure and never raises it: type a Set pressure below the pressure that reaches it, or give its supply a higher one. A medium given behind it counts there in place of the Set pressure: change that medium's pressure, or choose None as the Medium of the tube behind it.

## EW-LAYOUT: panel layout (at the project scope until space and surface scope kinds exist)

rule-ew-fl-027 = { $form ->
        [one] { $device }: the plug in port { $ports } has no part and is on no parts list; Propose fittings… gives it one
       *[more] { $device }: the plugs in ports { $ports } have no part and are on no parts list; Propose fittings… gives them one
    }
    .title = Plug without part
    .hint = Propose fittings… on the Fluid tab gives each closed port the plug that fits its thread or push-in size. Without one that fits, make the plug in Parts first, or choose any plug on the port's row in Properties (Choose plug…).

rule-ew-fl-028 = { $sensor } is mounted on { $actuator }, which is drawn without a magnetic piston: a magnetic sensor does not switch there.
    .title = Cylinder drawn without a magnet
    .hint = Check the cylinder's data sheet. If its piston is magnetic, choose Magnetic double-acting cylinder for its part in Parts.

rule-ew-fl-029 = { $form ->
        [one] { $valve }: its own part says { $own } for port { $ports }, the part of { $terminal } says { $base }; the lists take what that part says
       *[more] { $valve }: its own part says { $own } for ports { $ports }, the part of { $terminal } says { $base }; the lists take what that part says
    }
    .title = Valve and valve terminal disagree about a port
    .hint = A port is on the valve or on the valve terminal under it. See the data sheets, and in Parts empty the Connection and the size of that port in the part that does not have it.

rule-ew-fl-030 = { $form ->
        [one] { $device }: the tube at port { $ports } has no fitting for its thread, so no parts list has one; Propose fittings… gives it one
        [no_data_one] { $device }: its part gives port { $ports } no thread and no push-in size, so the tube there gets no fitting and no parts list has one; fill them in for the port in Parts
        [no_data_more] { $device }: its part gives ports { $ports } no thread and no push-in size, so the tubes there get no fittings and no parts list has them; fill them in for the ports in Parts
       *[more] { $device }: the tubes at ports { $ports } have no fittings for their threads, so no parts list has them; Propose fittings… gives them theirs
    }
    .title = Tube without a fitting at a port
    .hint = Propose fittings… on the Fluid tab gives each tube end the fitting for the port's thread and the tube's size. Without one that fits, make the fitting in Parts first, or choose any on the tube's row in the Tube table. A port whose part gives neither a thread nor a push-in size gets one of the two in Parts first.
rule-ew-fl-031 = { $form ->
        [two] { $why }
        [fitting] Fitting { $part } does not go on port { $port } of { $device }: { $fitting ->
            [external] the fitting has an external thread
            [internal] the fitting has an internal thread
            [stem] the fitting has a stem for a push-in port
           *[push_in] the fitting takes tubes alone
        } and { $end ->
            [external] the port has an external thread. Take it off; Propose fittings… then offers one with an internal thread.
            [internal] the port has an internal thread. Take it off; Propose fittings… then offers one with an external thread.
            [stem] the port is a stem. Take it off: a stem goes into a push-in port or into a union.
            [push_in] the port is a push-in, which takes the tube itself. Take it off.
           *[barb] the port is a barb, which takes the tube itself. Take it off.
        }
        [round] { $end ->
            [stem] { $device } is pushed into port { $other_port } of { $other_device }, away from the cylinder: Turn it round to push it into port { $actuator_port } of { $actuator }.
           *[external] { $device } is screwed into port { $other_port } of { $other_device }, away from the cylinder: Turn it round to screw it into port { $actuator_port } of { $actuator }.
        }
        [back] { $end ->
            [stem] Port { $port } of { $device } is pushed into a port and stands at port { $other_port } of { $other_device }, away from the cylinder: Turn it round to push it into port { $actuator_port } of { $actuator }.
           *[external] Port { $port } of { $device } screws into a port and stands at port { $other_port } of { $other_device }, away from the cylinder: Turn it round to screw it into port { $actuator_port } of { $actuator }.
        }
        [kind] { $end ->
            [stem] { $other ->
                [barb] Port { $port } of { $device } is a stem for a push-in port and port { $other_port } of { $other_device } is a barb for a tube: it does not go in.
               *[internal] Port { $port } of { $device } is a stem for a push-in port and port { $other_port } of { $other_device } has an internal thread: it does not go in.
            }
           *[external] { $other ->
                [barb] Port { $port } of { $device } has an external thread and port { $other_port } of { $other_device } is a barb for a tube: it does not screw in.
               *[push_in] Port { $port } of { $device } has an external thread and port { $other_port } of { $other_device } is a push-in for a tube: it does not screw in.
            }
        }
        [size] { $end ->
            [stem] Port { $port } of { $device } ({ $size } mm) does not fit port { $other_port } of { $other_device } ({ $other_size } mm): the diameters differ.
           *[external] Port { $port } of { $device } ({ $size }) does not fit port { $other_port } of { $other_device } ({ $other_size }): the threads differ.
        }
        [tube] { $tube ->
            [none] Port { $port } of { $device } { $end ->
                [stem] is pushed into a port
               *[external] screws into a port
            } and a tube is drawn at it: Screw it in, or give that end a fitting for it.
           *[other] Port { $port } of { $device } { $end ->
                [stem] is pushed into a port
               *[external] screws into a port
            } and tube { $tube } is drawn at it: Screw it in, or give that end a fitting for it.
        }
       *[air] { $end ->
            [stem] Port { $port } of { $device } is pushed into a port and is connected to nothing.
           *[external] Port { $port } of { $device } screws into a port and is connected to nothing.
        }
    }
    .title = An end that does not go together with what it meets
    .hint = What each port of a part is stands in Parts, in the column Connection of its Ports: an external thread and a stem go into another part's port, the others take a tube or a fitting.

rule-ew-fl-032 = { $part } ({ $uses }) is counted as a part in the line, with a tube and a fitting at both ports. If it screws into the cylinder, choose External thread for that port in Parts; if not, Internal thread.
    .title = Flow control drawn in the line, its part does not say how it connects
    .hint = Edit the part and choose a word under Connection at its Ports: the tube list, the parts list and the fittings then count what is really there. Either answer ends this message.

rule-ew-lay-001 = { $form ->
        [part] { $device } with its part { $part } is not placed in the layout of { $location }; place it in the cabinet layout
        [loose] { $device } is not placed in the layout of { $location }: place it there; where it stands outside the cabinet, give it the location it stands in, or give the cabinet a location of its own, best below { $location }
       *[device] { $device } is not placed in the layout of { $location }; place it on a rail or on the mounting plate
    }
    .title = Unplaced device
    .hint = Place the device on a rail or on the mounting plate of its location's layout.

rule-ew-lay-003 = { $form ->
        [place] a second placement of { $device } without a part stands for its place, which another of its placements already is; take one of them off
       *[part] the placement of { $device } realises part { $part }, which the device no longer uses or another of its placements realises; place the device with one of its parts, or give it the part back
    }
    .title = Part use not on the device
    .hint = Place the device again with one of its parts, or give it back the part its placement realises.

rule-ew-lay-004 = { $device } { $location ->
        [none] has no location
       *[other] is in { $location }
    } but is placed in the layout of { $space }; move it to the layout of its location, or correct its location
    .title = Location mismatch
    .hint = Move the device to the layout of its own location, or correct its location.

rule-ew-lay-006 = { $form ->
        [placements] { $device } overlaps { $other }; move one of them
        [unknown_size] the size of { $device } is not known, and the stand-in for it overlaps { $other }; give its part a width and a height
        [same] two placements of { $device } overlap; move one of them
        [limit] more footprints overlap on the mounting plate of { $enclosure }; the first { $listed } overlaps are listed
        [duct] { $device } overlaps the duct at { $duct }; move the device or the duct
        [door_reach] { $device } reaches { DECIMAL($take) } mm from the plate; the closed door is { DECIMAL($room) } mm away
        [door_meet] { $device } and { $other } in the door meet when the door is closed: they take { DECIMAL($a) } mm and { DECIMAL($b) } mm of the { DECIMAL($room) } mm between the plate and the door
       *[rail] the rail at { $rail } overlaps the duct at { $duct }; move the rail or the duct
    }
    .title = Collision
    .hint = Move one of the overlapping objects until their footprints no longer overlap.

rule-ew-lay-010 = { $form ->
        [on_duct] { $device } is placed on the duct at { $duct }, which carries no devices; place it on a rail
        [off_rail] { $device } is placed at { DECIMAL($s) } mm on the rail at { $rail }, outside its { DECIMAL("0.0") } to { DECIMAL($length) } mm; move it onto the rail
        [rail_turn] { $device } is turned on the rail at { $rail } by an angle other than 0° or 180°; turn it back
        [off_axis] { $device } is placed beside the axis of the rail at { $rail }; move it onto the rail
        [profile] { $device } (part { $part }) does not fit the rail at { $rail } ({ $profile }); place it on a rail it fits
        [surface_turn] { $device } is turned on the mounting plate by an angle other than a multiple of 90°; turn it back
        [off_surface] { $device } is placed off the plane of the mounting plate; place it on the plate
        [surface] { $device } (part { $part }) does not mount on the plate itself; place it on a rail
        [cutout] { $device } (part { $part }) goes in a cut-out of a door or a wall: place it on the door's page
        [surface_face] { $device } (part { $part }) does not mount on { $surface } itself; place it on a rail
        [overflow] { $device } occupies { DECIMAL($from) } to { DECIMAL($to) } mm on the rail at { $rail }, beyond its { DECIMAL("0.0") } to { DECIMAL($length) } mm; shorten it or move it
        [outside] { $device } lies outside the usable area of the mounting plate; move it inside
        [outside_margin] { $device } lies outside { $surface } less its { DECIMAL($margin) } mm edge margin; move it inside
        [bracket_overlap] The end bracket { $side ->
            [before] before
           *[after] after
        } { $device } overlaps { $other_kind ->
            [bracket] the end bracket { $other_side ->
                [before] before
               *[after] after
            } { $other }
           *[placement] { $other }
        } on { $rail }; move { $device } along { $rail } or to another rail, then Route.
        [bracket_outside] The end bracket { $side ->
            [before] before
           *[after] after
        } { $device } passes the { $edge ->
            [start] start
           *[end] end
        } of { $rail } by { DECIMAL($by) } mm; move { $device } along { $rail } or to another rail, then Route.
        [path] the path of the { $carrier ->
            [rail] rail at { $at } is not two points on one horizontal or vertical line
            [duct] duct at { $at } is not a line of horizontal and vertical segments
           *[other] carrier at { $at } is not a line of horizontal and vertical segments
        }; edit its path
        [carrier_outside] the { $carrier ->
            [rail] rail
            [duct] duct
           *[other] carrier
        } at { $at } lies outside the usable area of the mounting plate; move it inside
        [spaces] { $location } has a second layout space; a location has one layout space; remove it
        [enclosures] the layout of { $location } has a second enclosure, { $enclosure }; a layout space has one enclosure; remove it
       *[plates] the enclosure { $enclosure } has a second mounting plate; an enclosure has one mounting plate; remove it
    }
    .title = Carrier incompatible
    .hint = Place the device on a carrier it fits, within the carrier and the usable area of the plate.

rule-ew-lay-016 = { $form ->
        [order] the members of { $assembly } on the rail at { $rail } are out of order: { $early } belongs before { $late }; place the parent first, then the members by position
       *[between] { $other } is placed between members of { $assembly } on the rail at { $rail }; keep the members together
    }
    .title = Assembly order
    .hint = Place the assembly's parent first and its members next to it, in the order of their positions.
rule-ew-lay-012 = { $form ->
        [close] { $hole } is { DECIMAL($gap) } mm from { $other } on { $surface }: keep at least { DECIMAL($web) } mm between holes (Project properties ▸ Workshop ▸ Web between holes)
        [edge] { $hole } lies { DECIMAL($distance) } mm from the edge of { $surface }, inside its { DECIMAL($margin) } mm margin and the { DECIMAL($web) } mm web; move it inward
       *[off] { $hole } lies off { $surface }; move it onto the sheet
    }
    .title = Holes too close
    .hint = Move a hole, or keep the web between holes the workshop needs.
rule-ew-lay-017 = { $form ->
        [part] The part { $part } of { $devices } goes in a cut-out or is screwed on, but has no holes, so the hole table and the drawings of { $surface } lack them: give the part its holes in Parts (In the cabinet)
        [lost] { $device }: { $n ->
            [one] a hole moved or left out is
           *[other] { $n } holes moved or left out are
        } no longer in its part { $part }, so the choice applies to no hole: drop it and choose again
       *[device] { $device } has no part, so its holes on { $surface } are not known: choose its part
    }
    .title = Holes not known
    .hint = Give the part its holes in Parts (In the cabinet), or choose the device's part.
rule-ew-lay-018 = { $form ->
        [no_diameter] the gland of { $cable } is not known: its cable part gives no outer diameter; give it one, or choose the gland in the cable's Properties
        [none_seals] no gland of the workshop stock seals { $cable }, { DECIMAL($od) } mm across: add one to the stock, or choose the gland in the cable's Properties
        [misfit] the gland { $gland } chosen for { $cable } clamps { DECIMAL($min) } to { DECIMAL($max) } mm, and the cable is { DECIMAL($od) } mm across: choose another gland in the cable's Properties
        [differs] the gland hole of { $cable } on { $surface } is { $hole }; its gland is now { $gland }
        [no_cable] the hole { $hole } on { $surface } was made for a cable that is gone: remove the hole, or keep it as a hole
        [inside] the gland hole { $hole } of { $cable } on { $surface } serves a cable that no longer leaves its cabinet: remove the hole, or keep it as a hole
       *[unplaced] the cable gland of { $cable } in { $cabinet } is not placed: place it on the bottom, the top or a side of that cabinet; where the cable does not enter it, give the cabinet a location of its own, best below { $cabinet }
    }
    .title = Cable gland
    .hint = Place each cable's gland where the cable enters its cabinet, and keep its hole the size of its gland.

rule-ew-lay-007 = { $device } keeps { DECIMAL($need) } mm free { $side ->
        [above] above it
        [below] below it
        [left] to its left
       *[right] to its right
    } (its part's clearance); { $other } is { DECIMAL($at) } mm from it, { DECIMAL($short) } mm too close
    .title = Clearance violated
    .hint = Move the device or what stands in its free room until the room its part keeps is free.

rule-ew-lay-008 = { $duct } ({ DECIMAL($size) }) is { $fill } full where it is fullest; the limit is { $limit }: widen it or add a duct
    .title = Duct fill over limit
    .hint = Choose a wider duct, add a second one beside it, or raise the fill limit in Project properties ▸ Workshop.

rule-ew-lay-011 = { $form ->
        [moved] { $count ->
            [one] The way of 1 wire at { $at } no longer holds: it moved. Route gives it a new one.
           *[other] The ways of { $count } wires at { $at } no longer hold: it moved. Route gives them new ones.
        }
        [unplaced] { $count ->
            [one] The way of 1 wire at { $at } no longer holds: it is no longer placed. Route gives it a new one.
           *[other] The ways of { $count } wires at { $at } no longer hold: it is no longer placed. Route gives them new ones.
        }
        [duct] { $count ->
            [one] The way of 1 wire through { $at } no longer holds: the duct changed. Route gives it a new one.
           *[other] The ways of { $count } wires through { $at } no longer hold: the duct changed. Route gives them new ones.
        }
        [gone] { $count ->
            [one] The way of 1 wire no longer holds: a duct of it is gone. Route gives it a new one.
           *[other] The ways of { $count } wires no longer hold: a duct of them is gone. Route gives them new ones.
        }
        [pin] { $count ->
            [one] The way of 1 wire at { $at } no longer holds: the pin stands elsewhere on its device (its part or its drawing changed). Route gives it a new one.
           *[other] The ways of { $count } wires at { $at } no longer hold: the pin stands elsewhere on its device (its part or its drawing changed). Route gives them new ones.
        }
        [front] { $count ->
            [one] The way of 1 wire runs over the front of { $at }, while the ducts give it another way. Route gives it a new one.
           *[other] The ways of { $count } wires run over the front of { $at }, while the ducts give them other ways. Route gives them new ones.
        }
        [door] { $count ->
            [one] The way of 1 wire through { $at } into { $door } no longer holds: the duct or the door changed. Route gives it a new one.
           *[other] The ways of { $count } wires through { $at } into { $door } no longer hold: the duct or the door changed. Route gives them new ones.
        }
        [end_to] The way of { $at } no longer holds: its end moved to { $to }. Route gives it a new one.
        [end_from] The way of { $at } no longer holds: its end moved from { $from }. Route gives it a new one.
        [end_changed] The way of { $at } no longer holds: its end changed. Route gives it a new one.
       *[end] The way of { $at } no longer holds: its end moved from { $from } to { $to }. Route gives it a new one.
    }
    .title = Stale way
    .hint = Run Route on the cabinet's panel page: it lays these wires again and gives them their lengths.

## EW-NUM: numbering

rule-ew-num-001 = { $frozen }: a name of its own, kept as it is; the numbering scheme would give { $derived }
    .title = Tag deviates from the scheme
    .hint = Nothing to do if the name is meant. Unfreeze the tag to take the scheme's.

## EW-PLC: PLC addresses and bindings

rule-ew-plc-001 = { $form ->
        [alignment] { $channel }: the address { $address } does not start at a multiple of { $align } bytes, the profile's word alignment (an unverified convention)
       *[overlap] addresses overlap in configuration project { $cfg }: { $channels }{ $more ->
            [none] {""}
           *[other] ; and { $more } more channels
        }; change addresses until none overlap
    }
    .title = Address overlap
    .hint = Change the channels' addresses until none overlap, or let them take automatic addresses.

rule-ew-plc-002 = { $channel }: the address { $address } is outside the I/O range of { $module } ({ $range ->
        [none] no byte of area { $area }
       *[bytes] bytes { $first } to { $last } of area { $area }
    })
    .title = Address outside the module
    .hint = Give the channel an address inside its module's range, or correct the module's start.

rule-ew-plc-003 = { $subject }: { $what ->
        [input] the input start
        [output] the output start
       *[address] the manual address
    } names bit { $bit }, outside the { $width } bits of a unit
    .title = Bit index out of range
    .hint = Choose a bit inside the width of a unit.

rule-ew-plc-007 = the symbol { $symbol } is used by { $count } channels of configuration project { $cfg }: { $channels }; give each channel its own symbol
    .title = Duplicate symbol
    .hint = Give each channel its own symbol.

rule-ew-plc-008 = { $channel } is used but has no address: { $reason ->
        [station] its module belongs to no PLC station; place a CPU first or attach the module to a station
        [excluded] it is excluded from addressing; give it an address
       *[other] no address can be computed for it; check the module's start and its part's PLC section
    }
    .title = Used channel without address
    .hint = Give the channel an address, or mark it unused.

rule-ew-plc-012 = { $form ->
        [manual] { $channel }: the manual address { $address } differs from the computed address { $derived }; set the address to auto, or keep the deviation deliberately
       *[binding] { $channel } ({ $address }) drives solenoid { $solenoid } of { $valve }, which the position map of part { $part } assigns to { $expected } ({ $expected_address }); rebind it to the map's channel, or correct the part's PLC section
    }
    .title = Binding differs from the part map
    .hint = Rebind the channel the part's map assigns, or correct the part's PLC section.

rule-ew-plc-015 = { $subject }: the { $what ->
        [input] input start address
        [output] output start address
       *[address] channel address
    } is TBD; enter it before release
    .title = Tbd address
    .hint = Enter the address before release.

rule-ew-plc-004 = { $form ->
        [input] { $channel }: the { $kind } channel reads the coil of { $target }; an input reads a sensor, check the wiring or the channel kind
       *[output] { $channel }: the { $kind } channel drives the contact of { $target }; an output drives an actuator, check the wiring or the channel kind
    }
    .title = Channel kind mismatch
    .hint = Wire the channel to a function of its kind, or change the channel kind.

rule-ew-plc-005 = { $channel }: the symbol { $symbol } is not an IEC 61131-3 identifier, which configuration project { $cfg } requires; use letters, digits and single underscores
    .title = Invalid symbol
    .hint = Give the channel a symbol of letters, digits and single underscores that does not start with a digit.

rule-ew-plc-009 = { $channel } has { $what ->
        [both] a manual address and a symbol
        [address] a manual address
       *[symbol] a symbol
    } but no connection; connect it, or mark it spare or reserved
    .title = Channel without connection
    .hint = Connect the channel, or mark it spare or reserved.

rule-ew-plc-010 = { $channel }: the data type { $data_type } ({ $bits } bit(s)) does not fit the { $width }-bit { $kind } channel; give the channel a data type of its width
    .title = Data-type width mismatch
    .hint = Give the channel a data type as wide as the channel.

rule-ew-plc-011 = { $form ->
        [occupied] { $module } and { $other } sit in the same slot { $slot } of { $station }; move one of them to a free slot
        [slot] { $module } sits in slot { $slot } of { $station }, but its part { $part } allows slots { $allowed }; move it to an allowed slot
        [max_modules] { $station } has { $have } modules, more than the { $limit } its part allows; remove modules
        [input] { $station } has { $have } input bytes, more than the { $limit } its part allows; remove modules
       *[output] { $station } has { $have } output bytes, more than the { $limit } its part allows; remove modules
    }
    .title = Slot rules
    .hint = Put each module in a slot of its own that its part allows, and keep the station within its limits.

rule-ew-plc-013 = { $form ->
        [fe] { $cp_shared ->
            [yes] { $cp_tag } pin { $cp_pin } ({ NUMBER($cp_nth, type: "ordinal") ->
                [one] { $cp_nth }st
                [two] { $cp_nth }nd
                [few] { $cp_nth }rd
               *[other] { $cp_nth }th
            })
           *[no] { $cp }
        } is the FE pin of a PLC card and is fed from the PE potential { $potential }; connect it to functional earth, or declare an FE–PE bond
        [unconnected] { $cp }, the { $role } pin of the { $group } supply group, is not connected; connect the card's supply
       *[wrong] { $cp }, the { $role } pin of the { $group } supply group, is fed from a potential of type { $type }; feed it from { $role }
    }
    .title = Card supply wrong
    .hint = Connect every supply pin of the card to a potential of its role, and its FE pin to functional earth.

rule-ew-plc-014 = { $subject }: { $form ->
        [channel] the output
        [group] the load supply group
       *[module] the module
    } carries { $load } mA, more than its rating of { $limit } mA; spread the loads or use a stronger output
    .title = Output load exceeds rating
    .hint = Spread the loads over more outputs, or use a stronger output or module.

rule-ew-plc-017 = { $device } sits in the PLC as a module, but its part { $part } describes no PLC module; take it out of the rack (a bus device joins a PLC as a station of its own)
    .title = Not a PLC module
    .hint = Take the device out of the rack; add a bus device to a PLC as a station from its menu.

rule-ew-plc-018 = { $device } is drawn, but none of its channels is bound to its pin: its addresses stand at no pin and a device wired to it is no channel's target; bind them
    .title = Module drawn with its channels unbound
    .hint = Bind the channels to their pins with the fix; a module drawn now is bound at once.

rule-ew-saf-001 = { $form ->
        [missing] { $module } is an F-module without an F-destination address; enter it
        [range] { $module }: the F-destination address { $address } is outside { $min }..{ $max }, the range of its device description; enter an address inside it
       *[duplicate] the F-destination address { $address } is used by { $modules }; give each F-module its own address
    }
    .title = F-address
    .hint = Give every F-module its own F-destination address inside the range of its device description.

rule-ew-saf-002 = { $form ->
        [incomplete] { $channel } is a 1oo2 channel without a partner that names it back; pair it with the other channel of the sensor
       *[devices] the 1oo2 pair { $channel } and { $other } reads two devices, { $first } and { $second }; wire both channels to the one two-channel sensor
    }
    .title = 1oo2 pair
    .hint = Pair each 1oo2 channel with the other channel of the same two-channel sensor.

rule-ew-saf-003 = { $channel }: the sensor { $sensor } is not supplied from the module's test-pulse pin; wire its supply to that pin
    .title = Test pulse
    .hint = Supply the sensor of an F-DI channel from the module's test-pulse pin.

rule-ew-prc-001 = { $form ->
        [scheme] { $device }: the process tag { $tag } does not match the project's scheme { $scheme }; correct the tag
       *[duplicate] the process tag { $tag } is carried by { $devices }; keep it on the one field device and track it from the others
    }
    .title = Process-tag scheme
    .hint = Give each field device its own process tag in the project's scheme.

## EW-BUS: bus networks

rule-ew-bus-001 = { $form ->
        [duplicate] { $named ->
            [none] { $untagged } ports without a tag
           *[some] { $others ->
                [none] { $ports }
                [one] { $ports } and a port without a tag
               *[other] { $ports } and { $untagged } ports without a tag
            }
        }: station address { $address } is used more than once in logical net { $net }; give each port its own address
       *[tbd] { $end ->
            [connector] a connector
            [device] a device:{ $port }
           *[named] { $port }
        }: the station address is TBD; enter it before release
    }
    .title = Bus address missing or duplicate
    .hint = Enter a station address that is unique in the logical net before release.

rule-ew-bus-004 = { $form ->
        [external] external end { $port } ({ $partner })
       *[other] { $end ->
            [ip] end { $port }
            [connector] a connector
            [device] a device:{ $port }
            [segment] a segment end
           *[named] { $port }
        }
    }: { $form ->
        [external] the termination at the external end is unknown; check that the partner terminates the segment
        [missing] no terminating element at this segment end; terminate the segment here
        [end] the termination is off at the segment end; switch it on
        [middle] the termination is on inside the segment; switch it off
       *[unknown] the termination state is of a newer format; check it
    }
    .title = Termination
    .hint = Switch the termination on at both ends of the segment and off everywhere between them.

rule-ew-bus-002 = { $port }: the station address { $address } is outside { $min }..{ $max }; enter an address inside the range
    .title = Address outside the range
    .hint = Enter a station address inside the range of the bus and of the port's part.

rule-ew-bus-003 = { $form ->
        [name] { $port }: the device name { $name } is not DNS-compatible; use lower-case letters, digits, hyphens and dots
        [subnet] { $port }: the IP address { $ip } is outside the subnet of the master, { $master_ip } with mask { $mask }; enter an address of that subnet
        [duplicate_name] the device name “{ $value }” is used by { $ports } in logical net { $net }; give each port its own
       *[duplicate_ip] the IP address “{ $value }” is used by { $ports } in logical net { $net }; give each port its own
    }
    .title = PROFINET name or IP
    .hint = Give every PROFINET device its own DNS-compatible name and its own IP address in the master's subnet.

rule-ew-bus-005 = { $port } does not support { $rate } bit/s, the rate of logical net { $net }; choose a rate every station supports
    .title = Rate not supported
    .hint = Choose a rate that every station of the logical net supports.

rule-ew-bus-006 = the segment from { $segment } { $form ->
        [stations] has { $count } stations, more than the { $limit } a PROFIBUS segment takes; split it with a repeater
        [length] is { $metres } m long, more than the { $limit } m PROFIBUS allows at { $rate } bit/s; shorten it or lower the rate
       *[stub] branches, and PROFIBUS allows no stubs above 1.5 Mbit/s; run the line through every station
    }
    .title = Segment limits
    .hint = Keep each segment within the station count, length and topology its rate allows.

rule-ew-bus-007 = logical net { $net } has no master; name its master port, or the external partner that is
    .title = No master
    .hint = Name the logical net's master: a port of the project or the external partner.

rule-ew-bus-009 = { $form ->
        [cable] { $port } is connected by { $cable }, which is not a cable for its bus; use a bus cable
       *[connector] { $port } ({ $connector }) is mated with { $other } ({ $other_connector }); the connector types differ
    }
    .title = Wrong bus cable
    .hint = Connect bus ports with a cable for their bus, and mate connectors of one type.

rule-ew-bus-010 = the ports joined with { $port } belong to the logical nets { $nets }; put every port of the segment in one logical net
    .title = Net mismatch
    .hint = Put every port that bus connections join in one logical net.

rule-ew-bus-011 = { $form ->
        [lacks] { $part }'s own bus symbol does not draw { $missing } of its network ports; draw it, or use the program's symbol again
        [extra] { $part }'s own bus symbol draws { $extra }, which its network ports no longer have; take it out, or use the program's symbol again
       *[both] { $part }'s own bus symbol does not draw { $missing } and draws { $extra }, which its network ports no longer have; draw them as they are, or use the program's symbol again
    }
    .title = Own bus symbol out of step
    .hint = Draw a part's own bus symbol with a socket for each of its network ports, or use the program's symbol again.

rule-ew-iol-001 = { $form ->
        [mode] { $channel } is in mode { $mode }, but the IO-Link device { $device } is connected; set the port to IO-Link
       *[class] { $channel } is a class-{ $port_class } port, but { $device } needs class { $device_class }; connect it to a class-B port
    }
    .title = IO-Link port class
    .hint = Connect each IO-Link device to a port of its class, in IO-Link mode.

rule-ew-iol-002 = { $channel }: { $form ->
        [window] the device's { $have } { $dir } bits exceed the port window of { $room } bits; use a master with a larger window
       *[cable] the cable { $cable } is { $metres } m long, more than the { $max } m an IO-Link port allows; shorten it
    }
    .title = IO-Link limits
    .hint = Keep each IO-Link device within its port's window and cable length.

## EW-POT: potentials

rule-ew-pot-001 = { $form ->
        [flow] { $device } carries { DECIMAL($from) } through to { DECIMAL($to) }: a contact or a fuse passes one potential on, it cannot change it into another. Correct the side that is wrong, or put a power supply or a transformer between them.
       *[attrs] { $conflicts }{ $more ->
            [none] {""}
           *[other] {" "}{ $more } more connection points are wired the same way.
        }
    }
    .title = Type or voltage conflict
    .hint = Take away the wire that joins two different potentials, or correct the definition of one of them. A 0 V joined to earth some other way than by a wire drawn straight to an earth point needs its bond declared (Draw ▸ Connect ▸ Bond).

pot-conflict-type = { $p0 } ({ $p1 }) is wired to { $p2 } ({ $p3 }){ $p4 }: a wire joins two different potentials. If one of them is typed wrongly, correct its type; otherwise the wire goes to the wrong place: move it or take it away.
pot-conflict-voltage = { $p0 } ({ DECIMAL($p1) }) is wired to { $p2 } ({ DECIMAL($p3) }){ $p4 }: one conductor cannot carry two voltages. If one voltage is typed wrongly, correct it; otherwise the wire goes to the wrong place: move it or take it away.
pot-conflict-voltage-more = { $p0 } ({ DECIMAL($p1) }) is wired to { $p2 } ({ DECIMAL($p3) }) as well.
pot-conflict-environment = { $p0 } ({ $p1 }) is wired to { $p2 } ({ $p3 }){ $p4 }: one conductor cannot be both. If one setting is wrong, correct it; otherwise the wire goes to the wrong place: move it or take it away.
pot-conflict-class = { $p0 } ({ $p1 }) is wired to { $p2 } ({ $p3 }){ $p4 }: one conductor cannot be in two circuit classes. If one class is wrong, correct it; otherwise the wire goes to the wrong place: move it or take it away.
pot-conflict-role = { $p0 } ({ $p1 }) is wired to { $p2 } ({ $p3 }){ $p4 }: a wire joins two different potentials. If the pin is wired to the wrong conductor, move its wire; if { $p2 } is typed wrongly, correct its type.
pot-conflict-roles = { $p0 } ({ $p1 }) is wired to { $p2 } ({ $p3 }){ $p4 }: a wire joins two different potentials, so one of the two pins is wired to the wrong conductor. Move that wire to the right one, or take it away.
pot-conflict-earth = { $p0 } (0 V) is joined to the protective earth { $p2 }{ $p4 }, but not by a wire drawn from the 0 V straight to an earth point. Select the wire that joins them and choose Draw ▸ Connect ▸ Bond, or take that wire away.
pot-conflict-on-page = {" "}on page { $p0 }

rule-ew-pot-002 = { $form ->
        [selv] { $potential } is a SELV circuit, but its 0 V is bonded to protective earth{ $bonds ->
            [one] {""}
           *[some] {" "}in { $count } places
        }. A SELV circuit is never earthed: take the bond away, or make the circuit PELV.
       *[pelv] { $potential } is a PELV circuit{ $bonds ->
            [none] , but its 0 V is not bonded to protective earth. Draw one wire from the 0 V to a protective earth symbol (PE) or to the PE rail; if the circuit is not meant to be earthed, make it SELV.
            [functional] , but its 0 V goes to functional earth (FE) only, which is no protective bond. Draw the wire from the 0 V to a protective earth symbol (PE) or to the PE rail instead.
            [joined] , but its 0 V is joined to protective earth without a bond. Select the wire to earth and choose Draw ▸ Connect ▸ Bond.
           *[some] {" "}whose 0 V is bonded to protective earth in { $count } places; a PELV circuit is earthed at one point only. Keep one bond to earth and take the others away.
        }
    }
    .title = PELV or SELV bonding
    .hint = Bond the 0 V of a PELV circuit to protective earth at exactly one point (a wire from the 0 V to an earth point), and the 0 V of a SELV circuit nowhere.

rule-ew-pot-003 = { $cp_shared ->
        [yes] { $cp_tag } pin { $cp_pin } ({ NUMBER($cp_nth, type: "ordinal") ->
            [one] { $cp_nth }st
            [two] { $cp_nth }nd
            [few] { $cp_nth }rd
           *[other] { $cp_nth }th
        })
       *[no] { $cp }
    } is a functional earth (FE) pin and is wired to the protective earth { $potential }. Wire it to functional earth, or, where it should be earthed, select its wire and choose Draw ▸ Connect ▸ Bond (FE–PE).
    .title = FE pin on PE
    .hint = Wire the pin to functional earth, or declare the FE–PE bond on its wire.

rule-ew-mfg-004 = The marker of { $wire } at { $at } does not fit its marker part: { $text } needs { $form ->
        [chars] { $needs } characters on a line of { $limit }
       *[lines] { $needs } lines where it has { $limit }
    }
    .title = Marker text does not fit
    .hint = Choose a marker part of the stock with longer or more lines, set the end's marker by hand, or mark the wire by its number.

rule-ew-mfg-024 = { $labels }{ $more ->
        [0] {""}
       *[other] {" "}and { $more } more
    } { $count ->
        [one] does
       *[other] do
    } not fit { $part }, which holds { $form ->
        [chars] { $lines ->
            [0] a line of
            [one] 1 line of
           *[other] { $lines } lines of
        } { $chars ->
            [one] 1 character
           *[other] { $chars } characters
        }: { $count ->
            [one] it needs { $needs }
           *[other] the longest needs { $needs }
        }
       *[lines] { $lines ->
            [one] 1 line
           *[other] { $lines } lines
        }: { $needs } are needed
    }{ $own ->
        [strips] . The stock has no marker for strips, so the terminals' marker prints them
        [plates] . The stock has no marker for door plates, so the devices' marker prints them
       *[yes] {""}
    }
    .title = Labels do not fit
    .hint = In the workshop stock, put a marker first that holds these texts: a part of kind Marker, in Parts, with what it marks, its lines and its characters per line. Strips and door plates can have a marker of their own.

rule-ew-mfg-001 = { $count ->
        [one] 1 wire of { $cabinet } has no length: Route gives it one, or type it
       *[other] { $count } wires of { $cabinet } have no length: Route gives them one, or type it
    }
    .title = Wires without a length
    .hint = Run Route on the cabinet's panel page, or type a wire's length in the Connections table.

rule-ew-mfg-008 = The end of { $wire } at { $at } cannot be made: { $reason ->
       *[fine_into_idc] a fine-stranded wire into an insulation-displacement clamp
    }
    .title = End cannot be made
    .hint = Give the wire a part of a solid or stranded wire, or land it on a clamp that takes fine strands.

rule-ew-mfg-009 = The end of { $wire } at { $at } set by hand does not fit: { $form ->
        [size] a ferrule for { $range } mm² on a { $csa } wire
        [twin] a twin ferrule with no second wire
       *[colour] a ferrule of colour { $colour } where the stock's for it is { $stock }
    }
    .title = End set by hand does not fit
    .hint = Reset the end to the rule, choose a part of the wire's size, or set the other wire on the clamp to a twin ferrule as well.

rule-ew-mfg-020 = { $strip } has no end plate after its last terminal { $terminal }
    .title = Strip without an end plate
    .hint = Add an end plate after it in the strip editor (Add accessory, kind End plate), or name the end plate in the terminal's part, under Accessories, so every strip gets it.

rule-ew-mfg-021 = The bridge { $bridge } of { $strip } (terminals { $over ->
        [yes] { $head } and { $last }, over { $passed }
       *[no] { $first } to { $last }
    }) has no part
    .title = Bridge without a part
    .hint = Choose a part in the strip editor's Bridge part cell; the parts list and the assembly list name it then.

rule-ew-mfg-022 = Wire { $wire } is cut from { $part }, whose { $form ->
        [size] size is not the wire's { DECIMAL($csa) }
        [colour] colour is not the wire's { $colour }
       *[both] size and colour are not the wire's { DECIMAL($csa) } { $colour }
    }
    .title = Wire part does not match the wire
    .hint = Give the wire a part of its size and colour, or leave its part empty so that it takes the first one of the workshop stock; the lists print the wire's own size and colour.

rule-ew-mfg-023 = The workshop stock has no wire of { DECIMAL($kinds) }{ $more ->
        [none] {""}
       *[other] {" "}and { $more } more
    }, so the wire, cut and order lists name no part for { $count ->
        [one] 1 wire
       *[many] { $n } wires
    }.
    .title = No wire part for a wire
    .hint = Where Add the generic stock is offered here, it has a wire of one of these sizes and colours. For any other, add a wire part to the stock under Edit stock…, or give the wire a part in its Properties.

rule-ew-pot-004 = Wire { $wire } is green-yellow but carries { $potential }{ $typed ->
        [yes] {" "}({ $type })
       *[no] {""}
    }: green-yellow is for protective earth only. If the colour was set by hand on the wire, clear it there; otherwise give the wire another colour in its Properties.
    .title = GNYE on a non-PE potential
    .hint = Use green-yellow only for protective conductors; give the wire another colour.

rule-ew-pot-005 = Wire { $wire } is blue but carries { $potential }{ $type ->
        [none] {""}
       *[other] {" "}({ $type })
    }: in a project with a neutral, blue marks the neutral. If the colour was set by hand on the wire, clear it there; otherwise give the wire another colour, or use a cable whose blue core carries the neutral.
    .title = BU on a non-N conductor
    .hint = Use another colour for the wire, or a cable whose blue core carries the neutral.

rule-ew-pot-006 = PE wire { $wire } has { DECIMAL($pe) }, below the { DECIMAL($required) } mm² required for the { DECIMAL($line) } mm² line conductors at { $at }{ $verified ->
        [yes] {""}
       *[no] {" "}(the sizing table is not verified against the standard)
    }. Make it at least { DECIMAL($required) } mm² in its Properties.
    .title = PE undersized
    .hint = Increase the protective conductor's cross-section to the required size.

rule-ew-pot-008 = { $form ->
        [terminal] { $terminal } is bonded to the rail but has no location, and the project has { $locations } own locations; the terminal joins no location's PE node
       *[island] The protective earth at { $at } on page { $page } reaches neither the incoming PE nor an earth symbol{ $location ->
            [main] {""}
           *[node] {" "}of { $node }
        }. Connect it to the PE rail or to an earth symbol, or put its PE terminal on a bonded rail.
    }
    .title = PE island
    .hint = Every protective earth must reach the incoming PE: connect each PE conductor to the PE rail or to an earth symbol (an earth symbol stands for the cabinet's earth), or put its PE terminals on a bonded rail.

rule-ew-pot-009 = { $cp_shared ->
        [yes] { $cp_tag } pin { $cp_pin } ({ NUMBER($cp_nth, type: "ordinal") ->
            [one] { $cp_nth }st
            [two] { $cp_nth }nd
            [few] { $cp_nth }rd
           *[other] { $cp_nth }th
        })
       *[no] { $cp }
    } has no wire{ $unused ->
        [yes] {" "}(marked not used)
       *[no] { $near ->
            [yes] , and the mark { $mark } stands right beside it without joining it. Join the two with the quick fix, or draw a wire to it.
           *[no] . Draw one to it, or right-click it and choose Mark not used.
        }
    }
    .title = Connection point without a wire
    .hint = Open the message: its page opens with the device selected. Draw a wire to the connection point, or right-click it and choose Mark not used when it stays free on purpose.

rule-ew-pot-010 = { $form ->
        [size] { $cp }{ $has_part ->
            [yes] { " (" }{ $part_number }{ ")" }
           *[no] { "" }
        } takes { $range } mm²; { $wire } of { DECIMAL($csa) } lands on it. Land it on a clamp made for its size.
       *[count] { $cp }{ $has_part ->
            [yes] { " (" }{ $part_number }{ ")" }
           *[no] { "" }
        } takes { $max ->
            [one] 1 conductor
           *[other] { $max } conductors
        }; { $count } land on it. Land one on another clamp, or give two of one size a twin ferrule.
    }
    .title = Clamp capacity exceeded
    .hint = Land a wire on another clamp, give two wires of one size a twin ferrule where the clamp takes one, or land a wire of another size on a clamp made for it. Where the two wires meet at a junction, right-click it and give another clamp the two in Junction sequence….

rule-ew-pot-011 = { $potential }: it is unclear which wire feeds { $place ->
        [junction] the junction { $at ->
            [cell] at { $cell } on folio { $page }
           *[folio] on folio { $page }
        } (wires { $wires })
        [ip] the interruption points { $group } (wires { $wires })
       *[other] a junction or a group of interruption points
    }; draw one wire into it from the supply side
    .title = Junction feed ambiguous
    .hint = Draw the junction so that one end feeds it, or right-click it and set its wiring order in Junction sequence….

rule-ew-pot-012 = { $form ->
        [ring] The wire { $wire } closes a ring: its wires lead back to where they started, so it is left out of the wire list. Take one wire of the ring away, or confirm that the ring is meant.
       *[other] A wire closes a ring in the drawing and is left out of the wire list. Take one wire of the ring away, or confirm that the ring is meant.
    }
    .title = Wires in a ring
    .hint = Remove the wire that closes the ring, or confirm that the ring is intended.

rule-ew-pot-013 = { $device } { $form ->
        [isolating] is an N-isolating terminal on { $from } → { $to }: right as drawn, the neutral is opened only to test it.
       *[switching] opens the neutral { $from } → { $to } without the phase{ $loads ->
            [one] {" "}(load { $load } stays connected to { $line })
            [many] {" "}({ $stranded })
           *[none] {""}
        }: what is behind it stays live while it looks switched off. Put the contact in the phase, or use a device that opens phase and neutral together, such as a two-pole breaker.
    }
    .title = N switching
    .hint = Move the contact into the line conductor, or use a device that opens L and N together.

rule-ew-pot-014 = { $form ->
        [conductor] A section of wire { $wire } is drawn on another cable core; the wire keeps the core it starts on. Draw the whole wire on one core.
        [override] A section of wire { $wire } sets a value the wire already has from another section; the first value applies. Set it in one place.
       *[other] A section of a physical wire conflicts with another section of it. Give the wire one set of properties.
    }
    .title = Physical-wire conflict
    .hint = Give the physical wire one set of properties, or split it into separate wires.

rule-ew-pot-015 = Wire number { $number } is printed on { $count } wires that are not one conductor
    .title = Wire-number conflict
    .hint = Give each wire its own number, or join the wires if they are one conductor. Where the wires of a potential share its number on purpose, choose Number wires by potential (Draw ▸ Connect ▸ Wire numbers).

rule-ew-pot-016 = Wire { $wire } has { $member ->
        [csa] its cross-section { DECIMAL($value) }
        [colour] its colour “{ $value }”
        [wire_part] its wire part
        [insulation] its insulation
        [function] its wire function
        [shielded] shielded
       *[twisted] twisted
    } set by hand, which it gets anyway. Remove that setting.
    .title = Redundant override
    .hint = Remove the override; it sets the value the wire takes anyway.

rule-ew-pot-017 = { $first } has more than one name: { $names } are wired together. Give them one name, or take away the wire that joins them.
    .title = Two potential names
    .hint = Keep one definition of the potential, or rename the interruption points to one name.

rule-ew-pot-021 = { $cp_shared ->
        [yes] { $cp_tag } pin { $cp_pin } ({ NUMBER($cp_nth, type: "ordinal") ->
            [one] { $cp_nth }st
            [two] { $cp_nth }nd
            [few] { $cp_nth }rd
           *[other] { $cp_nth }th
        })
       *[no] { $cp }
    } is on { $potential }, which reaches no supply: the load is fed but not returned; connect it to the return conductor (0 V, N)
    .title = Load not returned
    .hint = Wire the load's return side to the return conductor of its supply (0 V, N), or link it to the module's return pin.

rule-ew-pot-022 = Wire { $wire } has its cross-section { DECIMAL($size) } set by hand, below the { DECIMAL($needed) } that the { DECIMAL($current) } A rating of { $device } needs by the current table (IEC 60204-1 Table 6, method B2). Take the proposed size.
    .title = Cross-section below its protection
    .hint = Take the proposed size, or a larger one, or protect the wire by a device of a lower rating.

rule-ew-pot-023 = No supply reaches { $devices }{ $more ->
        [none] {""}
       *[other] {" "}and { $more } more
    }. { $count ->
        [one] Its rating sizes
       *[many] Their ratings size
    } no wire and the voltage there is not judged. Say what comes in with Supply comes in here… at the terminals that feed { $count ->
        [one] it
       *[many] them
    }.
    .title = No supply
    .hint = Say what comes in: right-click the terminals that feed the device and choose Supply comes in here…, or place the supply with Draw ▸ Supply….

rule-ew-pot-024 = Cable { $cable } has { $count ->
        [one] core { $cores }
       *[many] cores { $cores }
    } of { DECIMAL($size) }, below the { DECIMAL($needed) } that the { DECIMAL($current) } A rating of { $device } needs by the current table (IEC 60204-1 Table 6, method B2). Choose a cable with larger cores, or protect it by a device of a lower rating.
    .title = Cable cores below their protection
    .hint = Choose another part for the cable, or write a larger size in Cable… where it has none; or put a device of a lower rating before it.

rule-ew-pot-025 = { $protection ->
        [unrated] { $origin } has no rated current: { $count ->
            [one] wire { $wires } behind it is
           *[many] wires { $wires }{ $more ->
                [none] {""}
               *[other] {" "}and { $more } more
            } behind it are
        } not sized by it. { $form ->
            [bare] Choose a part for { $origin } that states its Rated current.
           *[device] Type the Rated current of { $origin } at its part in Parts, or in its Properties.
        }
       *[supply] { $count ->
            [one] Wire { $wires } takes its
           *[many] Wires { $wires }{ $more ->
                [none] {""}
               *[other] {" "}and { $more } more
            } take their
        } current from the supply{ $supply ->
            [none] {""}
           *[named] {" "}{ $origin }
        } before any protective device, and nothing says what protects that supply, so { $count ->
            [one] its
           *[many] their
        } size does not answer to it. { $form ->
            [project] Type the rated current of the protection before the supply point under Upstream rating in Project properties, or draw a protective device before { $count ->
                [one] it
               *[many] them
            }.
            [device] Type the Output current of { $origin }, in its Properties or in Parts, or draw a protective device before { $count ->
                [one] it
               *[many] them
            }.
            [bare] Choose a part for { $origin } that states its Output current, or draw a protective device before { $count ->
                [one] it
               *[many] them
            }.
           *[other] Draw the protective device that stands before { $count ->
                [one] it
               *[many] them
            }.
        }
    }
    .title = Wires whose protection is not known
    .hint = Type what protects the supply: for the project's supply the Upstream rating in Project properties, for a power supply, a battery or a transformer its Output current; or draw the protective device that stands before these wires. For a protective device, enter its Rated current at its part in Parts.

rule-ew-pot-026 = Clamp { $clamp } carries the protective earth on to { $lost }{ $more ->
        [none] {""}
       *[other] {" "}and { $more } more
    }, which { $count ->
        [one] loses
       *[many] lose
    } it when { $device } is taken out. Join the wires at { $form ->
        [named] { $join }
       *[none] a PE terminal or a PE bar
    } instead, and take one wire from there to { $device }.
    .title = Earth carried on by a device
    .hint = Join the protective conductors at a PE terminal, a PE bar or an earth symbol, and take one wire from there to each device. Where wires meet at a junction, open Junction sequence… and put the device last, or switch it to a star.

## EW-RDS (EW-IEC81346): reference designations

rule-ew-rds-001 = { $device } does not parse as an IEC 81346 designation: { $reason ->
        [empty] empty reference designation
        [prefix] missing prefix sign (such as '-' or '+')
        [unexpected] unexpected character { $char } (U+{ $code })
        [empty-level] prefix sign or separator without a level
        [invalid] character { $char } (U+{ $code }) not allowed here
        [whitespace] white space inside the designation
        [order] aspects out of canonical order
        [repeated] aspect appears more than once
        [empty-cp] empty connection point after ':'
        [cp-without-product] connection point without a product designation
        [empty-signal] empty signal designation after ';'
       *[other] { $detail }
    }
    .title = Designation does not parse
    .hint = Correct the designation to the reference designation syntax of IEC 81346.

rule-ew-rds-002 = the structure code { $code } contains separator characters; tools that read exported designations may split it into several levels
    .title = Separator in a structure code
    .hint = Remove the separator from the code, or use a structure level instead.

rule-ew-rds-003 = { $device }: the letter { $letter } does not fit what the device is; the identifier set { $set } suggests { $suggested }{ $verified ->
        [yes] {""}
       *[no] {" "}(the set is not verified against the standard)
    }
    .title = Letter code against function
    .hint = Type the suggested letter in the device's name in Properties, or keep the name if its letter is meant.

rule-ew-rds-004 = “{ $tag }” is printed by { $count } devices
    .title = Duplicate designation
    .hint = Give one of the devices another designation.

rule-ew-rds-007 = { $device }: the letter code { $letter } uses reserved letters: { $io_form ->
        [none] {""}
       *[other] { $io } is not used in letter codes
    }{ $class_form ->
        [after] ; the identifier set { $set } reserves the class letter { $class }
        [alone] the identifier set { $set } reserves the class letter { $class }
       *[none] {""}
    }{ $other ->
        [yes] ; the identifier set reserves it
       *[no] {""}
    }
    .title = Reserved letters
    .hint = Avoid the letters I and O in a letter code; choose another letter.

rule-ew-rds-009 = the { $kind ->
        [letter] letter code
        [frozen] frozen tag
       *[designation] terminal designation
    } { $text } of { $device } contains non-Latin characters that look like Latin ones: { $chars }; search and cross-references cannot find it; retype it in Latin letters
    .title = Confusable character
    .hint = Replace the character by its plain Latin form.

rule-ew-rds-010 = the structure codes { $codes } differ only in separators or case; merge them into one node and keep the other spellings as aliases
    .title = Structure-code variants
    .hint = Merge the structure nodes whose codes differ only in spelling.

## EW-REL: the release gate

rule-ew-rel-001 = revision { $revision }: { $form ->
        [author] author not set; set it with Check ▸ Revision ▸ Set author
        [checker] checker not set; the checker approves the revision
        [four-eyes] the checker is the author ({ $role ->
            [customer] customer
            [end_user] end user
            [panel_builder] panel builder
            [author] author
            [checker] checker
            [engineer] engineer
           *[other] { $role }
        }); four eyes need another party
        [sign-off] sign-off missing; the checker approves the saved revision
       *[stale] the sign-off does not match the saved content (edited after approval); approve it again
    }
    .title = Four eyes
    .hint = Set the author, then let another party approve the saved revision; approve again after a content edit.

rule-ew-rel-004 = revision { $revision }: { $form ->
        [format] the label is not in the project's revision label format { $pattern }
       *[order] the open revision's label does not follow { $later }; revision labels increase, the open revision last
    }
    .title = Revision label order
    .hint = Give the revision a label in the project's label format that follows every earlier label.

## EW-TERM: terminals

rule-ew-term-001 = a terminal of { $strip } has no designation
    .title = Terminal without designation
    .hint = Give the terminal a designation.

rule-ew-term-002 = { $form ->
        [taken] designation { $designation } is taken on { $end ->
            [untagged] the strip
           *[named] { $strip }
        } ({ $count } terminals){ $remedy ->
            [free] ; use { $free }
            [swap] ; swap { $old } ↔ { $designation } in one transaction (terminal.designate)
            [both] ; use { $free } or swap { $old } ↔ { $designation } in one transaction (terminal.designate)
           *[none] {""}
        }
       *[used] designation { $designation } is used by { $count } terminals of { $end ->
            [untagged] the strip
           *[named] { $strip }
        }
    }
    .title = Duplicate designation
    .hint = Renumber the strip, or give one of the terminals another designation.

rule-ew-term-003 = spare terminal { $terminal } is wired on its field side; wire it on the other side or clear its spare state
    .title = Spare wired on the field side
    .hint = Remove the field-side wire, or make the terminal a used terminal.

rule-ew-term-004 = bridge group { $group } of { $strip } is invalid: { $shafts ->
        [yes] { $sep_shafts }it runs over { $shaft_count } shafts
       *[no] {""}
    }{ $reaches ->
        [yes] { $sep_reaches }it reaches { $reached }
       *[no] {""}
    }{ $overlaps ->
        [yes] { $sep_overlaps }it and bridge group { $overlapped } reach over each other on one shaft
       *[no] {""}
    }; a bridge group joins terminals of one strip on one shaft, and may pass a terminal between them
    .title = Bridge group invalid
    .hint = Bridge terminals of one strip only, and give two bridges that reach over each other a shaft each, or use a wire.

rule-ew-term-005 = { $terminal } is bonded to the rail but has no PE connection point; the terminal joins no location's PE node
    .title = Rail bonding on a non-PE terminal
    .hint = Clear the rail bonding, or make the terminal a PE terminal.

rule-ew-term-006 = { $terminal } lies on wire { $wire } without joining it; connect it to the wire or move it
    .title = Terminal on a wire it does not join
    .hint = Connect the terminal into the wire, or move it off the wire.

rule-ew-term-007 = { $count ->
        [one] { $terminals } is turned the wrong way: its { $wires ->
            [one] wire to { $far } lies
           *[many] wires to { $far } lie
        } on the cabinet's side
       *[many] { $terminals } are turned the wrong way: their wires to { $far } lie on the cabinet's side
    }
    .title = Terminal turned the wrong way
    .hint = Swap the sides of the terminals, or set the strip's field side to the side their wires lie on.

## collisions after a merge

rule-ew-core-013 = { $collision } after a merge; { $keeper ->
        [frozen] the record with the frozen tag
       *[oldest] the oldest record
    } keeps it, and { $others ->
        [many] the others
       *[one] the other
    } must change
    .title = Collision after a merge
    .hint = Renumber the newer device with the quick fix, or give one of the records another number.

## EW-IMP: the import findings of the migration report

rule-ew-imp-001 =
    .title = Input limit exceeded; item or file refused
    .hint = Split the source into smaller files, or remove the items above the limit, and import again.

rule-ew-imp-002 =
    .title = Malformed or refused item skipped
    .hint = Correct the item in the source, or draw it again in this project.

rule-ew-imp-003 =
    .title = Unresolvable reference dropped
    .hint = Draw the missing connection or link again in this project.

rule-ew-imp-004 =
    .title = Content dropped by design
    .hint = Nothing to do: this content has no counterpart in a project; redraw it if it is needed.

rule-ew-imp-005 =
    .title = Object inferred, review
    .hint = Check the inferred object and confirm or split it.

rule-ew-imp-006 =
    .title = Font substituted
    .hint = Nothing to do, or choose another text style if the substitute prints differently.

rule-ew-imp-007 =
    .title = Value mapped through an alias table
    .hint = Check the mapped value; revert it or choose another where the alias is wrong.

rule-ew-imp-008 =
    .title = Value ElektraWatt does not have
    .hint = Do what the message says, or choose a value the project knows. Some messages have a quick fix.

rule-ew-imp-009 =
    .title = Print-equivalence deviation
    .hint = Compare the computed text with the source's printed text and correct the one that is wrong.

rule-ew-imp-010 = { $record } was removed in { $file }; it is kept here. Delete it if it is no longer needed.
    .title = Removed in the source, kept here
    .hint = Delete the record if it is no longer needed; otherwise keep it.

rule-ew-imp-011 = { $record } was changed both in { $file } and here; this project's version is kept.
    .title = Changed in the source and here, kept here
    .hint = Compare the source's change with this project's and take over what is needed by hand.

rule-ew-imp-101 =
    .title = Stored label differs from the formula result
    .hint = Use the computed tag, or keep the stored label as a tag of its own (Frozen tag in Properties).

rule-ew-imp-103 =
    .title = Label kept as the drawing had it
    .hint = Keep it, or let the numbering give the tag with the quick fix.

rule-ew-imp-104 =
    .title = Per-folio title-block value conflict
    .hint = Create the revisions the folios name and drop the per-page values.

rule-ew-imp-109 =
    .title = Strip segments merged into one strip
    .hint = Nothing to do, or split the strip if its segments are separate strips.

rule-ew-imp-115 =
    .title = Folio-report pair names differ
    .hint = Rename one side of the pair, or set the pairing to chain mode.

rule-ew-imp-116 =
    .title = Slave without master, or master above its slaves
    .hint = Link the slave to its master, or reduce the master's links.

rule-ew-imp-117 =
    .title = Default folio-index formula
    .hint = Switch the folio references to the folio label.

rule-ew-imp-118 =
    .title = Junction wiring assumed
    .hint = Set the junction's wiring to Chain where the source wired it so.

rule-ew-imp-119 =
    .title = Element that came in as a box
    .hint = Click one on the page and choose What it is… in its Properties, or keep the box.

rule-ew-imp-120 =
    .title = Shared element UUID disambiguated
    .hint = Nothing to do: each copy got its own record.

rule-ew-imp-122 =
    .title = Unlabelled element, tag synthesised
    .hint = Give the device a label; its tag prints "?" until then.

rule-ew-imp-124 = { $device } is drawn with { $drawn }, and the lists print the pins of its part there: { $printed }. Change symbol… draws it as its part
    .title = Drawing prints other pins than the part
    .hint = The element keeps the drawing it was imported with. Choose Change symbol… in the symbol's menu and take one that prints the part's pins. If the wires then cross in the symbol, mirror it top to bottom. Or leave the drawing as it is.

rule-ew-imp-102 =
    .title = Structure-code spelling variants
    .hint = Merge the variants into one structure code and keep the others as aliases.

rule-ew-imp-105 =
    .title = Per-folio description kept as an override
    .hint = Drop the override to print the project description again, or keep it.

rule-ew-imp-114 =
    .title = Imported text styles not bound to slot kinds
    .hint = Apply the text style the slot kind names.

# The quick fixes' labels: the window's text of a fix by its key (`QuickFix::key`); the en-GB
# text is the fix's English label, which the CLI and the JSON print.
fix-take-proposed-size = Take the proposed size
fix-drop-override = Drop override
fix-variant-own = Use the part's own number
fix-route = Route
fix-next-free-address = Give it the next free address, { $p0 }
fix-anchor-graphics-centre = Anchor at the graphics centre
fix-renumber-newer = Renumber the newer
fix-unfreeze-tag = Unfreeze the tag
fix-realise-primary-part = Realise the primary part
fix-rebind-map-channel = Rebind to the map's channel
fix-declare-pelv-bond = Declare 0 V–PE bond (PELV)
fix-mark-cp-unused = Mark not used
fix-reset-end = Reset to the rule
fix-add-end-plate = Add the end plate { $p0 } after { $p1 }
fix-plug-sensor = Plug into { $p0 } of { $p1 }
fix-remove-mount = Remove the mount
fix-join-mark = Join the pin and the mark
fix-plc-take-out = Take it out of the rack
fix-plc-part-use-clear = Take the PLC data from the first part that has them
plc-part-use-none = { $p0 } sits in the PLC as a module and takes its PLC data from a part it does not have
fix-plc-bind-pins = Bind the channels to their pins
fix-blank-position = Blanking plate on position { $p0 }
fix-edit-part = Edit part…
fix-open-bus-symbol = Open the bus symbol
fix-choose-part = Choose part…
fix-place-gland-bottom = Place on the bottom
fix-choose-gland = Choose gland…
fix-open-cable = Open the cable…
fix-junction-sequence = Junction sequence…
fix-say-supply = Say what comes in…
fix-open-project-supply = Open Project properties
fix-type-output-current = Type the output current…
fix-type-rated-current = Type the rated current…
fix-edit-stock = Edit stock…
fix-add-generic-stock = Add the generic stock
fix-make-cable = Make a cable of them…
fix-make-cable-one = Make a cable of it…
fix-take-gland = Take { $p0 }
fix-remove-hole = Remove the hole
fix-swap-sides = Swap sides
fix-workshop-stock = Workshop stock…
fix-field-side = Set the field side of { $p1 } to side { $p0 }
fix-drop-lost-choices = Drop the choices that find no hole
fix-draw-valves = Draw its valves in the valve terminal
fix-continue-drawing = Continue the drawing
fix-turn-round = Turn it round
fix-screw-in = Screw it in
fix-take-fitting-off = Take the fitting off
fix-number-tubes-anew = Number the others anew
fix-number-by-potential = Number wires by potential
fix-take-tube-number-off = Take the number off the others
terminal-parts-no-folio = ; the section has no free page number after { $p0 }
fix-plug-open-ports = Plug the open ports
fix-text-style-minimum = Set to 1.2 mm

# The words a rule prints where a record has no name of its own: a rule passes them to its pattern by key,
# and each language prints its own.
title-field-object = Name on the drawings
title-field-document-title = Document title
title-field-description = Project description
title-field-long-description = Long description
title-field-drawing-id = Drawing number
title-field-reference = Job number
title-field-created = Created
title-field-customer = Customer
title-field-end-user = End user
title-field-panel-builder = Panel builder
title-field-author = Author
title-field-checker = Checker
title-field-engineer = Engineer
word-cable = cable
word-without-a-tag = without a tag
word-assembly = assembly
word-a-location = a location
word-a-device-without-designation = a device without designation
word-a-missing-part = a missing part
word-an-unknown-profile = an unknown profile
word-a-connector = a connector
# A scope of EW-CORE-083 by its name.
word-scope-folio = folio { $p0 }
word-scope-potential = potential { $p0 }
word-scope-configuration-project = configuration project { $p0 }
word-scope-logical-net = logical net { $p0 }
word-scope-physical-net = physical net { $p0 }
word-scope-of-kind = a { $p0 } scope
# A load a contact leaves connected (EW-POT-013), and a character that looks like a Latin one (EW-RDS-009).
word-stranded-load = load { $p0 } stays connected to { $p1 }
word-lookalike = { $p0 } (looks like { $p1 })
word-none = none
word-the-rail-at = the rail at { $p0 }
word-a-surface = a surface
word-hole-of = { $p0 } ({ $p1 })
word-terminal = terminal
word-strip = strip
word-external-end = external point { $p0 }
word-another-strip = another strip
word-valve = valve
word-the-valve = the valve
word-a-module = a module
word-a-role-of-a-newer-format = a role of a newer format
word-a-drawn-page = a drawn page
word-a-section-divider = a section divider
word-a-report-page = a report page
word-the-strip = the strip
word-a-device-that-is-not-a-terminal = a device that is not a terminal
word-the-project = the project
word-a-logical-bus-net = a logical bus net
word-a-physical-bus-net = a physical bus net
word-a-connection-point-of-another-page = a connection point of another page
word-its-target = its target
word-the-station = the station
word-a-station = a station
word-an-f-module = an F-module
word-the-sensor = the sensor
word-the-cable = the cable
word-the-device = the device
word-current-newer = a current of a newer format
word-earthing-floating = floating
word-earthing-newer = an earthing of a newer format
# The text styles by the names the Text styles page lists them under (`messages::text_style_name`).

rule-ew-imp-251 =
    .title = Drawing without a unit, read in the chosen unit
    .hint = Check the drawing's size; import it again in the right unit if it is wrong.

rule-ew-imp-252 =
    .title = SHX font drawn in a bundled font
    .hint = Check the texts: their widths may differ from the SHX font's.

rule-ew-imp-253 =
    .title = Drawing entity not imported
    .hint = Draw what the entity showed by hand, or import a 2D export of the drawing.

rule-ew-imp-254 =
    .title = External file not opened
    .hint = Place the file the drawing refers to yourself if the page needs it.

rule-ew-imp-255 =
    .title = Hatch pattern reduced to its outline
    .hint = Draw the hatch's fill by hand if the page needs it.

rule-ew-imp-257 =
    .title = DWG converted by the ODA File Converter
    .hint = Compare the page with the DWG: the conversion is the converter's.
rule-ew-plc-016 = configuration project { $cfg } changed since the { $format ->
        [aml] AML
        [tia_xlsx] tag table
        [plcopen] PLCopen
       *[other] PLC
    } { $direction ->
        [import] import
       *[export] export
    }{ $date ->
        [none] {""}
       *[other] {" "}of { $date }
    }: { $count } object(s) differ ({ $objects }{ $more ->
        [none] {""}
       *[other] {" "}and { $more } more
    }); export it again, or import the PLC's file
    .title = Exchange drift
    .hint = Export the configuration project again, or import the file of the PLC software.

rule-ew-prc-002 = { $form ->
        [device] instrument tag { $tag } has no device any more; apply the instrument list again, or remove the tag from it
       *[channel] instrument tag { $tag } ({ $signal }) has no channel: no spare { $signal } channel was free; add a module or free a channel, then apply the instrument list again
    }
    .title = Open instrument tag
    .hint = Add a module or free a channel of the tag's kind, then apply the instrument list again.

rule-ew-imp-206 =
    .title = Report column not mapped
    .hint = Map the column in the report's column mapper and import the report again, or leave it out on purpose.

rule-ew-imp-207 =
    .title = Multi-level terminals folded
    .hint = Check the terminal's levels against the report.

## Words another part of the program wrote: the store's integrity findings, the text an importer stored, an importer's quick fix

words-as-written = { $p0 }
# A finding's subject in words (what the message is about), rendered where the message is.
subject-waiver = waiver { $p0 }
subject-ip = interruption point { $p0 }
subject-tbd = TBD { $p0 }
subject-wire = wire { $p0 }
subject-toc = table of contents
subject-folio-style = folio { $p0 }: { $p1 }
subject-pair = { $p0 } { $p1 }
subject-revision = revision { $p0 }
subject-cp = { $p0 }:{ $p1 }
subject-bridge-group = { $p0 } bridge group { $p1 }
subject-rail-at = the rail at { $p0 }
subject-duct-at = the duct at { $p0 }
subject-carrier-at = the carrier at { $p0 }
subject-conflict-target = { $target ->
        [project] the project
        [device] device { $tag }
        [page] folio { $page }
        [function] a function of device { $tag }
        [connection-on] connection from { $from } to { $to } on folio { $page }
        [connection] connection from { $from } to { $to }
       *[other] { $kind }
    }
subject-conflict-file = { $file ->
        [page] the file of folio { $name }
        [layout] the layout file of { $name }
        [a-layout] a layout file
        [a-page] a page file
        [import] an import's file
       *[path] { $name }
    }

## The words that join the items of a list in a finding

join-comma = {", "}
join-and = {" and "}
join-wire = –
join-connection = {" → "}
join-sentence = {" "}
join-semicolon = {"; "}
# Between two reserved letters I and O (EW-RDS-007): each is its own clause in English.
join-reserved-letters = {" is not used in letter codes; "}
