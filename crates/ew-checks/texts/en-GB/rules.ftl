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
    .hint = Correct the line in a text editor with the format reference, or restore it from git.

rule-ew-core-008 = { $form ->
        [duplicate_number] { $module } has a second channel numbered { $number }. A module has one channel per number, so this one is not printed
        [channel] channel { $channel } belongs to { $module }, which is not a PLC module. Delete the channel or make { $module } a module again
        [end] a line is not drawn because it ends at a pin that { $device } does not have. Delete it and draw it again
       *[form] folio { $page }: { $names ->
            [both] the frame for page type { $type } uses form copy { $type_copy }, and the default frame uses form copy { $default_copy }
            [type] the frame for page type { $type } uses form copy { $type_copy }
           *[default] the default frame uses form copy { $default_copy }
        }, which is not in the project. The page uses the next frame
    }.
    .title = Dangling reference
    .hint = Restore the referenced record, or remove the reference with the quick fix.

rule-ew-core-009 =
    .title = Duplicate record ID
    .hint = Delete the extra line in a text editor, or give its record a new ID where both are wanted.

rule-ew-core-010 =
    .title = Record in the wrong file
    .hint = Save the project. This moves the record to the correct file.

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
        }. Its lines are in a conflict record.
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
    .hint = The next change to the record repairs this. You can also restore the file from git.

rule-ew-core-014 =
    .title = Library copy modified
    .hint = Embed the copy from the library again, or keep the change.

rule-ew-core-015 =
    .title = Asset missing
    .hint = Import the asset again or restore the file from git, and delete the damaged file.

rule-ew-core-016 =
    .title = Data from a newer format
    .hint = Open the project in the newer version of ElektraWatt that saved it, or update ElektraWatt.

rule-ew-core-017 =
    .title = Malformed known variant
    .hint = Enter the value again in Properties.

rule-ew-core-018 =
    .title = Unknown derivation profile
    .hint = Open the project in a version of ElektraWatt that has this profile.

rule-ew-core-019 =
    .title = Reader limit exceeded
    .hint = Split or repair the file outside ElektraWatt, and check where the project came from.

rule-ew-core-021 = folio { $page } is outside the folio range { $from }–{ $to } of section { $section }. Renumber the page or move it to the section whose range contains { $number }.
    .title = Folio outside its section
    .hint = Renumber the page within the folio range of the section, or move it to the section with the matching range.

rule-ew-core-022 = { $count } pages have folio { $page } ({ $kinds }). Give each page its own folio.
    .title = Folio collision
    .hint = Open the message to go to the pages. In Properties, change the Folio of all but one.

rule-ew-core-023 = folio { $page } overrides the project description in its title block with “{ $text }”
    .title = Title-block override
    .hint = Remove the override to print the bound project value again, or keep it if the page needs its own text.

rule-ew-core-025 = the page count of the table of contents could not be determined. It uses { $pages } pages, and all remaining rows are on the last page.
    .title = Table of contents without a fixed page count
    .hint = Shorten the generated table of contents or its page entries.

rule-ew-core-026 = { $family ->
        [terminal_diagram] strip { $device } is not in a terminal diagram
        [cable_overview_diagrams] cable { $device } is not in the cable overview and diagrams
       *[plc_overview] PLC station { $device } is not in a PLC overview
    }. Add a report block of that kind, or include it in an existing one.
    .title = Report coverage gap
    .hint = If you do not want the records on a report, exclude them from the report.

rule-ew-core-027 = the list on page { $list } has { $pages } outside the page range { $from }–{ $to } of section { $section }. Widen the range of the section or start the list on an earlier page.
    .title = List page outside its section
    .hint = Widen the page range of the section in Edit section…, or enter an earlier First page for the list.

rule-ew-core-028 = title page { $page } has empty cells: { $cells }. Fill them in with Title block fields…
    .title = Empty cells on the title page
    .hint = Use Title block fields… to fill in the cells. A value entered there is printed on every page.

rule-ew-core-031 = the colour { $colour } of core { $core } is not valid. { $codes } is not an IEC 60757 code or a company code of the colour profile.
    .title = Invalid core colour
    .hint = Choose a colour code of the core colour standard, for example BN instead of BR.

rule-ew-core-032 = core { $core } { $form ->
        [foreign] is not a core of the cable part { $part }
        [lacking] of the cable part { $part } is missing from the cable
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
    .hint = Take the cores of the cable part, or choose the part that has this core.

rule-ew-core-033 = { $cable } has no length yet. Enter it in Properties, or route the cable in the layout.
    .title = Cable without length
    .hint = Enter the length in the cable's Properties, route the cable in the layout, or choose a cable part with a fixed length. This is an error only in the check for delivery.

rule-ew-core-034 = { $form ->
        [field] the { $count ->
            [one] wire
           *[many] wires
        } from { $inside } to { $outside } { $count ->
            [one] is not in a cable: { $wires }. Make it a core of a cable
           *[many] are not in a cable: { $wires }. Make them cores of a cable
        }
       *[external] the external connection { $far ->
            [unknown] from an unknown location to { $inside }
           *[known] { $connection }
        } has no cable: { $count ->
            [one] wire { $wires } is
           *[many] wires { $wires } are
        } not a cable core. Add the cable and assign its cores
    }.
    .title = External connection without cable
    .hint = Add the cable that leaves the location and assign its cores to the wires.

rule-ew-core-036 = core { $core } is assigned to { $count } wires ({ $wires }). A core can have only one wire.
    .title = Core assigned twice
    .hint = Assign the core to one connection only, or use another core of the cable.

rule-ew-core-037 = shield { $core } is not connected at either end. Connect it at one end or at both ends.
    .title = Shield not connected
    .hint = Connect the shield to an earthing point, or mark it as not connected on purpose.

rule-ew-core-038 = { $cable } { $by ->
        [tick] is set to Pre-assembled
       *[length] has the fixed length of its part, like a pre-assembled cable
    }, but part { $part } is sold by the metre. The cable is not cut, and no gland or ferrules at the sensor are listed for it.
    .title = Pre-assembled cable from the reel
    .hint = For a cable from the reel, clear Pre-assembled and enter the length. For a cable with factory-made ends, choose a part that is sold by the piece.

rule-ew-core-041 = { $device } has no part, so it cannot be ordered from the parts list. { $form ->
        [lead] Choose one in Properties (Part). If the cable comes with { $of }, tick Pre-assembled instead.
       *[device] Choose one in Properties (Part).
    }
    .title = Device without part
    .hint = Open the message to go to the device's Properties. Under Part, choose a part from the library or your own part.

rule-ew-core-042 = part { $part } of { $device } has no { $missing ->
        [description] description
        [manufacturer] manufacturer
       *[both] description and no manufacturer
    }
    .title = Incomplete part data
    .hint = Complete the part's data in the library and update the embedded copy.

rule-ew-core-043 = placeholder part “{ $part }” (part number TBD) is used by { $users }. Choose the part before release.
    .title = Placeholder part
    .hint = Open the message to go to the devices. Under Part, choose the real part from the library or your own part.

rule-ew-core-044 = { $form ->
        [bus] { $end ->
            [connector] a connector
            [device] a device:{ $port }
            [ip] end { $port }
            [segment] a segment end
           *[named] { $port }
        }: the station address is TBD. Enter it before release
        [start] { $module }: the { $which ->
            [input] input
           *[output] output
        } start address is TBD. Enter it before release
       *[channel] { $module }: the address of channel { $number } is TBD. Enter it before release
    }.
    .title = Open Tbd value
    .hint = Open the message to go to the value that is still TBD.

rule-ew-core-045 = { $form ->
        [pins] { $device } has { $count } contacts with the same pins { $pins }. A wire on one contact is also listed on the other. Give each contact its own pins.
        [left] { $device } has a contact with pins { $pins } that its parts do not have.
       *[count] { $device } uses { $need_no } NO, { $need_nc } NC and { $need_co } changeover contacts. Its parts have { $have_no } NO, { $have_nc } NC and { $have_co } changeover.
    }
    .title = Auxiliary contacts exceed the part
    .hint = Remove contacts from the drawing, or choose a part with enough main and auxiliary contacts. If two contacts have the same pins, choose a part with separate pins for each contact, or enter other pins in Properties ▸ Connection points.

rule-ew-core-047 = { $form ->
        [cable] { $device } has no wires on its cores, but is still counted in the lists. Put wires on the cores, or delete the cable.
       *[device] { $device } is not drawn on any page. Its tag shows ? instead of the page number{ $part ->
            [yes] , and it is still counted in the parts list
           *[no] {""}
        }. Draw it on a page, or delete it if it is not needed.
    }
    .title = Device not drawn or not connected
    .hint = Open the message to go to the device's Properties. Drag the device from the Devices list onto a page, or delete it. For a cable, put its cores on wires with Draw ▸ Connect ▸ Connect cores…, or delete it.

rule-ew-core-085 = { $device } uses variant { $variant }, which { $part } does not have
    .title = Variant not in the part
    .hint = Choose a variant of the part in Properties ▸ Parts ▸ Variant. Until then, the lists show the part itself.

rule-ew-core-048 = { $device } is covered by { $form ->
        [covered-twice] { $count } order codes of { $assembly }. Its parts would be printed { $count } times
       *[uncovered] no order code of { $assembly }. Its own parts are listed beside the configured products in the assembly BOM
    }.
    .title = Order codes do not cover the children
    .hint = Add the missing children to an order code of the assembly, or remove them from the assembly.

rule-ew-core-051 = interruption point { $name } { $form ->
        [no-cp] has no connection point and cannot be paired
        [target] at { $at } is a target without a source. Place the source where the potential leaves, or change this mark to the source.
        [source] at { $at } is a source without a target. Place a target where the potential arrives, or change this mark to a target.
       *[unpaired] has no counterpart, so its wire has an open end
    }
    .title = Unpaired interruption point
    .hint = Place the missing source or target with the same name, or change the Direction of this mark in Properties.

rule-ew-core-052 = interruption point { $name }: { $form ->
        [flagged] { $count } points are flagged as star source. Keep the flag on one of them
       *[sources] there are { $count } source points and no star source. Set all but one to target, or flag one as the star source
    }.
    .title = Ambiguous interruption point
    .hint = Open the message to go to the interruption points. Change their direction or Star source in Properties.

rule-ew-core-053 = { $item }: { $form ->
        [outside] outside the frame. The anchor of the target has no cell
       *[empty] empty cell. Cell { $cell } contains no graphics of the target, because the anchor policy places the anchor outside them
    }.
    .title = Cross-reference cell invalid
    .hint = Restore the default anchor policy, or move the anchor to a cell that contains the graphics.

rule-ew-core-061 = { $name } is { DECIMAL($height) } mm high, too small to read on paper. Make it at least { DECIMAL($minimum) } mm in Text styles.
    .title = Text below minimum height
    .hint = Open the message to go to the style in Text styles. Make it at least 1.2 mm high there, or press Set to 1.2 mm.

rule-ew-core-062 = The text “{ $text }” of { $device } is too long for its cell { $place ->
        [off-grid] on folio { $page }
       *[cell] at { $cell }
    }. It is printed smaller than the minimum readable height of { DECIMAL($minimum) } mm, or runs out of the cell. Shorten the text, or add a space in the long word.
    .title = Text too long for its cell
    .hint = Shorten the function text of the device wired to that input or output, or add a space where the long word can break. You can also give the pins of the card more room.

rule-ew-core-063 = a text on folio { $page } has the size { $style }, which does not belong to a text style. Assign a text style to it.
    .title = Unstyled text size
    .hint = Give the text one of the project's text styles instead of a free size.

rule-ew-core-065 = description “{ $text }” of part { $part }{ $form ->
        [rating] {" "}contains the rating { $matches }. Move it to the technical data
       *[unit-format] : incorrect unit notation { $matches }. Put a space between number and unit, and write units as in SI
    }.
    .title = Technical data in the description
    .hint = Move ratings and technical data from the description to their own fields.

rule-ew-core-067 = { $line ->
        [tube] Tube
       *[wire] Wire
    } { $wire } crosses { $point ->
        [junction] the junction in { $pin }
        [junction-off-grid] a junction
       *[cp] { $pin }
    } without being connected to it, but looks connected on paper. Route it again so that it runs around the point.
    .title = Wire through a connection point
    .hint = Open the message to select the wire on its page. Press Route, or drag the round handles to keep the wire clear of the point.

rule-ew-core-068 = { $line ->
        [tube] Tube
       *[wire] Wire
    } { $wire } lies on top of { $other } on page { $page }, so on paper the two cannot be told apart. Route one of them again.
    .title = Wire along another wire
    .hint = Open the message to select both wires on their page. Press Route, or drag the handles of one wire, so that each wire has its own line.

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

rule-ew-core-071 = a graphic line ends on { $cp } but makes no electrical connection. Draw a connection instead.
    .title = Graphic line on a connection point
    .hint = Replace the graphic line with a connection.

rule-ew-core-072 = { $place ->
        [off-grid] A junction on folio { $page } connects four wires. Draw two T junctions instead.
       *[cell] The junction at { $cell } connects four wires. Draw two T junctions instead.
    }
    .title = Four-way junction
    .hint = Open the message to go to the junction. Move one branch one grid step, so that each junction connects three wires.

rule-ew-core-073 = { $line ->
        [tube] Tube
       *[wire] Wire
    } { $wire } has no route and is drawn as a dashed line.
    .title = Unrouted wire
    .hint = Use Route. If it finds no free path, drag the wire's handles or move the symbols.

rule-ew-core-074 = { $line ->
        [tube] Tube
       *[wire] Wire
    } { $wire } and { $other } have a bend at the same point { $place ->
        [off-grid] on folio { $page }
       *[cell] at { $cell }
    } without a junction, so they look connected on paper. Route one of them again.
    .title = Wires meet without joining
    .hint = Open the message to select both wires. Route one of them again, or drag a bend one grid step away.

rule-ew-core-075 = { $owner ->
        [free-text] The free text “{ $text }”
        [structure-box] The caption “{ $text }” of a structure box
        [ip] The text “{ $text }” of interruption point { $device }
        [wire] The number “{ $text }” of { $device }
        [mark] The cable mark “{ $text }”
       *[symbol] The text “{ $text }” of { $device }
    } overlaps the text “{ $other }” { $place ->
        [off-grid] on folio { $page }
       *[cell] at { $cell }
    }, so neither can be read. Move one of them.
    .title = Overlapping texts
    .hint = Drag one of the texts to a free place, or move its symbol. Wire numbers and cable texts cannot be dragged. Move the wire or the other text instead. A wire number needs a wire that is longer than the number. Move the parts further apart, or use Arrange and route.

rule-ew-core-076 = { $owner ->
        [free-text] The free text “{ $text }”
        [structure-box] The caption “{ $text }” of a structure box
        [ip] The text “{ $text }” of interruption point { $device }
        [wire] The number “{ $text }” of { $device }
        [mark] The cable mark “{ $text }”
       *[symbol] The text “{ $text }” of { $device }
    } overlaps { $symbol ->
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
    .title = Text overlaps a symbol
    .hint = Drag the text to a free place, or move the symbol. Wire numbers and cable texts cannot be dragged. Move the symbol or the wire instead. A wire number needs a wire that is longer than the number. Move the parts further apart, or use Arrange and route.

rule-ew-core-077 = { $symbol ->
        [ip] Interruption point { $device }
        [sensor-mark] The mark of sensor { $device }
       *[device] { $device }
    } { $form ->
        [outside] is outside the drawing area of page { $page }. { $symbol ->
            [sensor-mark] Drag the mark into the frame.
           *[device] Move it into the frame.
        }
        [pin] is on { $other_symbol ->
            [ip] interruption point { $other }
           *[device] { $other }
        }, but the page has no { $line ->
            [tube] tube between them. Move one of them three grid steps away and draw the tube.
           *[wire] wire between them. Move one of them three grid steps away and draw the wire.
        }
       *[part] overlaps { $other_symbol ->
            [ip] interruption point { $other }
            [sensor-mark] the mark of sensor { $other }
           *[device] { $other }
        }. { $symbol ->
            [sensor-mark] Drag the mark to a free place.
           *[device] Move one of them.
        }
    }
    .title = Overlapping symbols
    .hint = Open the message to select the symbols. Drag one of them to a free place.

rule-ew-core-081 = waiver { $waiver } for { $rule } { $form ->
        [not-evaluated] was not evaluated because the rule did not run in scheme { $scheme } ({ $mode } mode)
       *[unmatched] does not match any finding. Remove it or correct its target.
    }
    .title = Waiver matches nothing
    .hint = Remove the waiver, or correct its target to the finding it was meant for.

rule-ew-core-083 = rule { $rule } { $form ->
        [prevent] could not check the change because of an internal error, and the change was not made. Report the defect
       *[scope] could not be evaluated for { $scope } because of an internal error, and its findings there are missing. Report the defect
    }.
    .title = Rule not evaluated
    .hint = Report the defect. The findings of the rule in that scope are missing until it is fixed.

rule-ew-core-086 = { $form ->
        [page] Page { $page } has no location, so the devices drawn on it have none either: { $devices }{ $more ->
            [none] {""}
           *[other] {" "}and { $more } more
        }. They are not in a cabinet layout, and { $rules } cannot be checked for them. Enter a location in the page's Properties.
        [voltage] { $potentials }{ $more ->
            [none] {""}
           *[other] {" "}and { $more } more
        } { $count ->
            [one] has
           *[many] have
        } no voltage, so { $rules } cannot be checked for the project. { $how ->
            [gives] Enter the output voltage in Parts, at the pins of the card.
            [both] Enter it under Voltage in the potential's Properties, or enter the output voltage in Parts.
           *[voltage] Enter it under Voltage in the potential's Properties.
        }
       *[device] { $device } has no location. It is not in a cabinet layout, and { $rules } cannot be checked for it. Enter a location in Properties, or use Location… in the Devices list.
    }
    .title = Not checked
    .hint = Enter the missing data: a location for the page or device, or a voltage for the potential.

## EW-FL: fluid power

rule-ew-fl-001 = { $form ->
        [many] { $valve }: working ports { $ports } are open. Connect, plug or blank them
       *[one] { $valve }: working port { $port } is open. Connect, plug or blank it
    }.
    .title = Working port open
    .hint = Draw the working line, or close the port with a plug, a silencer or a blanking plate.

rule-ew-fl-002 = { $form ->
        [excess] { $valve }: solenoid { $solenoid } is bound to { $count } channels: { $channels }
        [undeclared] { $valve }: { $channel } is bound to a coil that the part does not have
       *[unbound] { $valve }: solenoid { $solenoid } is not bound to a PLC output. Bind one to it.
    }
    .title = Solenoids and their outputs
    .hint = Open the message to go to the valve. On a valve terminal with a bus node, the output is a channel of the valve terminal. On a multipin valve terminal, it is the output wired to the plug pin.

rule-ew-fl-004 = { $form ->
        [blank] { $module }: position { $position } is closed with blanking plate { $device }
       *[valve] { $module }: position { $position } has spare valve { $device }
    }
    .title = Spare positions
    .hint = Keep the spare valve or blanking plate, or fit a valve that is in use at the position.

rule-ew-fl-005 = the fluid net at { $at } has more than one medium: { $media }. Keep one medium per net.
    .title = Two media in one net
    .hint = Remove one of the medium definitions, or separate the nets.

rule-ew-fl-006 = { $form ->
        [od] tube { $tube } has an outside diameter of { DECIMAL($od) } mm, but port { $port } is for { DECIMAL($port_od) } mm
        [thread] tube { $tube }: fitting { $part } at { $port } is for { $fitting_thread }, but the port is { $port_thread }
        [stem] tube { $tube }: fitting { $part } at { $port } has a stem of { DECIMAL($fitting_thread) } mm, but the port is for { DECIMAL($port_thread) } mm
        [holds] tube { $tube }: fitting { $part } at { $port } is for { DECIMAL($fitting_thread) } mm, but the stem of the port is { DECIMAL($port_thread) } mm
        [fitting_od] tube { $tube }: fitting { $part } at { $port } is for a tube of { DECIMAL($fitting_od) } mm, but the tube is { DECIMAL($od) } mm
        [tee] the tee of tubes { $tubes }: { $part } does not fit tubes of { $sizes } mm
       *[rating] tube { $tube } is rated for { DECIMAL($rating) } bar, below the { DECIMAL($pressure) } bar in its net
    }
    .title = Tube does not fit
    .hint = Choose a tube that matches the port and the pressure of the medium, or change the fitting in the Tube table. The fitting of a tee is changed in its Properties.

rule-ew-fl-007 = { $missing ->
        [material] tube { $tube } is { DECIMAL($size) } mm but has no material. Set a material for the tube, or for the default tube of the medium or the project
       *[spec] tube { $tube } has no tube specification. Set a default tube for the medium or the project, or set the specification on the line
    }.
    .title = Tube without specification
    .hint = Open the message to go to the tube and set it there, or set one default tube for all tubes of the medium.

rule-ew-fl-008 = { $form ->
        [gallery] { $terminal }: gallery { $gallery } ({ $count } exhaust ports) has no silencer, collector line or closure.
       *[ports] Exhaust { $ports } has no silencer, collector line or closure.
    }
    .title = Exhaust open
    .hint = Fit a silencer, draw a collector line or close the exhaust.

rule-ew-fl-009 = { $device }: the coil is for { $voltage }, but { $feeds } { $count ->
        [one] feeds it
       *[many] feed it
    }.
    .title = Coil voltage
    .hint = Choose a part with a coil for this supply voltage, or feed the coil from a potential with the coil's voltage.

rule-ew-fl-010 = { $form ->
        [valve] { $device }: port { $port } has no compressed air. Draw the supply line to the port, or use Define medium at port there.
       *[gallery] { $device }: the valves have no compressed air because the supply of the valve terminal is not connected. Draw the supply line to the supply port, or use Define medium at port there.
    }
    .title = No supply
    .hint = Open the message to go to the port, then right-click it for Define medium at port.

rule-ew-fl-011 = { $valve } drives { $target }, but its working lines go to { $device }
    .title = Driven device does not match
    .hint = Link the valve to the device its lines go to, or draw the lines to the device it drives.

rule-ew-fl-012 = { $form ->
        [role] working port { $working } is connected to { $other } without a valve in between
       *[valve] { $ports } are ports of the same valve and are connected to each other
    }
    .title = Port-role conflict
    .hint = Open the message to go to the tube. Delete it, and draw each working line to a consumer.

rule-ew-fl-013 = { $form ->
        [both] { $parent }: position { $position } holds both { $a } and { $b }
        [modules] { $parent }: position { $position } holds both { $a } and { $b }
        [outside] { $module }: position { $position } is outside its { $count } valve positions
        [outside_free] { $module }: position { $position } is outside its { $count } valve positions. Free positions: { $free }.
        [outside_full] { $module }: position { $position } is outside its { $count } valve positions, and all positions are occupied
       *[empty] { $module }: position { $position } is empty. Fit a valve, or right-click the position and choose Blanking plate.
    }
    .title = Occupancy
    .hint = Open the message to go to the valve terminal. Each position takes one valve or blanking plate, and each module has its own position.

rule-ew-fl-014 = tube { $tube } crosses from { $from } to { $to } without a bulkhead
    .title = Tube crosses a location
    .hint = Add a bulkhead fitting where the tube leaves the location, or accept the crossing.

rule-ew-fl-016 = { $form ->
        [estimate] tube { $tube } has an estimated length of { DECIMAL($length) } m. Enter the length it is cut to.
        [no_location] tube { $tube } has no length, and { $end } has no location for an estimate. Enter the length in the Tube table.
       *[missing] tube { $tube } has no length. Enter it in the Tube table, or enter an estimate for its two locations in Fluid settings…
    }
    .title = Tube without a length
    .hint = Enter the length in the Tube table or in the tube's Properties. An estimate from Fluid settings… is enough while drawing, but a release requires an entered length.

rule-ew-fl-017 = { $form ->
        [leaves] { $sensor } ({ $position } on { $actuator }) is wired to { $terminals }, but from there it is not connected to an input in this project. Wire those terminals to an input, unless another control reads the sensor
       *[open] { $sensor } ({ $position } on { $actuator }) is not connected to an input. Plug it into an input, or draw it on an electrical page and wire it
    }.
    .title = Sensor without an input
    .hint = Plug the sensor into a free input with the link on its Input row, or draw its electrical symbol on an electrical page and wire it to an input.

rule-ew-fl-018 = { $actuator } moves { DECIMAL($load) } N. This is { $share } % of its { $force } N when advancing at { DECIMAL($pressure) } bar, above the project limit of { DECIMAL($warn) } %. Choose a larger piston or a higher pressure.
    .title = Load above the warning limit
    .hint = Use Replace part… to choose a cylinder with a larger piston. The warning limit is set in Fluid settings….

rule-ew-fl-019 = { $unit } passes { $approx ->
        [yes] ≈ { DECIMAL($passes) }
       *[no] { DECIMAL($passes) }
    } Nl/min including { DECIMAL($leakage) } % leakage, above its nominal flow of { DECIMAL($qn) } l/min. Choose a unit with a larger nominal flow, or lower the cycles.
    .title = Unit too small for the air flow
    .hint = The flow is the average demand at the cycles entered in the Actuator table. The Air consumption and force tab shows what it consists of.

rule-ew-fl-020 = { $actuator } needs { $need } Nl/min to move at { DECIMAL($speed) } mm/s at { DECIMAL($pressure) } bar, but valve { $valve } has a nominal flow of { DECIMAL($qn) } l/min. Choose a valve with a larger flow, or a lower speed.
    .title = Valve flow too low for the speed
    .hint = Compare the required flow with the nominal flow of the valve in the Actuator table. The actual speed is not calculated.

rule-ew-fl-021 = { $form ->
        [area] positions { $first }–{ $last } of { $terminal } extend beyond the drawing area of { $page }. Only { $fit } fit there.{ $after_kind ->
            [none] {""}
           *[some] {" "}{ $after }
        }
        [area_none] positions { $first }–{ $last } of { $terminal } extend beyond the drawing area of { $page }. None of them fit there.{ $after_kind ->
            [none] {""}
           *[some] {" "}{ $after }
        }
        [area_one] position { $first } of { $terminal } extends beyond the drawing area of { $page }{ $after_kind ->
            [none] {""}
           *[some] . { $after }
        }
        [page] { $terminal } has two parts on { $page }. Each part needs its own fluid page.{ $after_kind ->
            [none] {""}
           *[some] {" "}{ $after }
        }
        [first] { $terminal } is drawn in one part that begins at position { $first } ({ $page }). The first part of a valve terminal must begin at position 1.{ $after_kind ->
            [none] {""}
           *[some] {" "}{ $after }
        }
       *[order] { $terminal } is drawn in parts that are not in the order of their positions ({ $pages }){ $after_kind ->
            [none] {""}
           *[some] . { $after }
        }
    }
    .title = Valve terminal not completely drawn
    .hint = Draw each part of a valve terminal on its own fluid page. To set where a part begins, use Start a part here on a position in the view of the valve terminal.

rule-ew-fl-022 = tube number { $number } is on { $count } tubes: { $tubes }
    .title = Tube-number conflict
    .hint = Keep the number on one of the tubes. For the other tubes, enter a different Tube number in Properties, or clear it.

rule-ew-fl-023 = { $device } has no medium, so the pressure behind it is not known. Choose a Medium in Properties.
    .title = Air supply without a medium
    .hint = Select the supply and choose its Medium in Properties, or right-click it and use Medium. The forces, the air consumption and the pressure ratings of the tubes are based on it.

rule-ew-fl-024 = { $form ->
        [itself] { $sensor } is mounted on itself, so the mounting has no effect. Remove it
       *[round] { $sensor } is mounted on { $actuator }, which itself depends on { $sensor }, so the mounting has no effect. Remove it
    }.
    .title = Circular mounting
    .hint = Remove the mounting with the quick fix. To mount a sensor, use Add sensors… on the cylinder.

rule-ew-fl-025 = { $device } has no set pressure, so the inlet pressure of { DECIMAL($pressure) } bar is used behind it. Enter the Set pressure in Properties.
    .title = Regulator without a set pressure
    .hint = Select the regulator or the service unit and enter the Set pressure in Properties. For a regulator that passes the full pressure, enter that pressure.

rule-ew-fl-026 = { $form ->
        [medium] { $device } is set to { DECIMAL($set) } bar, but the pressure of medium { $medium } is used behind it. Change the pressure of that medium, or choose None as the Medium of the tube behind { $device }
       *[inlet] { $device } is set to { DECIMAL($set) } bar, but the inlet pressure is only { DECIMAL($pressure) } bar, so the pressure behind it is { DECIMAL($pressure) } bar. Enter a lower Set pressure, or increase the supply pressure
    }.
    .title = Set pressure without effect
    .hint = A regulator can only lower the pressure. Enter a Set pressure below the inlet pressure, or increase the supply pressure. If a medium is set behind the regulator, its pressure is used there. Change that pressure, or choose None as the Medium of the tube behind the regulator.

## EW-LAYOUT: panel layout (at the project scope until space and surface scope kinds exist)

rule-ew-fl-027 = { $form ->
        [one] { $device }: the plug in port { $ports } has no part and is not on a parts list. Use Propose fittings… to choose a part
       *[more] { $device }: the plugs in ports { $ports } have no part and are not on a parts list. Use Propose fittings… to choose their parts
    }.
    .title = Plug without part
    .hint = Use Propose fittings… on the Fluid tab to choose a plug that fits the thread or push-in size of each closed port. If no plug fits, create one in Parts first, or choose any plug with Choose plug… on the port's row in Properties.

rule-ew-fl-028 = { $sensor } is mounted on { $actuator }, which is drawn without a magnetic piston. A magnetic sensor does not switch there.
    .title = Cylinder drawn without a magnet
    .hint = Check the cylinder's data sheet. If the piston is magnetic, choose Magnetic double-acting cylinder for the part in Parts.

rule-ew-fl-029 = { $form ->
        [one] { $valve }: its own part has { $own } for port { $ports }, but the part of { $terminal } has { $base }. The lists use the data of the valve terminal
       *[more] { $valve }: its own part has { $own } for ports { $ports }, but the part of { $terminal } has { $base }. The lists use the data of the valve terminal
    }.
    .title = Port data of valve and valve terminal differ
    .hint = Check in the data sheets whether the port is on the valve or on the valve terminal under it. In Parts, clear the Connection and the size of that port for the part that does not have it.

rule-ew-fl-030 = { $form ->
        [one] { $device }: the tube at port { $ports } has no fitting for the thread, so the fitting is not on a parts list. Use Propose fittings… to choose one
        [no_data_one] { $device }: the part has no thread and no push-in size for port { $ports }, so the tube there gets no fitting and the fitting is not on a parts list. Enter one of the two for the port in Parts
        [no_data_more] { $device }: the part has no thread and no push-in size for ports { $ports }, so the tubes there get no fittings and the fittings are not on a parts list. Enter one of the two for each port in Parts
       *[more] { $device }: the tubes at ports { $ports } have no fittings for the threads, so the fittings are not on a parts list. Use Propose fittings… to choose them
    }.
    .title = Tube without a fitting at a port
    .hint = Use Propose fittings… on the Fluid tab to choose a fitting for the port's thread and the tube's size at each tube end. If no fitting fits, create one in Parts first, or choose any fitting on the tube's row in the Tube table. If the part has no thread and no push-in size for a port, enter one of the two in Parts first.
rule-ew-fl-031 = { $form ->
        [two] { $why }
        [fitting] Fitting { $part } does not go on port { $port } of { $device }: { $fitting ->
            [external] the fitting has an external thread
            [internal] the fitting has an internal thread
            [stem] the fitting has a stem for a push-in port
           *[push_in] the fitting is for tubes only
        } and { $end ->
            [external] the port has an external thread. Remove the fitting and use Propose fittings… to choose one with an internal thread.
            [internal] the port has an internal thread. Remove the fitting and use Propose fittings… to choose one with an external thread.
            [stem] the port is a stem. Remove the fitting. A stem goes into a push-in port or into a union.
            [push_in] the port is a push-in for the tube itself. Remove the fitting.
           *[barb] the port is a barb for the tube itself. Remove the fitting.
        }
        [round] { $end ->
            [stem] { $device } is pushed into port { $other_port } of { $other_device }, away from the cylinder. Use Turn it round to push it into port { $actuator_port } of { $actuator }.
           *[external] { $device } is screwed into port { $other_port } of { $other_device }, away from the cylinder. Use Turn it round to screw it into port { $actuator_port } of { $actuator }.
        }
        [back] { $end ->
            [stem] Port { $port } of { $device } must be pushed into a port, but is at port { $other_port } of { $other_device }, away from the cylinder. Use Turn it round to push it into port { $actuator_port } of { $actuator }.
           *[external] Port { $port } of { $device } must be screwed into a port, but is at port { $other_port } of { $other_device }, away from the cylinder. Use Turn it round to screw it into port { $actuator_port } of { $actuator }.
        }
        [kind] { $end ->
            [stem] { $other ->
                [barb] Port { $port } of { $device } is a stem for a push-in port, but port { $other_port } of { $other_device } is a barb for a tube. They do not fit together.
               *[internal] Port { $port } of { $device } is a stem for a push-in port, but port { $other_port } of { $other_device } has an internal thread. They do not fit together.
            }
           *[external] { $other ->
                [barb] Port { $port } of { $device } has an external thread, but port { $other_port } of { $other_device } is a barb for a tube. They do not fit together.
               *[push_in] Port { $port } of { $device } has an external thread, but port { $other_port } of { $other_device } is a push-in for a tube. They do not fit together.
            }
        }
        [size] { $end ->
            [stem] Port { $port } of { $device } ({ DECIMAL($size) } mm) does not fit port { $other_port } of { $other_device } ({ DECIMAL($other_size) } mm). The diameters are different.
           *[external] Port { $port } of { $device } ({ $size }) does not fit port { $other_port } of { $other_device } ({ $other_size }). The threads are different.
        }
        [tube] { $tube ->
            [none] Port { $port } of { $device } { $end ->
                [stem] is pushed into a port
               *[external] screws into a port
            }, but a tube is drawn at it. Use Screw it in, or choose a fitting for that end.
           *[other] Port { $port } of { $device } { $end ->
                [stem] is pushed into a port
               *[external] screws into a port
            }, but tube { $tube } is drawn at it. Use Screw it in, or choose a fitting for that end.
        }
       *[air] { $end ->
            [stem] Port { $port } of { $device } must be pushed into a port, but is not connected.
           *[external] Port { $port } of { $device } must be screwed into a port, but is not connected.
        }
    }
    .title = Connections do not fit together
    .hint = Check the column Connection under Ports of the part in Parts. An external thread or a stem goes into the port of another part. The other connections are for a tube or a fitting.

rule-ew-fl-032 = { $part } ({ $uses }) is counted as a part in the line, with a tube and a fitting at both ports. If it screws into the cylinder, choose External thread for that port in Parts. Otherwise, choose Internal thread.
    .title = Flow control in the line without a connection type
    .hint = Edit the part and choose a value under Connection for its Ports. The tube list, the parts list and the fittings are then counted correctly.

rule-ew-lay-001 = { $form ->
        [part] { $device } with part { $part } is not placed in the layout of { $location }. Place it in the cabinet layout
        [loose] { $device } is not placed in the layout of { $location }. Place it there. If it is outside the cabinet, assign the correct location to it, or give the cabinet its own location, preferably below { $location }
       *[device] { $device } is not placed in the layout of { $location }. Place it on a rail or on the mounting plate
    }.
    .title = Unplaced device
    .hint = Open the message to go to the device. On its layout page, drag it from Unplaced devices onto a rail or the mounting plate.

rule-ew-lay-003 = { $form ->
        [place] { $device } has a second placement without a part, but it is already placed. Remove one of the placements
       *[part] the placement of { $device } uses part { $part }, which the device no longer has or which is already placed. Place the device with one of its parts, or assign the part to it again
    }.
    .title = Part use not on the device
    .hint = Open the message to go to the placement. Delete it, and place the device again from Unplaced devices.

rule-ew-lay-004 = { $device } { $location ->
        [none] has no location
       *[other] is in { $location }
    } but is placed in the layout of { $space }. Move it to the layout of its location, or correct the location.
    .title = Location mismatch
    .hint = Open the message to go to the device, and check its Location in Properties.

rule-ew-lay-006 = { $form ->
        [placements] { $device } overlaps { $other }. Move one of them.
        [unknown_size] the size of { $device } is not known, and its placeholder overlaps { $other }. Enter a width and a height for the part.
        [same] two placements of { $device } overlap. Move one of them.
        [limit] more footprints overlap on the mounting plate of { $enclosure }. Only the first { $listed } overlaps are listed.
        [duct] { $device } overlaps the duct at { $duct }. Move the device or the duct.
        [door_reach] { $device } extends { DECIMAL($take) } mm from the plate, but the closed door is { DECIMAL($room) } mm away
        [door_meet] { $device } and { $other } in the door touch when the door is closed. They need { DECIMAL($a) } mm and { DECIMAL($b) } mm, but there is { DECIMAL($room) } mm between the plate and the door.
       *[rail] the rail at { $rail } overlaps the duct at { $duct }. Move the rail or the duct.
    }
    .title = Collision
    .hint = Open the message to go to the layout, then drag one of the objects to a free place.

rule-ew-lay-010 = { $form ->
        [on_duct] { $device } is placed on the duct at { $duct }, where no devices can be mounted. Place it on a rail.
        [off_rail] { $device } is placed at { DECIMAL($s) } mm on the rail at { $rail }, outside its range of { DECIMAL("0.0") } to { DECIMAL($length) } mm. Move it onto the rail.
        [rail_turn] { $device } is turned on the rail at { $rail } by an angle other than 0° or 180°. Turn it back.
        [off_axis] { $device } is placed beside the axis of the rail at { $rail }. Move it onto the rail.
        [profile] { $device } (part { $part }) does not fit the rail at { $rail } ({ $profile }). Place it on a rail it fits.
        [surface_turn] { $device } is turned on the mounting plate by an angle other than a multiple of 90°. Turn it back.
        [off_surface] { $device } is not placed in the plane of the mounting plate. Place it on the plate.
        [surface] { $device } (part { $part }) cannot be mounted directly on the plate. Place it on a rail.
        [cutout] { $device } (part { $part }) goes in a cut-out of a door or a wall. Place it on the door's page.
        [surface_face] { $device } (part { $part }) cannot be mounted directly on { $surface }. Place it on a rail.
        [overflow] { $device } occupies { DECIMAL($from) } to { DECIMAL($to) } mm on the rail at { $rail }, beyond its range of { DECIMAL("0.0") } to { DECIMAL($length) } mm. Shorten it or move it.
        [outside] { $device } is outside the usable area of the mounting plate. Move it inside.
        [outside_margin] { $device } is outside { $surface } or within its { DECIMAL($margin) } mm edge margin. Move it inside.
        [bracket_overlap] The end bracket { $side ->
            [before] before
           *[after] after
        } { $device } overlaps { $other_kind ->
            [bracket] the end bracket { $other_side ->
                [before] before
               *[after] after
            } { $other }
           *[placement] { $other }
        } on { $rail }. Move { $device } along { $rail } or to another rail, then use Route.
        [bracket_outside] The end bracket { $side ->
            [before] before
           *[after] after
        } { $device } extends past the { $edge ->
            [start] start
           *[end] end
        } of { $rail } by { DECIMAL($by) } mm. Move { $device } along { $rail } or to another rail, then use Route.
        [path] the path of the { $carrier ->
            [rail] rail at { $at } is not a single horizontal or vertical line
            [duct] duct at { $at } is not a line of horizontal and vertical segments
           *[other] carrier at { $at } is not a line of horizontal and vertical segments
        }. Edit the path.
        [carrier_outside] the { $carrier ->
            [rail] rail
            [duct] duct
           *[other] carrier
        } at { $at } is outside the usable area of the mounting plate. Move it inside.
        [spaces] { $location } has a second layout space, but a location can have only one. Remove it.
        [enclosures] the layout of { $location } has a second enclosure, { $enclosure }, but a layout space can have only one. Remove it.
       *[plates] the enclosure { $enclosure } has a second mounting plate, but an enclosure can have only one. Remove it.
    }
    .title = Carrier incompatible
    .hint = Place the device on a carrier it fits, within the carrier and the usable area of the plate.

rule-ew-lay-016 = { $form ->
        [order] the members of { $assembly } on the rail at { $rail } are out of order. { $early } belongs before { $late }. Place the parent first, then the members by position
       *[between] { $other } is placed between members of { $assembly } on the rail at { $rail }. Keep the members together
    }.
    .title = Assembly order
    .hint = Open the message to go to the rail, then drag the members into the order of their positions, after the parent.
rule-ew-lay-012 = { $form ->
        [close] { $hole } is { DECIMAL($gap) } mm from { $other } on { $surface }. Keep at least { DECIMAL($web) } mm between holes. This minimum is set in Project properties ▸ Workshop ▸ Web between holes
        [edge] { $hole } is { DECIMAL($distance) } mm from the edge of { $surface }, inside its { DECIMAL($margin) } mm margin and the { DECIMAL($web) } mm web. Move it inward
       *[off] { $hole } is outside { $surface }. Move it onto the sheet
    }.
    .title = Holes too close
    .hint = Move one of the holes, or keep the web between holes that the workshop needs.
rule-ew-lay-017 = { $form ->
        [part] Part { $part } of { $devices } goes in a cut-out or is screwed on, but has no holes. They are missing from the hole table and the drawings of { $surface }. Enter the holes of the part in Parts (In the cabinet)
        [lost] { $device }: { $n ->
            [one] a hole moved or left out is
           *[other] { $n } holes moved or left out are
        } no longer in part { $part }, so the choice has no effect. Discard it and choose again
       *[device] { $device } has no part, so its holes on { $surface } are not known. Choose a part
    }.
    .title = Holes not known
    .hint = Enter the holes of the part in Parts (In the cabinet), or choose a part for the device.
rule-ew-lay-018 = { $form ->
        [no_diameter] the gland of { $cable } is not known because the cable part has no outer diameter. Enter the diameter, or choose the gland in the cable's Properties.
        [none_seals] no gland in the workshop stock fits { $cable }, which has a diameter of { DECIMAL($od) } mm. Add one to the stock, or choose the gland in the cable's Properties.
        [misfit] gland { $gland } chosen for { $cable } clamps { DECIMAL($min) } to { DECIMAL($max) } mm, but the cable has a diameter of { DECIMAL($od) } mm. Choose another gland in the cable's Properties.
        [differs] the gland hole of { $cable } on { $surface } is { $hole }, but the gland is now { $gland }
        [no_cable] hole { $hole } on { $surface } was made for a cable that no longer exists. Remove the hole, or keep it as a plain hole.
        [inside] gland hole { $hole } of { $cable } on { $surface } is for a cable that no longer leaves the cabinet. Remove the hole, or keep it as a plain hole.
       *[unplaced] the cable gland of { $cable } in { $cabinet } is not placed. Place it on the bottom, the top or a side of that cabinet. If the cable does not enter the cabinet, give the cabinet its own location, preferably below { $cabinet }.
    }
    .title = Cable gland
    .hint = Place the gland of each cable where the cable enters the cabinet, and make the hole the size of the gland.

rule-ew-lay-007 = { $device } needs { DECIMAL($need) } mm free { $side ->
        [above] above it
        [below] below it
        [left] to its left
       *[right] to its right
    }, but { $other } is { DECIMAL($at) } mm from it, { DECIMAL($short) } mm too close
    .title = Clearance violated
    .hint = Move the device, or move the objects that are too close to it. The clearance is set in the part.

rule-ew-lay-008 = { $duct } ({ DECIMAL($size) }) is { $fill } full at its fullest point, above the limit of { $limit }. Use a wider duct or add another one.
    .title = Duct fill over limit
    .hint = Choose a wider duct, add a second one beside it, or raise the fill limit in Project properties ▸ Workshop.

rule-ew-lay-011 = { $form ->
        [moved] { $count ->
            [one] The route of 1 wire at { $at } is out of date because the device was moved. Use Route to route it again.
           *[other] The routes of { $count } wires at { $at } are out of date because the device was moved. Use Route to route them again.
        }
        [unplaced] { $count ->
            [one] The route of 1 wire at { $at } is out of date because the device is no longer placed. Use Route to route it again.
           *[other] The routes of { $count } wires at { $at } are out of date because the device is no longer placed. Use Route to route them again.
        }
        [duct] { $count ->
            [one] The route of 1 wire through { $at } is out of date because the duct was changed. Use Route to route it again.
           *[other] The routes of { $count } wires through { $at } are out of date because the duct was changed. Use Route to route them again.
        }
        [gone] { $count ->
            [one] The route of 1 wire is out of date because a duct was removed. Use Route to route it again.
           *[other] The routes of { $count } wires are out of date because a duct was removed. Use Route to route them again.
        }
        [pin] { $count ->
            [one] The route of 1 wire at { $at } is out of date because the part or its drawing was changed and the pin has moved. Use Route to route it again.
           *[other] The routes of { $count } wires at { $at } are out of date because the part or its drawing was changed and the pin has moved. Use Route to route them again.
        }
        [front] { $count ->
            [one] The route of 1 wire runs over the front of { $at }, but another route through the ducts is available. Use Route to route it again.
           *[other] The routes of { $count } wires run over the front of { $at }, but other routes through the ducts are available. Use Route to route them again.
        }
        [door] { $count ->
            [one] The route of 1 wire through { $at } into { $door } is out of date because the duct or the door was changed. Use Route to route it again.
           *[other] The routes of { $count } wires through { $at } into { $door } are out of date because the duct or the door was changed. Use Route to route them again.
        }
        [end_to] The route of { $at } is out of date because its end was moved to { $to }. Use Route to route it again.
        [end_from] The route of { $at } is out of date because its end was moved from { $from }. Use Route to route it again.
        [end_changed] The route of { $at } is out of date because its end was changed. Use Route to route it again.
       *[end] The route of { $at } is out of date because its end was moved from { $from } to { $to }. Use Route to route it again.
    }
    .title = Outdated wire route
    .hint = Use Route on the cabinet's panel page. The wires are routed again and their lengths are updated.

## EW-NUM: numbering

rule-ew-num-001 = { $frozen } is a frozen tag and is not renumbered. The numbering scheme would give { $derived }.
    .title = Tag deviates from the scheme
    .hint = No action is needed if the tag is intended. Unfreeze the tag to use the one from the scheme.

## EW-PLC: PLC addresses and bindings

rule-ew-plc-001 = { $form ->
        [alignment] { $channel }: the address { $address } does not start at a multiple of { $align } bytes, which is the word alignment of the profile
       *[overlap] addresses overlap in configuration project { $cfg }: { $channels }{ $more ->
            [none] {""}
           *[other] , and { $more } more channels
        }. Change the addresses so that they do not overlap.
    }
    .title = Address overlap
    .hint = Change the addresses of the channels so that they do not overlap, or use automatic addresses.

rule-ew-plc-002 = { $channel }: the address { $address } is outside the I/O range of { $module } ({ $range ->
        [none] no byte of area { $area }
       *[bytes] bytes { $first } to { $last } of area { $area }
    })
    .title = Address outside the module
    .hint = Enter an address within the range of the module, or correct the start address of the module.

rule-ew-plc-003 = { $subject }: { $what ->
        [input] the input start
        [output] the output start
       *[address] the manual address
    } uses bit { $bit }, but a unit has only { $width } bits
    .title = Bit index out of range
    .hint = Choose a bit inside the width of a unit.

rule-ew-plc-007 = the symbol { $symbol } is used by { $count } channels of configuration project { $cfg }: { $channels }. Give each channel its own symbol.
    .title = Duplicate symbol
    .hint = Open the message to go to the channels. Change the symbol of all but one of them.

rule-ew-plc-008 = { $channel } is used but has no address: { $reason ->
        [station] its module does not belong to a PLC station. Place a CPU first or attach the module to a station
        [excluded] it is excluded from addressing. Enter an address
       *[other] no address can be calculated for it. Check the start address of the module and the PLC section of the part
    }.
    .title = Used channel without address
    .hint = Give the channel an address, or mark it unused.

rule-ew-plc-012 = { $form ->
        [manual] { $channel }: the manual address { $address } differs from the calculated address { $derived }. Set the address to auto, or keep the manual address
       *[binding] { $channel } ({ $address }) drives solenoid { $solenoid } of { $valve }, but the position map of part { $part } assigns it to { $expected } ({ $expected_address }). Bind the solenoid to that channel, or correct the PLC section of the part
    }.
    .title = Binding differs from the part map
    .hint = Open the message to go to the channel. The position map is in the PLC section of the part.

rule-ew-plc-015 = { $subject }: the { $what ->
        [input] input start address
        [output] output start address
       *[address] channel address
    } is TBD. Enter it before release.
    .title = Tbd address
    .hint = Open the message to go to the place where the address is entered.

rule-ew-plc-004 = { $form ->
        [input] { $channel }: the { $kind } channel reads the coil of { $target }, but an input should read a sensor. Check the wiring or the channel kind
       *[output] { $channel }: the { $kind } channel drives the contact of { $target }, but an output should drive an actuator. Check the wiring or the channel kind
    }.
    .title = Channel kind mismatch
    .hint = Wire the channel to a function of the same kind, or change the channel kind.

rule-ew-plc-005 = { $channel }: the symbol { $symbol } is not an IEC 61131-3 identifier, which configuration project { $cfg } requires. Use letters, digits and single underscores.
    .title = Invalid symbol
    .hint = Open the message to go to the channel. A symbol does not start with a digit.

rule-ew-plc-009 = { $channel } has { $what ->
        [both] a manual address and a symbol
        [address] a manual address
       *[symbol] a symbol
    } but no connection. Connect it, or mark it spare or reserved.
    .title = Channel without connection
    .hint = Open the message to go to the channel. Draw a wire to it, or change its state in Properties to spare or reserved.

rule-ew-plc-010 = { $channel }: the data type { $data_type } ({ $bits } bit(s)) does not fit the { $width }-bit { $kind } channel. Choose a data type with the same width as the channel.
    .title = Data-type width mismatch
    .hint = Open the message to go to the channel, and change the data type in Properties.

rule-ew-plc-011 = { $form ->
        [occupied] { $module } and { $other } are in the same slot { $slot } of { $station }. Move one of them to a free slot
        [slot] { $module } is in slot { $slot } of { $station }, but part { $part } allows slots { $allowed }. Move it to an allowed slot
        [max_modules] { $station } has { $have } modules, but its part allows no more than { $limit }. Remove modules
        [input] { $station } has { $have } input bytes, but its part allows no more than { $limit }. Remove modules
       *[output] { $station } has { $have } output bytes, but its part allows no more than { $limit }. Remove modules
    }.
    .title = Slot rules
    .hint = Open the message to go to the station. Its rack shows every slot, so you can move or remove modules there.

rule-ew-plc-013 = { $form ->
        [fe] { $cp_shared ->
            [yes] { $cp_tag } pin { $cp_pin } ({ NUMBER($cp_nth, type: "ordinal") ->
                [one] { $cp_nth }st
                [two] { $cp_nth }nd
                [few] { $cp_nth }rd
               *[other] { $cp_nth }th
            })
           *[no] { $cp }
        } is the FE pin of a PLC card and is fed from the PE potential { $potential }. Connect it to functional earth, or declare an FE–PE bond
        [unconnected] { $cp }, the { $role } pin of the { $group } supply group, is not connected. Connect the card's supply
       *[wrong] { $cp }, the { $role } pin of the { $group } supply group, is fed from a potential of type { $type }. Feed it from { $role }
    }.
    .title = Card supply wrong
    .hint = Connect every supply pin of the card to a potential of the matching type, and the FE pin to functional earth.

rule-ew-plc-014 = { $subject }: { $form ->
        [channel] the output
        [group] the load supply group
       *[module] the module
    } carries { $load } mA, more than its rating of { $limit } mA. Spread the loads or use a stronger output.
    .title = Output load exceeds rating
    .hint = Spread the loads over more outputs, or use a stronger output or module.

rule-ew-plc-017 = { $device } is in the PLC as a module, but part { $part } is not a PLC module. Remove it from the rack.
    .title = Not a PLC module
    .hint = To keep a bus device in the PLC, add it as a separate station from the menu of the device.

rule-ew-plc-018 = { $device } is drawn, but its channels are not bound to its pins. The addresses are not shown at the pins, and wired devices are not linked to a channel. Bind the channels.
    .title = Module drawn with its channels unbound
    .hint = Bind the channels to their pins with the quick fix.

rule-ew-saf-001 = { $form ->
        [missing] { $module } is an F-module without an F-destination address. Enter the address
        [range] { $module }: the F-destination address { $address } is outside the range { $min }..{ $max } of the device description. Enter an address within this range
       *[duplicate] the F-destination address { $address } is used by { $modules }. Give each F-module its own address
    }.
    .title = F-address
    .hint = Open the message to go to the module, and enter its F-destination address in Properties.

rule-ew-saf-002 = { $form ->
        [incomplete] { $channel } is a 1oo2 channel that is not paired in both directions. Pair it with the other channel of the sensor
       *[devices] the 1oo2 pair { $channel } and { $other } reads two devices, { $first } and { $second }. Wire both channels to the same two-channel sensor
    }.
    .title = 1oo2 pair
    .hint = Open the message to go to the channels of the pair.

rule-ew-saf-003 = { $channel }: the sensor { $sensor } is not supplied from the module's test-pulse pin. Wire the supply of the sensor to that pin.
    .title = Test pulse
    .hint = Open the message to go to the channel, and draw the sensor supply from the test-pulse pin of the module.

rule-ew-prc-001 = { $form ->
        [scheme] { $device }: the process tag { $tag } does not match the project's scheme { $scheme }. Correct the tag
       *[duplicate] the process tag { $tag } is used by { $devices }. Keep it on one field device and track it from the others
    }.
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
        }: station address { $address } is used more than once in logical net { $net }. Give each port its own address
       *[tbd] { $end ->
            [connector] a connector
            [device] a device:{ $port }
           *[named] { $port }
        }: the station address is TBD. Enter it before release
    }.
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
        [external] the termination at the external end is unknown. Check that the partner terminates the segment
        [missing] there is no terminating element at this end of the segment. Terminate the segment here
        [end] the termination is off at the end of the segment. Switch it on
        [middle] the termination is on inside the segment. Switch it off
       *[unknown] the termination state is from a newer format. Check it
    }.
    .title = Termination
    .hint = Switch the termination on at both ends of the segment and off everywhere between them.

rule-ew-bus-002 = { $port }: the station address { $address } is outside { $min }..{ $max }. Enter an address within the range.
    .title = Address outside the range
    .hint = Open the message to go to the port. The bus and the part of the port set the range.

rule-ew-bus-003 = { $form ->
        [name] { $port }: the device name { $name } is not DNS-compatible. Use lower-case letters, digits, hyphens and dots
        [subnet] { $port }: the IP address { $ip } is outside the subnet of the master, { $master_ip } with mask { $mask }. Enter an address in that subnet
        [duplicate_name] the device name “{ $value }” is used by { $ports } in logical net { $net }. Give each port its own name
       *[duplicate_ip] the IP address “{ $value }” is used by { $ports } in logical net { $net }. Give each port its own address
    }.
    .title = PROFINET name or IP
    .hint = Open the message to go to the port, and change its device name or IP address in Properties.

rule-ew-bus-005 = { $port } does not support { $rate } bit/s, the rate of logical net { $net }. Choose a rate that every station supports.
    .title = Rate not supported
    .hint = Open the message to go to the port. Change the Rate of its logical net, or use a part that supports the rate.

rule-ew-bus-006 = the segment from { $segment } { $form ->
        [stations] has { $count } stations, more than the { $limit } allowed in a PROFIBUS segment. Split it with a repeater
        [length] is { $metres } m long, more than the { $limit } m PROFIBUS allows at { $rate } bit/s. Shorten it or lower the rate
       *[stub] has a branch, but PROFIBUS does not allow stubs above 1.5 Mbit/s. Run the line through every station
    }.
    .title = Segment limits
    .hint = Keep each segment within the station count, length and topology its rate allows.

rule-ew-bus-007 = logical net { $net } has no master. Choose a port as the master, or the external partner that is the master.
    .title = No master
    .hint = Choose the master of the logical net. This is a port in the project or the external partner.

rule-ew-bus-009 = { $form ->
        [cable] { $port } is connected by { $cable }, which is not a cable for its bus. Use a bus cable.
       *[connector] { $port } ({ $connector }) is mated with { $other } ({ $other_connector }), but the connector types are different
    }
    .title = Wrong bus cable
    .hint = Connect bus ports with a cable for their bus, and mate connectors of the same type.

rule-ew-bus-010 = the ports connected to { $port } belong to different logical nets: { $nets }. Put every port of the segment in one logical net.
    .title = Net mismatch
    .hint = Open the message to go to the port, and choose its logical net in Properties.

rule-ew-bus-011 = { $form ->
        [lacks] the custom bus symbol of { $part } does not show { $missing } of its network ports. Add what is missing, or use the default symbol again
        [extra] the custom bus symbol of { $part } shows { $extra }, which its network ports no longer have. Remove it, or use the default symbol again
       *[both] the custom bus symbol of { $part } does not show { $missing } and shows { $extra }, which its network ports no longer have. Correct the symbol, or use the default symbol again
    }.
    .title = Custom bus symbol does not match the ports
    .hint = Open the message to go to the part, or use the quick fix Open the bus symbol.

rule-ew-iol-001 = { $form ->
        [mode] { $channel } is in mode { $mode }, but the IO-Link device { $device } is connected. Set the port to IO-Link
       *[class] { $channel } is a class-{ $port_class } port, but { $device } needs class { $device_class }. Connect it to a class-B port
    }.
    .title = IO-Link port class
    .hint = Connect each IO-Link device to a port of its class, in IO-Link mode.

rule-ew-iol-002 = { $channel }: { $form ->
        [window] the device's { $have } { $dir } bits exceed the port window of { $room } bits. Use a master with a larger window
       *[cable] the cable { $cable } is { $metres } m long, more than the { $max } m an IO-Link port allows. Shorten the cable
    }.
    .title = IO-Link limits
    .hint = Keep each IO-Link device within its port's window and cable length.

## EW-POT: potentials

rule-ew-pot-001 = { $form ->
        [flow] { $device } connects { DECIMAL($from) } to { DECIMAL($to) }, but a contact or a fuse cannot change the potential. Correct the side that is wrong, or put a power supply or a transformer between them.
       *[attrs] { $conflicts }{ $more ->
            [none] {""}
           *[other] {" "}{ $more } more connection points are wired the same way.
        }
    }
    .title = Type or voltage conflict
    .hint = Remove the wire that connects two different potentials, or correct the definition of one of them. If a 0 V is connected to earth, but not by a wire drawn directly to an earth point, declare the bond with Draw ▸ Connect ▸ Bond.

pot-conflict-type = { $p0 } ({ $p1 }) is wired to { $p2 } ({ $p3 }){ $p4 }, but these are different potentials. If one of them has the wrong type, correct the type. Otherwise, move or remove the wire.
pot-conflict-voltage = { $p0 } ({ DECIMAL($p1) }) is wired to { $p2 } ({ DECIMAL($p3) }){ $p4 }, but one conductor cannot carry two voltages. If one of the voltages is wrong, correct it. Otherwise, move or remove the wire.
pot-conflict-voltage-more = { $p0 } ({ DECIMAL($p1) }) is wired to { $p2 } ({ DECIMAL($p3) }) as well.
pot-conflict-environment = { $p0 } ({ $p1 }) is wired to { $p2 } ({ $p3 }){ $p4 }, but one conductor cannot be both. If one of the settings is wrong, correct it. Otherwise, move or remove the wire.
pot-conflict-class = { $p0 } ({ $p1 }) is wired to { $p2 } ({ $p3 }){ $p4 }, but one conductor cannot be in two circuit classes. If one of the classes is wrong, correct it. Otherwise, move or remove the wire.
pot-conflict-role = { $p0 } ({ $p1 }) is wired to { $p2 } ({ $p3 }){ $p4 }, but these are different potentials. If the pin is wired to the wrong conductor, move the wire. If { $p2 } has the wrong type, correct the type.
pot-conflict-roles = { $p0 } ({ $p1 }) is wired to { $p2 } ({ $p3 }){ $p4 }, but these are different potentials. One of the two pins is wired to the wrong conductor. Move that wire to the right conductor, or remove it.
pot-conflict-earth = { $p0 } (0 V) is connected to the protective earth { $p2 }{ $p4 }, but not by a wire drawn directly from the 0 V to an earth point. Select the wire that connects them and choose Draw ▸ Connect ▸ Bond, or remove that wire.
pot-conflict-on-page = {" "}on page { $p0 }

rule-ew-pot-002 = { $form ->
        [selv] { $potential } is a SELV circuit, but its 0 V is bonded to protective earth{ $bonds ->
            [one] {""}
           *[some] {" "}in { $count } places
        }. A SELV circuit must not be earthed. Remove the bond, or change the circuit to PELV.
       *[pelv] { $potential } is a PELV circuit{ $bonds ->
            [none] , but its 0 V is not bonded to protective earth. Draw one wire from the 0 V to a protective earth symbol (PE) or to the PE rail. If the circuit should not be earthed, change it to SELV.
            [functional] , but its 0 V is only connected to functional earth (FE), which is not a protective bond. Draw the wire from the 0 V to a protective earth symbol (PE) or to the PE rail instead.
            [joined] , but its 0 V is connected to protective earth without a declared bond. Select the wire to earth and choose Draw ▸ Connect ▸ Bond.
           *[some] {" "}whose 0 V is bonded to protective earth in { $count } places. A PELV circuit may be earthed at one point only. Keep one bond to earth and remove the others.
        }
    }
    .title = PELV or SELV bonding
    .hint = Bond the 0 V of a PELV circuit to protective earth at exactly one point, with a wire from the 0 V to an earth point. Do not bond the 0 V of a SELV circuit.

rule-ew-pot-003 = { $cp_shared ->
        [yes] { $cp_tag } pin { $cp_pin } ({ NUMBER($cp_nth, type: "ordinal") ->
            [one] { $cp_nth }st
            [two] { $cp_nth }nd
            [few] { $cp_nth }rd
           *[other] { $cp_nth }th
        })
       *[no] { $cp }
    } is a functional earth (FE) pin and is wired to the protective earth { $potential }. Wire it to functional earth. If it should be connected to protective earth, select its wire and choose Draw ▸ Connect ▸ Bond (FE–PE).
    .title = FE pin on PE
    .hint = Open the message to go to the page with the pin selected.

rule-ew-mfg-004 = The marker of { $wire } at { $at } does not fit its marker part. { $text } needs { $form ->
        [chars] { $needs } characters, but a line has { $limit }
       *[lines] { $needs } lines, but the part has { $limit }
    }.
    .title = Marker text does not fit
    .hint = Choose a marker part from the stock with longer or more lines, set the marker of the end manually, or mark the wire with its number.

rule-ew-mfg-024 = { $labels }{ $more ->
        [0] {""}
       *[other] {" "}and { $more } more
    } { $count ->
        [one] does
       *[other] do
    } not fit { $part }, which has { $form ->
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
        [strips] . The stock has no marker for strips, so the terminal marker is used.
        [plates] . The stock has no marker for door plates, so the device marker is used.
       *[yes] {""}
    }
    .title = Labels do not fit
    .hint = Put a marker that fits these texts first in the workshop stock. Create it in Parts as a part of kind Marker, with what it marks, the number of lines and the characters per line. Strips and door plates can have their own marker.

rule-ew-mfg-001 = { $count ->
        [one] 1 wire of { $cabinet } has no length. Use Route, or enter the length
       *[other] { $count } wires of { $cabinet } have no length. Use Route, or enter the lengths
    }.
    .title = Wires without a length
    .hint = Use Route on the cabinet's panel page, or enter the length of the wire in the Connections table.

rule-ew-mfg-008 = The end of { $wire } at { $at } cannot be made: { $reason ->
       *[fine_into_idc] a fine-stranded wire cannot be used in an insulation-displacement clamp
    }
    .title = End cannot be made
    .hint = Choose a solid or stranded wire part for the wire, or connect the wire to a clamp that is suitable for fine-stranded wire.

rule-ew-mfg-009 = The manually set end of { $wire } at { $at } does not fit: { $form ->
        [size] a ferrule for { $range } mm² on a { $csa } wire
        [twin] a twin ferrule without a second wire
       *[colour] a ferrule of colour { $colour }, but the one in the stock is { $stock }
    }
    .title = Manually set end does not fit
    .hint = Use Reset to default, choose a part for the size of the wire, or use a twin ferrule for the other wire on the clamp as well.

rule-ew-mfg-020 = { $strip } has no end plate after its last terminal { $terminal }
    .title = Strip without an end plate
    .hint = Add an end plate after the last terminal in the strip editor, with Add accessory and the kind End plate. To add one to every strip, enter the end plate under Accessories in the part of the terminal.

rule-ew-mfg-021 = The bridge { $bridge } of { $strip } (terminals { $over ->
        [yes] { $head } and { $last }, over { $passed }
       *[no] { $first } to { $last }
    }) has no part
    .title = Bridge without a part
    .hint = Choose a part in the Bridge part cell of the strip editor. It is then shown in the parts list and the assembly list.

rule-ew-mfg-022 = Wire { $wire } is cut from { $part }, whose { $form ->
        [size] size does not match the { DECIMAL($csa) } of the wire
        [colour] colour does not match the { $colour } of the wire
       *[both] size and colour do not match the { DECIMAL($csa) } { $colour } of the wire
    }
    .title = Wire part does not match the wire
    .hint = Choose a part with the size and colour of the wire, or leave the part empty to use the first one in the workshop stock.

rule-ew-mfg-023 = The workshop stock has no wire of { DECIMAL($kinds) }{ $more ->
        [none] {""}
       *[other] {" "}and { $more } more
    }, so the wire, cut and order lists show no part for { $count ->
        [one] 1 wire
       *[many] { $n } wires
    }.
    .title = No wire part for a wire
    .hint = If Add the generic stock is offered here, it contains a wire for one of these sizes and colours. For the others, add a wire part to the stock under Edit stock…, or choose a part in the wire's Properties.

rule-ew-pot-004 = Wire { $wire } is green-yellow but carries { $potential }{ $typed ->
        [yes] {" "}({ $type })
       *[no] {""}
    }. Green-yellow is for PE and PEN only. If the colour was set manually on the wire, clear it there. Otherwise, choose another colour in the wire's Properties.
    .title = GNYE on a non-PE potential
    .hint = Open the message to go to the wire. Its Colour is in Properties.

rule-ew-pot-005 = Wire { $wire } is blue but carries { $potential }{ $type ->
        [none] {""}
       *[other] {" "}({ $type })
    }. In a project with a neutral, blue is for the neutral. If the colour was set manually on the wire, clear it there. Otherwise, choose another colour, or use a cable whose blue core carries the neutral.
    .title = BU on a non-N conductor
    .hint = Open the message to go to the wire. Its Colour is in Properties.

rule-ew-pot-006 = PE wire { $wire } has { DECIMAL($pe) }, below the { DECIMAL($required) } mm² required for the { DECIMAL($line) } mm² line conductors at { $at }{ $verified ->
        [yes] {""}
       *[no] {" "}(the sizing table is not verified against the standard)
    }. Make it at least { DECIMAL($required) } mm² in its Properties.
    .title = PE undersized
    .hint = Open the message to go to the wire. Its cross-section is in Properties.

rule-ew-pot-008 = { $form ->
        [terminal] { $terminal } is bonded to the rail but has no location, while the project has { $locations } locations. The terminal is not connected to the PE of any location.
       *[island] The protective earth at { $at } on page { $page } is not connected to the incoming PE or to an earth symbol{ $location ->
            [main] {""}
           *[node] {" "}of { $node }
        }. Connect it to the PE rail or to an earth symbol, or put its PE terminal on a bonded rail.
    }
    .title = PE island
    .hint = Every protective earth must be connected to the incoming PE. Connect each PE conductor to the PE rail or to an earth symbol, or put its PE terminals on a bonded rail.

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
            [yes] , and the mark { $mark } is right next to it but is not connected. Connect the two with the quick fix, or draw a wire to it.
           *[no] . Draw one to it, or right-click it and choose Mark not used.
        }
    }
    .title = Connection point without a wire
    .hint = Open the message to go to the page with the device selected. Draw a wire to the connection point. If it is not used, right-click it and choose Mark not used.

rule-ew-pot-010 = { $form ->
        [size] { $cp }{ $has_part ->
            [yes] { " (" }{ $part_number }{ ")" }
           *[no] { "" }
        } accepts { $range } mm², but { $wire } of { DECIMAL($csa) } is connected to it. Connect the wire to a clamp for its size.
       *[count] { $cp }{ $has_part ->
            [yes] { " (" }{ $part_number }{ ")" }
           *[no] { "" }
        } accepts { $max ->
            [one] 1 conductor
           *[other] { $max } conductors
        }, but { $count } are connected to it. Move one to another clamp, or use a twin ferrule for two of the same size.
    }
    .title = Clamp capacity exceeded
    .hint = Connect one wire to another clamp, or use a twin ferrule for two wires of the same size if the clamp accepts one. Connect a wire of another size to a clamp for that size. Where the two wires meet at a junction, right-click it and give another clamp the two in Junction sequence….

rule-ew-pot-011 = { $potential }: it is unclear which wire feeds { $place ->
        [junction] the junction { $at ->
            [cell] at { $cell } on folio { $page }
           *[folio] on folio { $page }
        } (wires { $wires })
        [ip] the interruption points { $group } (wires { $wires })
       *[other] a junction or a group of interruption points
    }. Draw one wire to it from the supply side.
    .title = Junction feed ambiguous
    .hint = Draw the junction so that one end feeds it, or right-click it and set its wiring order in Junction sequence….

rule-ew-pot-012 = { $form ->
        [ring] Wire { $wire } closes a ring and is left out of the wire list. Remove one wire of the ring, or confirm that the ring is intended.
       *[other] A wire closes a ring in the drawing and is left out of the wire list. Remove one wire of the ring, or confirm that the ring is intended.
    }
    .title = Wires in a ring
    .hint = Open the message to go to the wire. If the ring is intended, use Waive finding….

rule-ew-pot-013 = { $device } { $form ->
        [isolating] is an N-isolating terminal on { $from } → { $to }. This is correct, because the neutral is opened only for testing.
       *[switching] opens the neutral { $from } → { $to } without the phase{ $loads ->
            [one] {" "}(load { $load } stays connected to { $line })
            [many] {" "}({ $stranded })
           *[none] {""}
        }. The circuit behind it stays live although it looks switched off. Put the contact in the phase, or use a device that opens phase and neutral together, such as a two-pole breaker.
    }
    .title = N switching
    .hint = Move the contact into the line conductor, or use a device that opens L and N together.

rule-ew-pot-014 = { $form ->
        [conductor] A section of wire { $wire } is drawn on another cable core. The wire keeps the core it starts on. Draw the whole wire on one core.
        [override] A section of wire { $wire } has a value that is already set in another section. The first value is used. Set the value in one place.
       *[other] A section of a physical wire conflicts with another section of it. Give the wire one set of properties.
    }
    .title = Physical-wire conflict
    .hint = Open the message to go to the sections of the wire, and set their values in Properties.

rule-ew-pot-015 = Wire number { $number } is printed on { $count } wires that are not the same conductor
    .title = Wire-number conflict
    .hint = Give each wire its own number, or connect the wires if they are one conductor. To use one number for all wires of a potential, choose Number wires by potential in Draw ▸ Connect ▸ Wire numbers.

rule-ew-pot-016 = Wire { $wire } has { $member ->
        [csa] its cross-section { DECIMAL($value) }
        [colour] its colour “{ $value }”
        [wire_part] its wire part
        [insulation] its insulation
        [function] its wire function
        [shielded] shielded
       *[twisted] twisted
    } set manually, but this is already the default value. Remove the manual setting.
    .title = Redundant override
    .hint = Remove the override. The wire already has this value by default.

rule-ew-pot-017 = { $first } has more than one name because { $names } are wired together. Give them one name, or remove the wire that connects them.
    .title = Two potential names
    .hint = Open the message to go to the page, then change the potential definitions or the names of the interruption points.

rule-ew-pot-021 = { $cp_shared ->
        [yes] { $cp_tag } pin { $cp_pin } ({ NUMBER($cp_nth, type: "ordinal") ->
            [one] { $cp_nth }st
            [two] { $cp_nth }nd
            [few] { $cp_nth }rd
           *[other] { $cp_nth }th
        })
       *[no] { $cp }
    } is on { $potential }, which is not connected to a supply, so the load has no return. Connect the pin to the return conductor (0 V, N).
    .title = Load without return
    .hint = Wire the return side of the load to the return conductor of the supply (0 V, N), or link it to the return pin of the module.

rule-ew-pot-022 = The cross-section of wire { $wire } is manually set to { DECIMAL($size) }, below the { DECIMAL($needed) } required for the { DECIMAL($current) } A rating of { $device } (IEC 60204-1 Table 6, method B2). Use the proposed size.
    .title = Cross-section too small for the protection
    .hint = Use the proposed size or a larger one, or protect the wire with a device with a lower rating.

rule-ew-pot-023 = No supply is connected to { $devices }{ $more ->
        [none] {""}
       *[other] {" "}and { $more } more
    }. { $count ->
        [one] Its rating is not
       *[many] Their ratings are not
    } used to size the wires, and the voltage there is not checked. Define the supply with Mark incoming supply… at the terminals that feed { $count ->
        [one] it
       *[many] them
    }.
    .title = No supply
    .hint = Right-click the terminals that feed the device and choose Mark incoming supply…, or place the supply with Draw ▸ Supply….

rule-ew-pot-024 = { $form ->
        [unknown] Cable { $cable } has no cross-section for { $count ->
            [one] core { $cores }
           *[many] cores { $cores }
        }, so it is not checked against the { DECIMAL($current) } A rating of { $device }. That rating needs { DECIMAL($needed) } (IEC 60204-1 Table 6, method B2). Enter the cross-section of the cores in Parts, or choose another cable.
       *[small] Cable { $cable } has { $count ->
            [one] core { $cores }
           *[many] cores { $cores }
        } of { DECIMAL($size) }, below the { DECIMAL($needed) } required for the { DECIMAL($current) } A rating of { $device } (IEC 60204-1 Table 6, method B2). Choose a cable with larger cores, or protect it with a device with a lower rating.
    }
    .title = Cable cores too small or without a cross-section
    .hint = Choose another part for the cable, or protect it with a device with a lower rating. If the cable has no part, use Cable… to enter the size it needs. If the cores have no cross-section, enter it in Parts.

rule-ew-pot-025 = { $protection ->
        [unrated] { $origin } has no rated current, so the size of { $count ->
            [one] wire { $wires }
           *[many] wires { $wires }{ $more ->
                [none] {""}
               *[other] {" "}and { $more } more
            }
        } behind it cannot be checked. { $form ->
            [bare] Choose a part for { $origin } that has a Rated current.
           *[device] Enter the Rated current of { $origin } in its Properties or in Parts.
        }
       *[supply] { $count ->
            [one] Wire { $wires } gets its
           *[many] Wires { $wires }{ $more ->
                [none] {""}
               *[other] {" "}and { $more } more
            } get their
        } current from the supply{ $supply ->
            [none] {""}
           *[named] {" "}{ $origin }
        } before any protective device. The protection of that supply is not known, so { $count ->
            [one] its
           *[many] their
        } size cannot be checked. { $form ->
            [project] Enter the rated current of the protection before the supply point under Upstream rating in Project properties, or draw a protective device before { $count ->
                [one] it
               *[many] them
            }.
            [device] Enter the Output current of { $origin } in its Properties or in Parts, or draw a protective device before { $count ->
                [one] it
               *[many] them
            }.
            [bare] Choose a part for { $origin } that has an Output current, or draw a protective device before { $count ->
                [one] it
               *[many] them
            }.
           *[other] Draw the protective device before { $count ->
                [one] it
               *[many] them
            }.
        }
    }
    .title = Wires whose protection is not known
    .hint = For the project's supply, enter the Upstream rating in Project properties. For a power supply, a battery or a transformer, enter its Output current. You can also draw the protective device before these wires. For a protective device, enter the Rated current of its part in Parts.

rule-ew-pot-026 = Clamp { $clamp } carries the protective earth on to { $lost }{ $more ->
        [none] {""}
       *[other] {" "}and { $more } more
    }, which { $count ->
        [one] loses
       *[many] lose
    } it when { $device } is removed. Connect the wires at { $form ->
        [named] { $join }
       *[none] a PE terminal or a PE bar
    } instead, and run one wire from there to { $device }.
    .title = Protective earth looped through a device
    .hint = Connect the protective conductors at a PE terminal, a PE bar or an earth symbol, and run one wire from there to each device. If the wires meet at a junction, open Junction sequence… and put the device last, or switch it to a star.

rule-ew-pot-027 = { $device } is not fitted, so the wires at { $pin } are not laid and { $first } is no longer connected to { $others }{ $more ->
        [none] {""}
       *[other] {" "}and { $more } more
    }. Move one wire's end from { $device } to the fitted point before it{ $form ->
        [junction] , or in Junction sequence… put { $device } last or switch to a star.
       *[wires] {"."}
    }
    .title = Line cut by a device that is not fitted
    .hint = The wires at a device that is not fitted are not laid, so a line that runs through it is broken there. Move the end of one of the wires from the device that is not fitted to the fitted one before it, so that the device not fitted is last on the line. Where the wires meet at a junction, open Junction sequence… and put the device last, or switch it to a star.

## EW-RDS (EW-IEC81346): reference designations

rule-ew-rds-001 = { $device } is not a valid IEC 81346 designation: { $reason ->
        [empty] empty reference designation
        [prefix] missing prefix sign (such as '-' or '+')
        [unexpected] unexpected character { $char } (U+{ $code })
        [empty-level] prefix sign or separator without a level
        [invalid] character { $char } (U+{ $code }) not allowed here
        [whitespace] white space inside the designation
        [order] aspects not in the standard order
        [repeated] aspect appears more than once
        [empty-cp] empty connection point after ':'
        [cp-without-product] connection point without a product designation
        [empty-signal] empty signal designation after ';'
       *[other] { $detail }
    }
    .title = Invalid designation
    .hint = Correct the designation to match the reference designation syntax of IEC 81346.

rule-ew-rds-002 = the structure code { $code } contains separator characters. Programs that read exported designations may split it into several levels.
    .title = Separator in a structure code
    .hint = Remove the separator from the code, or use a structure level instead.

rule-ew-rds-003 = { $device }: the letter { $letter } does not match the kind of device. The identifier set { $set } suggests { $suggested }{ $verified ->
        [yes] {""}
       *[no] {" "}(the set is not verified against the standard)
    }.
    .title = Letter code does not match the function
    .hint = Enter the suggested letter in the device's name in Properties, or keep the name if the letter is intended.

rule-ew-rds-004 = “{ $tag }” is used by { $count } devices
    .title = Duplicate designation
    .hint = Give one of the devices another designation.

rule-ew-rds-007 = { $device }: the letter code { $letter } uses reserved letters: { $io_form ->
        [none] {""}
       *[other] { $io } is not used in letter codes
    }{ $class_form ->
        [after] , and the identifier set { $set } reserves the class letter { $class }
        [alone] the identifier set { $set } reserves the class letter { $class }
       *[none] {""}
    }{ $other ->
        [yes] , and the identifier set reserves it
       *[no] {""}
    }
    .title = Reserved letters
    .hint = Do not use the letters I and O in a letter code. Choose another letter.

rule-ew-rds-009 = the { $kind ->
        [letter] letter code
        [frozen] frozen tag
       *[designation] terminal designation
    } { $text } of { $device } contains non-Latin characters that look like Latin ones: { $chars }. Search and cross-references cannot find it. Enter it again in Latin letters.
    .title = Confusable character
    .hint = Replace the character with the normal Latin letter.

rule-ew-rds-010 = the structure codes { $codes } differ only in separators or case. Merge them into one node and keep the other spellings as aliases.
    .title = Structure-code variants
    .hint = Merge the structure nodes whose codes differ only in spelling.

## EW-REL: the release gate

rule-ew-rel-001 = revision { $revision }: { $form ->
        [author] no author is set. Set the author with Check ▸ Revision ▸ Set author
        [checker] no checker is set. The checker must approve the revision
        [four-eyes] the checker is the author ({ $role ->
            [customer] customer
            [end_user] end user
            [panel_builder] panel builder
            [author] author
            [checker] checker
            [engineer] engineer
           *[other] { $role }
        }). Another party must approve the revision
        [sign-off] the sign-off is missing. The checker must approve the saved revision
       *[stale] the content was edited after the sign-off. Approve the revision again
    }.
    .title = Four-eyes principle
    .hint = Set the author, then let another party approve the saved revision. Approve it again after the content is edited.

rule-ew-rel-004 = revision { $revision }: the label of the open revision does not come after { $later }. Revision labels must increase, and the open revision comes last.
    .title = Revision label order
    .hint = Enter a label in the project's label format that comes after all earlier labels, or a word such as Draft.

## EW-TERM: terminals

rule-ew-term-001 = a terminal of { $strip } has no designation
    .title = Terminal without designation
    .hint = Open the message to go to the terminal, and enter its Designation in Properties.

rule-ew-term-002 = { $form ->
        [taken] designation { $designation } is already used on { $end ->
            [untagged] the strip
           *[named] { $strip }
        } ({ $count } terminals){ $remedy ->
            [both] . Use { $free } or swap { $old } ↔ { $designation }.
           *[free] . Use { $free }.
        }
       *[used] designation { $designation } is used by { $count } terminals of { $end ->
            [untagged] the strip
           *[named] { $strip }
        }
    }
    .title = Duplicate designation
    .hint = Renumber the strip, or give one of the terminals another designation.

rule-ew-term-003 = spare terminal { $terminal } is wired on its field side. Wire it on the other side or clear its spare state.
    .title = Spare wired on the field side
    .hint = Remove the field-side wire, or clear the terminal's spare state.

rule-ew-term-004 = bridge group { $group } of { $strip } is invalid: { $shafts ->
        [yes] { $sep_shafts }it runs over { $shaft_count } shafts
       *[no] {""}
    }{ $reaches ->
        [yes] { $sep_reaches }it reaches { $reached }
       *[no] {""}
    }{ $overlaps ->
        [yes] { $sep_overlaps }it overlaps bridge group { $overlapped } on the same shaft
       *[no] {""}
    }. A bridge group connects terminals of one strip on one shaft, and may skip a terminal in between.
    .title = Bridge group invalid
    .hint = Bridge only terminals of one strip. Put overlapping bridges on separate shafts, or use a wire.

rule-ew-term-005 = { $terminal } is bonded to the rail but has no PE connection point. The terminal is not connected to the PE of any location.
    .title = Rail bonding on a non-PE terminal
    .hint = Clear the rail bonding, or make the terminal a PE terminal.

rule-ew-term-006 = { $terminal } is on wire { $wire } but is not connected to it. Connect it to the wire or move it.
    .title = Terminal on a wire but not connected
    .hint = Connect the terminal to the wire, or move it off the wire.

rule-ew-term-007 = { $count ->
        [one] { $terminals } is turned the wrong way. Its { $wires ->
            [one] wire to { $far } is
           *[many] wires to { $far } are
        } on the cabinet side
       *[many] { $terminals } are turned the wrong way. Their wires to { $far } are on the cabinet side
    }.
    .title = Terminal turned the wrong way
    .hint = Swap the sides of the terminals, or set the field side of the strip to the side where the wires are.

## collisions after a merge

rule-ew-core-013 = { $collision } after a merge. { $keeper ->
        [frozen] The record with the frozen tag
       *[oldest] The oldest record
    } keeps it, and { $others ->
        [many] the others
       *[one] the other
    } must change.
    .title = Collision after a merge
    .hint = Renumber the newer device with the quick fix, or give one of the records another number.

## EW-IMP: the import findings of the migration report

rule-ew-imp-001 =
    .title = Input limit exceeded, item or file not imported
    .hint = Split the source into smaller files, or remove the items above the limit, and import again.

rule-ew-imp-002 =
    .title = Unreadable or invalid item skipped
    .hint = Correct the item in the source, or draw it again in this project.

rule-ew-imp-003 =
    .title = Unresolved reference left out
    .hint = Draw the missing connection or link again in this project.

rule-ew-imp-004 =
    .title = Content intentionally left out
    .hint = No action is needed. This content has no counterpart in a project. Draw it again if it is needed.

rule-ew-imp-005 =
    .title = Inferred object to be checked
    .hint = Check the inferred object and confirm or split it.

rule-ew-imp-006 =
    .title = Font substituted
    .hint = No action is needed. Choose another text style if the substitute looks different in print.

rule-ew-imp-007 =
    .title = Value mapped through an alias table
    .hint = Check the mapped value. If the alias is wrong, revert the value or choose another one.

rule-ew-imp-008 =
    .title = Value ElektraWatt does not have
    .hint = Follow the instruction in the message, or choose a value that is known in the project. Some messages have a quick fix.

rule-ew-imp-009 =
    .title = Printed text differs from the source
    .hint = Compare the computed text with the source's printed text and correct the one that is wrong.

rule-ew-imp-010 = { $record } was removed in { $file } but is kept here. Delete it if it is no longer needed.
    .title = Removed in the source, kept here
    .hint = Open the message to go to the record. If you keep it, you do not need to do anything.

rule-ew-imp-011 = { $record } was changed both in { $file } and here. The version in this project is kept.
    .title = Changed in the source and here, kept here
    .hint = Compare the change in the source with the change in this project, and copy what is needed manually.

rule-ew-imp-101 =
    .title = Stored label differs from the formula result
    .hint = Use the calculated tag, or keep the stored label as the Frozen tag in Properties.

rule-ew-imp-103 =
    .title = Label kept from the drawing
    .hint = Keep the label, or use the quick fix to number the tag automatically.

rule-ew-imp-104 =
    .title = Per-folio title-block value conflict
    .hint = Create the revisions that the folios refer to and remove the per-page values.

rule-ew-imp-109 =
    .title = Strip segments merged into one strip
    .hint = No action is needed. Split the strip if the segments are separate strips.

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
    .hint = Set the wiring of the junction to Chain if it was wired that way in the source.

rule-ew-imp-119 =
    .title = Element imported as a box
    .hint = Click the box on the page and choose Set function… in Properties, or keep the box.

rule-ew-imp-120 =
    .title = Duplicate element UUID resolved
    .hint = No action is needed. Each copy has its own record.

rule-ew-imp-122 =
    .title = Element without a label, tag created
    .hint = Give the device a label. Until then, its tag is printed as "?".

rule-ew-imp-124 = { $device } is drawn with { $drawn }, but the lists show the pins of its part: { $printed }. Use Change symbol… to draw it like the part.
    .title = Drawing and part have different pins
    .hint = The element was imported with this drawing. To show the pins of the part, choose Change symbol… in the symbol's menu and select a matching symbol. If the wires then cross in the symbol, mirror it top to bottom. You can also leave the drawing as it is.

rule-ew-imp-102 =
    .title = Structure-code spelling variants
    .hint = Merge the variants into one structure code and keep the others as aliases.

rule-ew-imp-105 =
    .title = Per-folio description kept as an override
    .hint = Remove the override to print the project description again, or keep it.

rule-ew-imp-114 =
    .title = Imported text styles not bound to slot kinds
    .hint = Apply the text style that belongs to the slot kind.

# The quick fixes' labels: the window's text of a fix by its key (`QuickFix::key`); the en-GB
# text is the fix's English label, which the CLI and the JSON print.
fix-take-proposed-size = Use the proposed size
fix-take-part-cores = Take the cores of the cable part
fix-drop-override = Remove override
fix-variant-own = Use the part's own number
fix-route = Route
fix-next-free-address = Use the next free address, { $p0 }
fix-anchor-graphics-centre = Anchor at the graphics centre
fix-renumber-newer = Renumber the newer device
fix-unfreeze-tag = Unfreeze the tag
fix-realise-primary-part = Place the primary part again
fix-rebind-map-channel = Bind to the channel in the part map
fix-declare-pelv-bond = Declare 0 V–PE bond (PELV)
fix-mark-cp-unused = Mark not used
fix-reset-end = Reset to default
fix-add-end-plate = Add the end plate { $p0 } after { $p1 }
fix-plug-sensor = Plug into { $p0 } of { $p1 }
fix-remove-mount = Remove the mounting
fix-join-mark = Connect the pin and the mark
fix-plc-take-out = Remove from the rack
fix-plc-part-use-clear = Use the PLC data of the first part that has them
plc-part-use-none = { $p0 } is in the PLC as a module, but its PLC data comes from a part that the device does not have
fix-plc-bind-pins = Bind the channels to their pins
fix-blank-position = Blanking plate on position { $p0 }
fix-edit-part = Edit part…
fix-open-bus-symbol = Open the bus symbol
fix-choose-part = Choose part…
fix-place-gland-bottom = Place on the bottom
fix-choose-gland = Choose gland…
fix-open-cable = Open the cable…
fix-junction-sequence = Junction sequence…
fix-say-supply = Mark incoming supply…
fix-open-project-supply = Open Project properties
fix-type-output-current = Enter the output current…
fix-type-rated-current = Type the rated current…
fix-edit-stock = Edit stock…
fix-add-generic-stock = Add the generic stock
fix-make-cable = Make a cable of them…
fix-make-cable-one = Make a cable of it…
fix-take-gland = Use { $p0 }
fix-remove-hole = Remove the hole
fix-swap-sides = Swap sides
fix-workshop-stock = Workshop stock…
fix-field-side = Set the field side of { $p1 } to side { $p0 }
fix-drop-lost-choices = Discard the choices without a hole
fix-draw-valves = Draw the valves in the valve terminal
fix-continue-drawing = Continue the drawing
fix-turn-round = Turn it round
fix-screw-in = Screw it in
fix-take-fitting-off = Remove the fitting
fix-number-tubes-anew = Renumber the others
fix-number-by-potential = Number wires by potential
fix-take-tube-number-off = Remove the number from the others
terminal-parts-no-folio = The section has no free page number after { $p0 }.
fix-plug-open-ports = Plug the open ports
fix-text-style-minimum = Set to 1.2 mm

# The words a rule prints where a record has no name of its own: a rule passes them to its pattern by key,
# and each language prints its own.
title-field-object = Name on the drawings
title-field-document-title = Subtitle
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
word-scope-row = { $p0 }, row { $p1 }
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
word-a-role-of-a-newer-format = a role from a newer format
word-a-drawn-page = a drawn page
word-a-section-divider = a section divider
word-a-report-page = a report page
word-the-strip = the strip
word-a-device-that-is-not-a-terminal = a device that is not a terminal
word-the-project = the project
word-a-logical-bus-net = a logical bus net
word-a-physical-bus-net = a physical bus net
word-a-connection-point-of-another-page = a connection point on another page
word-its-target = its target
word-the-station = the station
word-a-station = a station
word-an-f-module = an F-module
word-the-sensor = the sensor
word-the-cable = the cable
word-the-device = the device
word-current-newer = a current type from a newer format
word-earthing-floating = floating
word-earthing-newer = an earthing type from a newer format
# The text styles by the names the Text styles page lists them under (`messages::text_style_name`).

rule-ew-imp-251 =
    .title = Drawing without a unit, read in the chosen unit
    .hint = Check the size of the drawing. If it is wrong, import the drawing again in the right unit.

rule-ew-imp-252 =
    .title = SHX font replaced by a bundled font
    .hint = Check the texts. Their width may differ from the original SHX font.

rule-ew-imp-253 =
    .title = Drawing entity not imported
    .hint = Draw the missing entity manually, or import a 2D export of the drawing.

rule-ew-imp-254 =
    .title = External file not opened
    .hint = If the external file is needed on the page, place it manually.

rule-ew-imp-255 =
    .title = Hatch pattern reduced to its outline
    .hint = Draw the fill of the hatch manually if it is needed on the page.

rule-ew-imp-257 =
    .title = DWG converted by the ODA File Converter
    .hint = Compare the page with the DWG.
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
    }. { $count } object(s) differ ({ $objects }{ $more ->
        [none] {""}
       *[other] {" "}and { $more } more
    }). Export it again, or import the file of the PLC software.
    .title = Project changed since the last exchange
    .hint = Export the configuration project again, or import the file of the PLC software.

rule-ew-prc-002 = { $form ->
        [device] instrument tag { $tag } no longer has a device. Apply the instrument list again, or remove the tag from the list
       *[channel] instrument tag { $tag } ({ $signal }) has no channel because no spare { $signal } channel was free. Add a module or free a channel, then apply the instrument list again
    }.
    .title = Instrument tag not assigned
    .hint = Use Import instrument list… to apply the list again.

rule-ew-imp-206 =
    .title = Report column not mapped
    .hint = Map the column in the report's column mapper and import the report again, or leave it out.

rule-ew-imp-207 =
    .title = Levels of multi-level terminals merged
    .hint = Check the terminal's levels against the report.

## Words another part of the program wrote: the store's integrity findings, the text an importer stored, an importer's quick fix

words-as-written = { $p0 }
# A finding's subject in words (what the message is about), rendered where the message is.
subject-waiver = waiver { $p0 }
subject-ip = interruption point { $p0 }
subject-tbd = TBD { $p0 }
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
# Between two reserved letters I and O (EW-RDS-007): each is its own clause in English.
join-reserved-letters = {" is not used in letter codes; "}
