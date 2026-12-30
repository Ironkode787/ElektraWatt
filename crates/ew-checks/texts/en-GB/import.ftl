# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# What an import finding says (`ew_interop_api::Say`, doc 14 §2.4): one message `import-<kind>` for each message kind an
# importer declares, its arguments by the names the kind declares. A value of the source file (a name, a path, a value as
# typed) stands as it is; a word of the program an importer stores by name (a unit, a kind of record, a reason) is
# worded here by a term. The migration report (the EW-IMP rules) and the import's own report read these texts.

## The words an importer stores by name: `import-word-<argument>-<value>`, which the argument of that name is replaced by

-dropped = row dropped:

import-word-unit-um = micrometres
import-word-unit-mm = millimetres
import-word-unit-cm = centimetres
import-word-unit-dm = decimetres
import-word-unit-m = metres
import-word-unit-in = inches
import-word-unit-ft = feet
import-word-unit-yd = yards

import-word-what-parent = parent
import-word-what-interruption-point = interruption point
import-word-what-terminal = terminal
import-word-what-location = location
import-word-what-party = party

import-word-rows-devices = devices
import-word-rows-structure = structure

import-word-why-syntax = not a decimal number
import-word-why-too-long = too many significant digits
import-word-why-out-of-range = value out of range

import-word-route_reason-no-position = an end has no position on the page
import-word-route_reason-direction-unknown = the direction of a terminal is unknown
import-word-route_reason-out-of-range = a coordinate is out of range
import-word-route_reason-slanted = a segment is neither horizontal nor vertical
import-word-route_reason-off-grid = a corner is off the 5 px grid
import-word-route_reason-overlap = a segment runs over another

import-word-end_reason-no-cp = terminal is not mapped to a connection point
import-word-end_reason-not-imported = element was not imported
import-word-end_reason-terminal-not-found = terminal not found
import-word-end_reason-terminal-not-specified = terminal not specified
import-word-end_reason-element-not-found = element not found
import-word-end_reason-terminal-id-not-found = terminal id not found
import-word-end_reason-nothing-named = no element and no terminal id

import-word-drop_reason-builtin-fndef = the definition references a built-in function definition
import-word-drop_reason-cable-or-fndef = the cable or the function definition was not imported
import-word-drop_reason-master-or-fndef = the master or the function definition was not imported
import-word-drop_reason-ip-fndef = folio report needs the built-in interruption point `ew.fn.ip`, which is not available
import-word-drop_reason-terminal-builtin-fndef = the terminal definition references a built-in function definition

import-word-logo_reason-no-logo = the logo is not in the template
import-word-logo_reason-storage = the logo is stored in a format that is not supported
import-word-logo_reason-too-large = the file is larger than the limit
import-word-logo_reason-refused = the file is not a supported image
import-word-logo_reason-no-size = the image file has no size
import-word-logo_reason-geometry = the logo does not fit its cell

import-word-dimension-width = width
import-word-dimension-height = height
import-word-dimension-depth = depth

import-word-ident-type-number = type number
import-word-ident-order-number = order number

import-word-role-main = main
import-word-role-aux = aux

import-word-direction-target = target
import-word-direction-source = source

import-word-arrow-incoming = incoming
import-word-arrow-outgoing = outgoing

## An import that found no kind of its own

import-unknown = This finding comes from a newer version of ElektraWatt and cannot be shown in this version.

## Tables of the `ew` dialect

import-tables-column-unknown = unknown column “{ $column }” ignored
import-tables-columns-missing = table not imported: required column(s) missing: { $columns }
import-tables-row-key-empty = { -dropped } empty key
import-tables-row-key-duplicate = { -dropped } duplicate key
import-tables-findings-capped = { $count } further findings were not listed (at most { $limit } per import)
import-tables-file-not-csv = not a .csv file, ignored
import-tables-table-unknown = unknown table, ignored
import-tables-csv-bom = table not imported: file starts with a byte order mark
import-tables-csv-not-utf8 = table not imported: line { $line }: not valid UTF-8
import-tables-csv-empty = table not imported: file has no header row
import-tables-csv-empty-column-name = table not imported: column { $column } has no name
import-tables-csv-duplicate-column = table not imported: duplicate column name “{ $name }”
import-tables-csv-empty-line = table not imported: line { $line }: empty line
import-tables-csv-stray-quote = table not imported: line { $line }, column { $column }: unexpected quote
import-tables-csv-stray-cr = table not imported: line { $line }, column { $column }: unexpected carriage return
import-tables-csv-unterminated-quote = table not imported: line { $line }, column { $column }: closing quote is missing
import-tables-csv-ragged-row = table not imported: line { $line }: expected { $expected } fields, found { $found }
import-tables-cell-empty = { -dropped } column “{ $column }” is empty
import-tables-cell-not-ident = { -dropped } column “{ $column }”: “{ $value }” is not an identifier: { $ident_why }
import-tables-cell-not-uint = { -dropped } column “{ $column }”: “{ $value }” is not an unsigned integer
import-tables-cell-out-of-range = { -dropped } column “{ $column }”: “{ $value }” is out of range
import-tables-cell-not-int = { -dropped } column “{ $column }”: “{ $value }” is not an integer
import-tables-cell-not-dec = { -dropped } column “{ $column }”: “{ $value }” is not a decimal: { $number_why }
import-tables-cell-not-gauge = { -dropped } column “{ $column }”: “{ $value }” is not an AWG size (AWG40 to AWG4/0)
import-tables-cell-not-bool = { -dropped } column “{ $column }”: “{ $value }” is not true or false
import-tables-cell-not-date = { -dropped } column “{ $column }”: “{ $value }” is not a date (YYYY-MM-DD)
import-tables-cell-list-malformed = { -dropped } column “{ $column }”: malformed list “{ $value }”
import-tables-cell-not-one-of = { -dropped } column “{ $column }”: “{ $value }” is not one of { $names }
import-tables-cell-length-count = { -dropped } column “{ $column }”: { $expected } lengths in mm, not { $found }
import-tables-cell-not-point = { -dropped } column “{ $column }”: “{ $value }” is not a point `u v`
import-tables-cell-tech-malformed = { -dropped } column “{ $column }”: “{ $value }” is not <key>=<value>
import-tables-cell-tech-unit-unknown = { -dropped } column “{ $column }”: “{ $symbol }” is not a unit of the format
import-tables-cell-key-repeated = { -dropped } column “{ $column }”: a key is repeated
import-tables-cell-colour-invalid = { -dropped } column “{ $column }”: “{ $value }”: { $colour_why }
import-tables-colour-foreign = column “{ $column }”: “{ $alias }” kept as a foreign colour code (IEC 60757: { $code })
import-tables-colour-foreign-many = column “{ $column }”: { $pairs } kept as foreign colour codes (IEC 60757)
import-tables-colour-foreign-refused = { -dropped } column “{ $column }”: “{ $alias }” is a foreign colour code (IEC 60757: { $code }). A strict import does not accept foreign codes (EW-CORE-031).
import-tables-colour-foreign-many-refused = { -dropped } column “{ $column }”: { $pairs } are foreign colour codes (IEC 60757). A strict import does not accept foreign codes (EW-CORE-031).
import-tables-fix-use-colours = use { $codes }
import-tables-unknown = { -dropped } unknown { $what } “{ $value }”
import-tables-unknown-in = { -dropped } unknown { $what } “{ $value }” in column “{ $column }”
import-tables-parent-cycle = { -dropped } parent chain is a cycle ({ $rows })
import-tables-parent-dropped = { -dropped } its parent “{ $parent }” was dropped
import-tables-not-interruption-point = { -dropped } “{ $value }” is not an interruption point
import-tables-interruption-point-no-cp = { -dropped } “{ $value }” has no connection point
import-tables-not-endpoint = { -dropped } “{ $value }” is not an endpoint (`<device>:<cp>`, `ip:<point>` or `@<junction>`)
import-tables-terminal-cp-needs-selector = { -dropped } “{ $value }”: a terminal connection point needs a selector (`/a`, `/s1`, `/field` …)
import-tables-occurrence-bad = { -dropped } “{ $value }”: bad occurrence
import-tables-occurrence-from-one = { -dropped } “{ $value }”: occurrences count from 1
import-tables-device-no-cp = { -dropped } device “{ $device }” has no connection point “{ $designation }”{ $count ->
        [0] { "" }
       *[other] . Available: { $points }.
    }
import-tables-endpoint-ambiguous = { -dropped } “{ $value }” is ambiguous. Add `#<n>` ({ $count } connection points “{ $designation }”).
import-tables-occurrence-of = { -dropped } “{ $value }”: occurrence { $index } of { $count }
import-tables-terminal-no-cp = { -dropped } terminal “{ $terminal }” has no connection point “/{ $selector }”
import-tables-terminal-cp-ambiguous = { -dropped } terminal “{ $terminal }”: “/{ $selector }” is ambiguous ({ $count } connection points)
import-tables-frame-row-range = { -dropped } cell “{ $cell }”: row must be A–H
import-tables-frame-column-range = { -dropped } cell “{ $cell }”: column must be 0–16
import-tables-place-off-grid = { -dropped } position is not on the page grid
import-tables-place-unreachable = { -dropped } the anchor of the symbol cannot be placed exactly on this cell position (anchor on half a grid step)
import-tables-place-out-of-range = { -dropped } position out of range
import-tables-column-needs = { -dropped } column “{ $column }” needs column “{ $other }”
import-tables-columns-need = { -dropped } columns { $columns } need column “{ $other }”
import-tables-column-required-with = { -dropped } column “{ $column }” is empty (required with “{ $other }”)
import-tables-not-cable-device = { -dropped } “{ $value }” is not a cable device
import-tables-not-cable-device-in = { -dropped } “{ $value }” in column “{ $column }” is not a cable device
import-tables-route-needs-page = { -dropped } column `route` needs a page
import-tables-kind-unsupported = { -dropped } column `kind`: “{ $value }” is not supported (wire, core, bridge or bus)
import-tables-cable-only-for-bus = { -dropped } column `cable` is only read for kind `bus`
import-tables-endpoints-same = { -dropped } both endpoints are the same
import-tables-route-end-not-drawn = { -dropped } column `route`: “{ $value }” is not a junction or a drawn connection point of a symbol or black box on the page of the connection
import-tables-route-corner-out-of-range = { -dropped } column `route`: a corner is out of range
import-tables-route-end-off-grid = { -dropped } column `route`: the point of an end is not on the page grid
import-tables-route-corner-off-grid = { -dropped } column `route`: a corner is not on the page grid
import-tables-route-item-bad = { -dropped } column `route`: “{ $value }” is not `<cell>` or `<cell> <dx> <dy>`
import-tables-route-px-bad = { -dropped } “{ $value }” is not a whole number of px
import-tables-junction-dropped = { -dropped } its junction “{ $value }” was dropped
import-tables-sequence-unknown-connection = { -dropped } unknown connection in the sequence: “{ $value }”
import-tables-sequence-not-at-junction = { -dropped } connection “{ $connection }” does not end at junction “{ $junction }”
import-tables-sequence-listed-twice = { -dropped } connection “{ $connection }” is listed twice
import-tables-sequence-missing = { -dropped } connection “{ $connection }” ends at junction “{ $junction }” but is missing from its sequence
import-tables-scheme-invalid = { -dropped } column `scheme`: “{ $value }” is not default, child or named:<name>
import-tables-strip-group-bad = { -dropped } column `strip_groups`: “{ $value }” is not <from>-<to>:<caption>
import-tables-cable-length-bad = { -dropped } column `cable_length`: “{ $value }” is not missing, from_part or a length in mm
import-tables-strip-and-cable = { -dropped } a device is a strip or a cable, not both
import-tables-key-must-be = { -dropped } the key must be “{ $key }”
import-tables-not-strip = { -dropped } “{ $value }” is not a strip
import-tables-template-origin =
    { -dropped } column `part`: the device has no part “{ $part }” in which template { $template } is the first with function definition “{ $fndef }” and role { $role } (template-origin rule)
import-tables-interruption-point-has-no-device = { -dropped } an interruption point has no device
import-tables-device-empty = { -dropped } column `device` is empty (only interruption points have no device)
import-tables-cp-alias-bad = { -dropped } column `cp_aliases`: “{ $value }” is not <designation>=<alias>
import-tables-cp-alias-no-single-cp = { -dropped } column `cp_aliases`: “{ $value }” does not match exactly one connection point
import-tables-main-function-repeats = { -dropped } device “{ $device }” already has a main function
import-tables-cp-alias-repeats = { -dropped } two aliases for one connection point
import-tables-no-main-function = { -dropped } device “{ $device }” has no main function
import-tables-slot-pos-bad = { -dropped } column `slot_pos`: “{ $value }” is not `<slot> <x> <y>`
import-tables-orient-bad = { -dropped } column `orient`: “{ $value }” is not a letter A to H
import-tables-interruption-point-drawn-alone = { -dropped } an interruption point cannot be drawn together with another function
import-tables-functions-of-different-devices = { -dropped } the functions belong to different devices
import-tables-interruption-point-drawn-twice = { -dropped } interruption point “{ $value }” already has a representation
import-tables-interruption-point-wrong-arrow =
    { -dropped } a { $direction } interruption point is drawn with the { $arrow } arrow. Symbol “{ $symbol }” is for the other direction.
import-tables-symbol-no-arrangement = { -dropped } symbol “{ $symbol }” has no arrangement “{ $arrangement }”
import-tables-symbol-no-text-slot = { -dropped } symbol “{ $symbol }” has no text slot { $slot }
import-tables-slot-moved-twice = { -dropped } column `slot_pos` moves slot { $slot } twice
import-tables-black-box-off-grid = { -dropped } black-box geometry is off the page grid
import-tables-interruption-point-undrawn = { -dropped } interruption point without a representation
import-tables-order-code-repeats = { -dropped } “{ $assembly }” already has an order code with n = { $n }
import-tables-covers-listed-twice = { -dropped } column `covers`: “{ $key }” is listed twice
import-tables-covers-not-descendant = { -dropped } column `covers`: “{ $key }” is neither “{ $assembly }” nor one of its descendants
import-tables-rate-zero = { -dropped } column `rate`: a data rate of 0 bit/s
import-tables-address-invalid = { -dropped } column `address`: “{ $value }” is not tbd, not_applicable or a PROFIBUS station address of a profibus_dp port
import-tables-function-dropped = { -dropped } the function “{ $value }” was dropped
import-tables-path-rail-points = { -dropped } column `path`: a rail has two points, not { $count }
import-tables-path-duct-points = { -dropped } column `path`: a duct has at least two points, not { $count }
import-tables-path-no-length = { -dropped } column `path`: segment { $index } has no length
import-tables-path-slanted = { -dropped } column `path`: segment { $index } is neither horizontal nor vertical
import-tables-location-has-space = { -dropped } the location already has layout space “{ $first }”. A location can have only one layout space.
import-tables-plate-frame-one-point = { -dropped } column `plate_frame`: enter one point as `u v`
import-tables-space-has-enclosure = { -dropped } the layout space already has enclosure “{ $first }”. A layout space can have only one enclosure.
import-tables-rail-profile-bad = { -dropped } column `profile`: the rail profile must be ts35x7_5, ts35x15, ts32 or ts15
import-tables-duct-size-bad = { -dropped } columns `width` and `height`: both must be a length greater than 0
import-tables-rail-position-negative = { -dropped } column `s`: a position on a rail cannot be negative
import-tables-device-not-using-part = { -dropped } device “{ $device }” does not use part “{ $part }”
import-tables-carrier-is-duct = { -dropped } carrier “{ $carrier }” is a duct. Nothing can be placed on a duct.
import-tables-device-already-placed = { -dropped } device “{ $device }” is already placed with this part by “{ $first }”
import-tables-clamp-bad = { -dropped } column “{ $column }”: “{ $value }” is not a clamp (a–z, s<n>, rail)
import-tables-pattern-index-repeats = { -dropped } pattern index { $index } repeated
import-tables-template-cps-empty = { -dropped } column `cps` is empty (pattern indexes are required for a template function)
import-tables-template-cp-not-in-pattern = { -dropped } column `cps`: “{ $value }” is not an index of the part's connection point pattern
import-tables-pattern-indexes-repeat = { -dropped } duplicate indexes in the connection point pattern
import-tables-station-dropped = the configuration project “{ $value }” was dropped. The station aspect is removed.
import-tables-solenoid-bad = { -dropped } column `position_map`: “{ $value }” is not <solenoid>:<channel expression> (`14:2p`)
import-tables-io-bad = { -dropped } column `io`: “{ $value }” is not <in|out>:<bits>[:<digital|analog>]
import-tables-channel-repeats = { -dropped } duplicate channel: “{ $module }” already has channel { $number }
import-tables-binding-is-junction = { -dropped } column `binding` must be a connection point, not a junction
import-tables-ends-same-device = { -dropped } both ends are the same device
import-tables-profile-row-missing = table ignored: profiles.csv has no “{ $kind }” row for this table
import-tables-profile-repeats = { -dropped } a second “{ $kind }” profile
import-tables-dbu-code-bad = { -dropped } column `dbu_code`: “{ $value }” is not <code>:<base>:<shade>
import-tables-cell-not-json = { -dropped } column “{ $column }”: not JSON: { $reason }
import-tables-size-differs = { -dropped } column “{ $class }”: the size “{ $size }” differs from “{ $first }” of an earlier row
import-tables-folio-range-reversed = { -dropped } folio_from is higher than folio_to
import-tables-grid-bad = { -dropped } column `grid`: “{ $value }” is not qet10 or mm4
import-tables-view-columns-go-together = { -dropped } view_surface and view_datum must be filled in together
import-tables-view-datum-one-point = { -dropped } column `view_datum`: enter one point as `x y` in mm
import-tables-surface-view-needs-panel-layout = { -dropped } a surface view can only be placed on a panel_layout page
import-tables-embedded-columns-go-together = { -dropped } embedded_page and embedded_rect must be filled in together
import-tables-block-needs-first-folio = { -dropped } a page-oriented block needs first_folio
import-tables-rect-bad = { -dropped } column `embedded_rect`: “{ $value }” is not x0;y0;x1;y1
import-tables-rect-reversed = { -dropped } column `embedded_rect`: “{ $value }” has a second corner that is smaller than the first
import-tables-format-product-sign = { -dropped } column “{ $column }”: a format cannot contain the product sign `-`
import-tables-format-unclosed = { -dropped } column “{ $column }”: unclosed `{"{"}` in “{ $format }”
import-tables-format-unknown-token = { -dropped } column “{ $column }”: unknown token “{"{"}{ $token }{"}"}” in “{ $format }”
import-tables-format-stray-brace = { -dropped } column “{ $column }”: stray `{"}"}` in “{ $format }”
import-tables-numbering-format-required = { -dropped } column `numbering_format` is required with the other numbering columns
import-tables-project-one-row = { -dropped } project.csv must have exactly one row
import-tables-supply-needs-values = { -dropped } a supply needs supply_u_nom and supply_frequency
import-tables-checker-is-author = { -dropped } columns `author` and `checker`: the checker cannot be the same party as the author
import-tables-second-open-revision = { -dropped } column `state`: a second open revision. Only one revision can be open.
import-tables-changed-page-twice = { -dropped } column `changed_pages`: page “{ $value }” listed twice
import-tables-revision-label-bad = { -dropped } column `key`: not a revision label

## QElectroTech

import-qet-style-unsupported = style “{ $name }:{ $value }” not supported
import-qet-style-pairs-dropped = { $count } further unsupported style pairs dropped
import-qet-style-pairs-not-parsed = { $count } further style pairs not read. At most { $limit } are read per primitive.
import-qet-style-pairs-over-budget = { $count } unsupported style pairs dropped. At most { $limit } are kept per definition.
import-qet-findings-over-cap = { $count } further findings in this definition not listed. At most { $limit } are reported per definition.
import-qet-line-end-unsupported = line end “{ $value }” not supported, drawn without marker
import-qet-arc-fill-unsupported = arc filling not supported, drawn unfilled
import-qet-terminal-type-unsupported = terminal type “{ $value }” not supported
import-qet-alignment-unsupported = { $attribute } “{ $value }” not supported, { $used } used
import-qet-font-not-understood = font “{ $value }” not recognised, default style used
import-qet-size-not-understood = size “{ $value }” not recognised, default style used
import-qet-font-substituted = font family “{ $family }” substituted by { $by }
import-qet-font-substituted-no-table = font family “{ $family }” substituted by { $by } (not in the font table)
import-qet-text-colour-dropped = text colour “{ $value }” dropped
import-qet-element-unsupported = unsupported element <{ $name }> dropped
import-qet-name-language-dropped = name with language “{ $value }” dropped: not a language tag
import-qet-item-attribute-missing = item skipped: missing attribute { $name }
import-qet-item-attribute-bad = item skipped: attribute { $name }=“{ $value }”: { $why }
import-qet-item-value-bad = item skipped: { $attribute }: { $why }
import-qet-item-marker-coordinate = item skipped: marker coordinate out of range
import-qet-item-line-length = item skipped: line length out of range
import-qet-item-marker-radius = item skipped: marker radius out of range
import-qet-item-polygon-points = item skipped: polygon has { $count } point(s), at least 2 needed
import-qet-item-terminal-orientation = item skipped: terminal orientation “{ $value }” not recognised
import-qet-item-user-property-empty = item skipped: empty name for a user property
import-qet-item-user-property-bad = item skipped: user property { $name }: { $ident_why }
import-qet-item-text-lines = item skipped: text: too many lines
import-qet-item-text-line-range = item skipped: text: line out of range
import-qet-item-text-from-bad = item skipped: text_from “{ $value }” not recognised
import-qet-item-composite-bad = item skipped: qet.composite: { $ident_why }
import-qet-label-shared = label “{ $label }” is used by several elements. Each element keeps it as its own tag.
import-qet-label-off-rule = label “{ $label }” does not match the page rule {"{"}page{"}"}{"{"}letter{"}"}{"{"}counter{"}"}. It is kept as the element's own tag and is not renumbered.
import-qet-label-not-ident = label “{ $label }” is not an identifier. It is kept as text and the tag is not numbered.
import-qet-slave-without-master = slave element without a linked master. It is imported as a separate device with a main function.
import-qet-elements-unlabelled =
    { $count ->
        [one] 1 element without label. The device tag gets the prefix letter of the element or else of its kind (“{ $letter }” if unknown) and is numbered on import. The tag is not printed on the page, as in QET
       *[other] { $count } elements without label. The device tags get the prefix letter of the element or else of its kind (“{ $letter }” if unknown) and are numbered on import. The tags are not printed on the page, as in QET
    }.
import-qet-element-info-kept = element information “{ $name }” kept as text on { $count } elements (not mapped to part, data or structure fields)
import-qet-element-text-bad-position = element text { $number } skipped: bad x/y
import-qet-element-dropped-position = element dropped: position out of range
import-qet-element-dropped-definition = element dropped: element definition “{ $path }” not found or not imported
import-qet-element-uuid-shared = element UUID is the same as that of an earlier element (copy-paste). The elements are identified by folio and occurrence.
import-qet-thumbnail-graphic = thumbnail element is a graphic and is not imported
import-qet-black-box = QElectroTech has no type for this element. It is imported as a box with its pins.
import-qet-pass-through-terminals = { $count } terminals where a pass-through pair is expected. No internal links are created.
import-qet-project-findings-capped = { $count } further findings not listed (at most { $limit } per project): { $per_code }
import-qet-free-text-bad-position = free text skipped: bad x/y
import-qet-shape-point-no-xy = shape skipped: a point without x/y
import-qet-shape-few-points = shape skipped: fewer than two points
import-qet-shape-type-unknown = shape skipped: shape type “{ $value }” not recognised
import-qet-shape-out-of-range = shape skipped: { $why }
import-qet-shape-dash-dot-dot = dash-dot-dot line drawn dash-dot
import-qet-shape-pen-style = pen style “{ $value }” drawn solid
import-qet-shape-pen-colour = pen colour “{ $value }” drawn black
import-qet-shape-brush = brush “{ $value }” drawn solid
import-qet-image-too-large = image skipped: the image file has { $size }, more than the limit of { $limit }
import-qet-image-refused = image skipped: { $image_why }
import-qet-image-no-size = image skipped: the image file has no size
import-qet-image-bad-position = image skipped: bad x/y
import-qet-image-out-of-range = image skipped: { $why }
import-qet-image-rotation-dropped = image rotation dropped. Images cannot be rotated.
import-qet-collection-path-twice = collection path occurs twice. The first definition is used.
import-qet-definition-refused = element definition not imported: { $reason }
import-qet-symbol-map-bound = { $file }, line { $line }: { $count } elements bound to “{ $key }”
import-qet-symbol-map-unused = { $file }, line { $line }: the definition in this line is not used by any element in this set
import-qet-per-folio-value-differs = per-folio { $property_set } value “{ $name }” differs ({ $distinct } distinct values), kept per page: { $list }
import-qet-folio-kept-as-found = folio “{ $folio }” is already used by an earlier diagram. It is kept unchanged.
import-qet-default-folio-label = { $count } folios use QET's default folio label `%id/%total` (printed { $example } …). ElektraWatt prints the folio index.
import-qet-saved-file-path-dropped = project property `savedfilepath` dropped (a local file path)
import-qet-top-level-not-imported = <{ $name }> ({ $count }) not imported
import-qet-xref-own-formulas = masters of type “{ $kind }” have their own cross-reference formulas “{ $own_master }” and “{ $own_slave }”. They are printed with “{ $master }” and “{ $slave }”, as for most types.
import-qet-xref-display-cross = masters of type “{ $kind }” show their contacts as a cross in QET. They are printed as a list of positions.
import-qet-xref-snap-bottom = the cross-reference of masters of type “{ $kind }” is at the bottom of the folio in QET. It is printed under the label.
import-qet-xref-slave-position = for slaves of masters of type “{ $kind }”, QET prints the position of the master beside the label. It is printed under the label.
import-qet-xref-prefix-not-printed = masters of type “{ $kind }”: the { $contact }-contact prefix “{ $text }” is not printed
import-qet-xref-masters-format = masters list their contacts with “{ $master }” in QET. They are printed with the folio-report format “{ $report }”.
import-qet-xref-folio-index = cross-references use QET's folio-index variable `%f` (“{ $value }”)
import-qet-element-bad-position = element skipped: bad x/y
import-qet-orientation-invalid = invalid orientation “{ $value }”, 0 used
import-qet-segment-bad-length = segment dropped: bad length
import-qet-collection-category-path-long = collection category skipped: path too long
import-qet-collection-element-path-long = collection element skipped: path too long
import-qet-collection-element-no-definition = collection element without definition
import-qet-terminals-continue-strip = { $count } terminal elements without a strip header on this folio are added to strip { $strip } of the previous folio
import-qet-terminals-inferred-strip = { $count } terminal elements without strip header or label prefix are assigned to strip X?{ $folio }
import-qet-strip-segments = strip drawn in { $count } segments with one designation. They are merged into one strip.
import-qet-terminals-numbered-by-sequence = { $count } terminals of this strip had no usable designation and are numbered after the others
import-qet-table-own-query = a table with its own query is not imported
import-qet-tables-as-report-blocks = QET's tables are imported as report blocks with the columns and the table style of ElektraWatt
import-qet-table-no-position = a table without a usable position and size is not imported
import-qet-table-continues = this table continues the table on folio { $folio }. Only the table on that folio is drawn.
import-qet-table-orphan = a continuation table without a first table in the project is not imported
import-qet-border-defaults = a border has a number or size of columns or rows that is not supported. QET's default is used: 17 columns of 60 px and 8 rows of 80 px.
import-qet-title-block-below = a title block QET draws at the right of the border is drawn below it
import-qet-title-block-template-missing = the title-block template “{ $name }” is not in the project. QET's default title block is drawn.
import-qet-border-headers-shown = a border that hides only its column or only its row header shows both
import-qet-title-block-path-variable = the title-block variable “%{ $name }” refers to a local file path and is not printed
import-qet-title-block-grid-bad = the grid of title-block template “{ $template }” cannot be read. QET's default title block is not drawn instead.
import-qet-title-block-cell-outside = a cell outside the grid of title-block template “{ $template }” is not drawn
import-qet-logo-not-imported = the title-block logo “{ $logo }” is not imported ({ $logo_reason }). The cell stays empty.
import-qet-element-dropped = element dropped: { $drop_reason }
import-qet-folio-report-names-differ = folio-report pair names differ: source “{ $source }”, target “{ $target }”. The pair is named “{ $pair }”.
import-qet-folio-report-shares-name = folio report “{ $name }” is not linked to another report in QET but has the same name as other reports. It is renamed “{ $named }” and stays unpaired.
import-qet-ip-name-explicit-pairs = interruption-point name “{ $name }” has { $count } explicit QET pairs. The chain order is set (sort 2i, 2i + 1) and the pairs in the project use chain mode.
import-qet-folio-report-terminals = folio report with { $count } terminals. Only the first is used as the connection point of the interruption point.
import-qet-folio-report-names-synthesised = { $count } folio-report names created as IP-{ $folio }-<n> (no label or text on either end)
import-qet-conductor-dropped = conductor dropped: end { $which }: { $end_reason }
import-qet-conductor-same-cp = conductor dropped: both ends are on the same connection point
import-qet-conductor-end-repeated = conductor end { $which }: the element UUID occurs more than once on this folio. The end is connected to the first copy.
import-qet-wire-number-kept = wire number “{ $value }” kept as text
import-qet-conductor-field-kept = conductor { $name } kept as text on { $count } conductors ({ $distinct } distinct values) and not mapped to wire properties
import-qet-junction-star = junction wiring assumed (star) at a QET junction element
import-qet-wire-unrouted = wire left unrouted: { $route_reason }
import-qet-wire-stored-path-not-kept = stored path not kept ({ $route_reason }). QET's automatic path is used.
import-qet-collection-too-deep = { $path }: not converted: more than { $depth } folders deep
import-qet-collection-too-large = { $path }: not converted: larger than { $limit }
import-qet-collection-not-utf8 = { $path }: not converted: not UTF-8 text
import-qet-collection-not-converted = { $path }: not converted: { $reason }
import-qet-collection-element-twice = { $path }: same element as in an earlier file, kept once

## EPLAN

import-eplan-terms-notice-shown = the EPLAN Data Portal terms notice was shown before this EDZ import
import-eplan-fndef-not-mapped = the function definition “{ $definition }” of part “{ $part }” is not in the function-definition table. The pins are generic.
import-eplan-plc-part-box = part “{ $part }” is a PLC part. It is imported as a box with its pins, without channels and addresses.
import-eplan-pins-not-known = part “{ $part }” is imported as a box. The file does not specify what the pins { $pins } carry. Enter this in Parts, under Potential.
import-eplan-valve-coils-kept = valve part “{ $part }” has { $coils ->
        [one] 1 coil
       *[other] { $coils } coils
    } and { $pilots ->
        [one] 1 pilot port
       *[other] { $pilots } pilot ports
    }. Not exactly one valve function with its number of ways matches this. The function of the row is kept, with solenoids for the available coils. Choose the valve function in Parts, or enter it in your own row.
import-eplan-macro-read = the pieces and ports of part “{ $part }” are read from the schematic macro “{ $macro_file }”. The part file has no function template.
import-eplan-macro-read-not-fluid = the pieces and ports of part “{ $part }” are read from the first variant of the schematic macro “{ $macro_file }”, which has no fluid variant. Check them in Parts.
import-eplan-macro-absent = the schematic macro “{ $macro_file }” of part “{ $part }” is not in the file. The part is imported without pieces. Choose its function in Parts.
import-eplan-macro-unreadable = the schematic macro “{ $macro_file }” of part “{ $part }” cannot be read. The part is imported without pieces. Choose its function in Parts.
import-eplan-sensor-mark-only = sensor part “{ $part }” is imported as a cylinder sensor mark, plugged only. The file does not specify the electrical piece for the wires { $pins } (PNP or NPN, normally open or closed). Choose the electrical piece in Parts. The wires are then assigned to it by name.
import-eplan-left-as-made = part “{ $part }” keeps the data entered in Parts where the file differs: { $line }
import-part-piece-comes-in = Piece { $piece } is added
import-part-piece-has-pins = Piece { $piece } now has the pins { $pins }
import-part-piece-goes = Piece { $piece } is removed. It is no longer in the file.
import-part-typed-pin-goes = Pin { $pin } is removed, with the data entered for it ({ $fields })
import-part-pin-waits = Pin { $pin } is added but is not assigned to a piece. Assign it to a piece in Parts, or remove it.
import-part-piece-named = The pins of { $piece } take their names from the file: { $pins }
import-part-pins-described = Pins { $pins } get their descriptions from the file
import-part-piece-read-as = Piece { $piece } stays as it was created in Parts. In the file it is { $theirs }. Choose that under Function to use it.
import-part-piece-read-pins = Piece { $piece } stays as it was created in Parts. In the file the pins are named { $pins }.
import-part-piece-not-known = Piece { $piece } stays as it was created in Parts. The file does not specify what it is and lists the pins { $pins }.
import-part-kind-stays = The part stays under { $kind }, because its pieces were created in Parts. In the file it is under { $theirs }.
import-part-piece-not-taken = Piece { $theirs } from the file is not used. The pins { $pins } are in piece { $piece }, which stays as it was created in Parts.
import-part-piece-stays-out = Piece { $theirs } from the file is not added. It was removed from this part in Parts. Add it there to restore it.
import-part-pin-stays-out = Pin { $pin } from the file is not added. It was removed from this part in Parts. Add it there to restore it.
import-part-piece-in-use = Piece { $piece } stays unchanged in this project. { $device } has { $what } at pin { $pin }. Remove that first to apply the change.
import-part-pin-in-use = Pin { $pin } stays in this project. { $device } has { $what } at this pin. Remove that first to apply the change.
import-part-document-stays-out = { $file } from the file is not added. It was removed from this part in Parts. Add it there to restore it.
import-part-document-replaced = { $file } changed and replaces the one the part had.
import-eplan-edz-is-zip = the EDZ is a ZIP archive, not a 7-Zip archive
import-eplan-edz-models-ignored =
    { $count ->
        [one] 1 3D model file (.e3d) is ignored. The STEP model of the part is used
       *[other] { $count } 3D model files (.e3d) are ignored. The STEP model of the part is used
    }.
import-eplan-edz-members-ignored =
    { $count ->
        [one] 1 other file in the EDZ is not read
       *[other] { $count } other files in the EDZ are not read
    }
import-eplan-edz-not-read = not read from the EDZ: { $list }
import-eplan-file-holds =
    { $count ->
        [one] { $file } holds 1 part
       *[other] { $file } holds { $count } parts
    }
import-eplan-part-documents =
    { $count ->
        [one] part “{ $part }” brings 1 document
       *[other] part “{ $part }” brings { $count } documents
    }
import-eplan-document-unnamed = { $file } is left out. No part in the EDZ names it.
import-eplan-document-too-large = { $file } is left out. It is { $size }. A document can be { $limit } at most.
import-eplan-documents-not-in-project =
    { $count ->
        [one] 1 document from the file is not added to the copy in this project. Import the file into a library to keep it.
       *[other] { $count } documents from the file are not added to the copy in this project. Import the file into a library to keep them.
    }
import-eplan-length-unit-converted = lengths in “{ $file_unit }” are converted to nanometres
import-eplan-part-pins-limit = part “{ $part }” has more pins than allowed for one part or one file. { $skipped } pins are left out.
import-eplan-part-ident-not-valid = the { $ident } “{ $value }” of part “{ $part }” is not a valid identifier and is left out
import-eplan-part-description-language = “{ $value }” in the description of part “{ $part }” does not consist of a language and a text and is left out
import-eplan-part-length-bad = the { $dimension } “{ $value }” of part “{ $part }” is not a length and is left out
import-eplan-tube-colour = the colour “{ $value }” of the tube “{ $part }” is no colour code of ElektraWatt. Choose a colour on the part.
import-eplan-part-free-property-name = the free property “{ $name }” of part “{ $part }” has no usable name and is left out
import-eplan-part-free-property-twice = the free property “{ $name }” of part “{ $part }” occurs twice. The last value is kept.
import-eplan-part-variants = part “{ $part }” has { $count } variants. The pins are read from the first, the others are kept as text under `eplan.variants`.
import-eplan-part-drilling = part “{ $part }” has { $count } drilling positions. They cannot be imported yet.
import-eplan-part-picture = the picture of part “{ $part }” is not imported. The file holds no PNG or JPEG file by the name the part gives.
import-eplan-level-not-number = the level “{ $level }” of “{ $end }” is not a number. Level 1 is used.
import-eplan-report-column-missing = the column “{ $header }” ({ $report_member }) is not in the table. The values are not imported.
import-eplan-report-column-unmapped = the column “{ $header }” is not mapped. The values are not imported.
import-eplan-not-designation = “{ $value }” is not a designation, row dropped
import-eplan-listed-twice = “{ $value }” is listed twice, kept once
import-eplan-not-strip-and-terminal = “{ $value }” is not a strip and a terminal, row dropped
import-eplan-places-in-properties =
    { $count ->
        [one] 1 designation begins with a place (“=” or “+”). Its tag is without the place. Properties shows the place.
       *[other] { $count } designations begin with a place (“=” or “+”). Their tags are without the place. Properties shows the place.
    }
import-eplan-pen-terminal = “{ $terminal }” comes in as an ordinary terminal. Give its potential the type PEN.
import-eplan-level-folded = “{ $terminal }” level { $level } merged into one multi-level terminal
import-eplan-multi-level-terminal = “{ $terminal }” is one multi-level terminal with the levels { $levels }
import-eplan-connection-end-not-terminal = “{ $from }” to “{ $to }”: one end is not a terminal in this list (connection points of a device require its part). The connection is dropped.
import-eplan-connection-to-itself = “{ $value }” is connected to itself, connection dropped
import-eplan-connection-sides-assumed = the terminal sides are not in the list. Each connection uses the first side of the first terminal and the second side of the other terminal.
import-eplan-findings-capped = { $count } further findings not listed (at most { $limit } per file)

## A table file, as each import of one says it

import-table-rows-above =
    { $count ->
        [one] 1 row above the column names was not read.
       *[other] { $count } rows above the column names were not read.
    }
import-table-error-cell = Row { $row }, column “{ $column }”: the cell contains the error { $error } and is not read.

## Parts from a table

import-catalog-maker-aliased = manufacturer “{ $maker }” mapped to { $name } ({ $key }) through its aliases
import-catalog-maker-new = manufacturer “{ $name }” is not in the master list. It is added as new manufacturer “{ $key }”. Check this entry.
import-catalog-map-column-missing = the mapped column “{ $header }” ({ $member }) is not in the table
import-catalog-column-unmapped = the column “{ $header }” is not mapped. The values are not imported.
import-catalog-rows-beyond-header = { $count } rows have values beyond the last header. These values are not imported.
import-catalog-part-number-split = the part number “{ $number }” contains { $count } parts. They are imported as the candidates { $candidates }. Check them.
import-catalog-row-repeats = row skipped: same manufacturer and part number as line { $line }
import-catalog-cell-no-field = the column “{ $column }” ({ $member }): “{ $value }” is not imported, because parts of this kind do not have this field
import-catalog-cell-same-field = the column “{ $column }” ({ $member }): “{ $value }” is not imported, because the column “{ $other }” fills the same field
import-catalog-cell-tick-by-metre = the column “{ $column }”: “{ $value }” is not imported, because the cable is sold by the metre according to the column “{ $other }”
# A refused row in a report: the reason below in its frame; the window names the row its own way.
import-refusal-row = row rejected: { $why }
import-catalog-reject-no-part-number = no part number
import-catalog-reject-no-manufacturer = no manufacturer
import-catalog-reject-error-cell = column “{ $column }”: the cell contains the error { $error }
import-catalog-reject-maker-ambiguous = the manufacturer “{ $maker }” is ambiguous. It matches { $keys }.
import-catalog-reject-maker-no-letters = the manufacturer “{ $maker }” has no letters or digits
import-catalog-reject-number-no-letters = the part number “{ $number }” has no letters or digits
import-catalog-reject-repeats = same manufacturer and part number as line { $line }, with other content
import-catalog-reject-field-refused = column “{ $column }”: the value is not valid
import-catalog-reject-like-unknown = the part “{ $part }” in the Based on column is not known
import-catalog-reject-like-several = several manufacturers have the part number “{ $part }” from the Based on column: { $makers }
import-catalog-reject-not-his = “{ $number }” is not one of your own parts
import-catalog-reject-same-as-readable = the same as a part that is already available
import-catalog-reject-no-next-version = the stored version “{ $version }” cannot be increased
import-catalog-reject-kind-unknown = column “{ $column }”: unknown kind “{ $kind }”
import-catalog-reject-unit-unknown = column “{ $column }”: unknown order unit “{ $order_unit }” (piece, m, set)
import-catalog-reject-gtin = column “{ $column }”: “{ $value }” is not a GTIN (8, 12, 13 or 14 digits)
import-catalog-reject-tech-unit = column “{ $column }”: “{ $value }”: “{ $symbol }” is not a unit of the format
import-catalog-reject-tech-value = column “{ $column }”: “{ $value }” is not a technical value: { $reason }
import-catalog-reject-two-readings = column “{ $column }”: “{ $value }” can mean { DECIMAL($thousands) } or { DECIMAL($decimal) }. Type the one you mean.
import-catalog-reject-tech-number = column “{ $column }”: the number in “{ $value }” is not valid: { $number_why }
import-catalog-reject-not-ident = column “{ $column }”: “{ $value }” is not an identifier: { $ident_why }
import-catalog-reject-number-not-ident = the part number “{ $number }” is not an identifier: { $ident_why }
import-catalog-reject-maker-not-ident = the manufacturer “{ $maker }” cannot be recorded: { $ident_why }
import-catalog-reject-maker-unrecordable = the manufacturer “{ $maker }” cannot be recorded: { $reason }
import-catalog-reject-value-unparsed = a value cannot be read: { $reason }

## DXF and DWG

import-dxf-unit-chosen = The drawing has no unit. It was read in { $unit }, as chosen.
import-dxf-item-not-number = An item has a coordinate that is not a number and was not imported.
import-dxf-item-out-of-range = An item lies outside the coordinate range of a page and was not imported.
import-dxf-spline-too-large = An item was not imported: the spline has more than { $limit } control points.
import-dxf-block-too-deep = An item was not imported: the block { $block } is nested deeper than { $limit } levels.
import-dxf-layer-hidden =
    { $count ->
        [one] 1 item on the layer { $layer }, which is off or frozen, was not imported.
       *[other] { $count } items on the layer { $layer }, which is off or frozen, were not imported.
    }
import-dxf-shx-substituted = Texts in the SHX font { $font } are drawn in { $family }. The text widths may differ.
import-dxf-entities-unsupported =
    { $count ->
        [one] 1 entity of the type { $entity } was not imported.
       *[other] { $count } entities of the type { $entity } were not imported.
    }
import-dxf-external-file = The external file { $name } was not opened. A frame is drawn in its place.
import-dxf-hatch-pattern =
    { $count ->
        [one] 1 hatch in the pattern { $pattern } was reduced to its outline.
       *[other] { $count } hatches in the pattern { $pattern } were reduced to their outline.
    }
import-dxf-dwg-converted = { $name } was converted to DXF by the ODA File Converter before the import.
import-dxf-block-no-pins = The block { $block } has no connection points. Place them with the connection-point tool.
import-dxf-pins-snapped = Connection points of the block { $block } moved by up to { DECIMAL($moved) } mm onto the connection grid.
import-dxf-pins-snapped-scalable = Connection points of the block { $block } moved by up to { DECIMAL($moved) } mm onto the connection grid. Scaling the drawing by { DECIMAL($factor) } would put their spacing on the grid.

## The refusals of a whole file: `import-refused-<kind>`; the wording around them: `import-refusal-<category>`

import-refusal-malformed-at = malformed input at line { $line }: { $why }
import-refusal-malformed = malformed input: { $why }
import-refusal-unsupported = unsupported input: { $why }
import-refusal-said = { $file }{ $row }{ $line }: { $why }
import-refusal-said-row = , row “{ $row }”
import-refusal-said-line = , line { $line }
import-refusal-unreadable = the file cannot be read: { $why }
import-refusal-file = { $file } was not read because { $why }
import-refusal-unopened = it cannot be opened
import-refusal-alone = { $file } was not read. Import it on its own

import-refused-limit = input exceeds the { $limit_what } limit of { $limit }
import-refused-limit-of = input exceeds the limit for { $limit_what } of { $file }: { $limit }
import-refused-limit-cell = input exceeds the limit for the cell size at line { $line }: { $limit }
import-refused-xml-reader = the XML cannot be read: { $reason }
import-refused-doctype = a DOCTYPE is not accepted
import-refused-not-utf8-at = not UTF-8 at byte { $byte }
import-refused-not-utf8 = the file is not UTF-8
import-refused-parser-thread = cannot start the XML parser thread: { $reason }
import-refused-unknown-entity = an unknown entity “&{ $entity };”
import-refused-input-name-empty = file name is empty
import-refused-input-name-path = not a file name (contains a path separator, ':' or NUL)
import-refused-qet-root-not-definition = root element <{ $root }> is not an element definition <definition type="element">
import-refused-qet-root-not-project = the root element is <{ $root }>, not <project>
import-refused-qet-fndef-duplicate-cps = generated function definition has duplicate connection points
import-refused-qet-symbol-duplicate-cps = generated symbol has duplicate connection points
import-refused-qet-map-cps-count = symbol-map.csv, line { $line }: { $name } has { $terminals } terminals. The row has { $count } connection points.
import-refused-qet-map-cps-fewer = symbol-map.csv, line { $line }: { $name } has { $terminals } terminals and “{ $key }” has { $count } connection points. List them in `cps`.
import-refused-qet-map-cps-duplicate = symbol-map.csv, line { $line }: a symbol connection point is listed twice in the row
import-refused-eplan-archive-method = the archive is encrypted or uses a compression method that is not supported
import-refused-eplan-archive-entry-name = { $name_why }: “{ $name }”
import-refused-eplan-archive-entry-twice = the archive contains the entry “{ $name }” twice
import-refused-eplan-binary-part = a part file is not XML text
import-refused-eplan-archive-damaged = the archive is damaged
import-refused-eplan-no-part-data = the EDZ does not contain *.part.xml part data
import-refused-eplan-unknown-unit = the length unit “{ $unit }” is not known (mm, cm, dm, m, um, in, ft)
import-refused-eplan-nested-part = line { $line }: a part is inside another part. Nested parts are not supported.
import-refused-eplan-member-no-part = { $member } does not contain a part
import-refused-eplan-file-no-part = the file does not contain a part
import-refused-map-column-missing = the mapped column “{ $header }” ({ $member }) is not in the table
import-refused-report-column-missing = the mapped column “{ $header }” ({ $report_member }) is not in the table
import-refused-eplan-fndef-missing = the function definition “{ $key }” is missing
import-refused-map-key-not-name = the map's key is not a name
import-refused-workbook-no-sheet = the workbook has no sheet
import-refused-no-header-row = no header row found in the table
import-refused-dxf-no-unit = the drawing has no unit. Choose one.
import-refused-dxf-no-layout = the drawing has no layout named { $name }
import-refused-dxf-no-section = the file has no DXF section
import-refused-dxf-outline-range = an outline coordinate is outside the range of a part
import-refused-dxf-group-code-not-number = a group code is not a number
import-refused-dxf-ends-after-group-code = the file ends after a group code
import-refused-dxf-unknown-group-code = unknown group code { $code }
import-refused-dxf-value-not-number = the value of group code { $code } is not a number
import-refused-dxf-value-not-integer = the value of group code { $code } is not an integer
import-refused-dxf-binary-ends-in-value = the binary file ends inside a value
import-refused-dxf-binary-ends-in-string = the binary file ends inside a string
import-refused-tables-lineage-only = the CSV bootstrap imports only into its own fixed import lineage
import-refused-tables-file-twice = table file { $file } given twice
import-refused-tables-no-project = project.csv with a project row is required
import-refused-tables-project-mismatch = EW-IMP-002: the import is for project { $context }, but the key “{ $key }” in project.csv belongs to project { $project }. The CSV import creates its own project.
import-refused-tables-project-unusable = the project row of project.csv is unusable (see the report)
import-refused-header-row-empty = the header row is empty
import-refused-table-not-utf8 = the table is not UTF-8 text
import-refused-quote-not-closed = a quoted field is not closed
import-refused-text-after-quote = text after a closing quote: “{ $text }”
import-refused-column-twice = the column “{ $header }” appears more than once
import-refused-map-member-needs-fields = the column for { $member } can only be imported in the window, under Parts
import-refused-workbook-no-sheet-named = the workbook has no sheet named “{ $name }”
import-refused-zip-no-central-directory = not a readable XLSX workbook: no ZIP central directory
import-refused-zip-broken-central-directory = not a readable XLSX workbook: a broken ZIP central directory
import-refused-zip64 = a ZIP64 workbook
import-refused-zip-encrypted = an encrypted workbook
import-refused-zip-entry-name = not a readable XLSX workbook: { $name_why }: “{ $name }”
import-refused-zip-entry-twice = not a readable XLSX workbook: the entry { $name } is listed twice
import-refused-zip-entry-broken = not a readable XLSX workbook: the entry { $name } is broken
import-refused-zip-entry-inflate = not a readable XLSX workbook: the entry { $name } cannot be inflated
import-refused-zip-compression = compression method { $method } of { $name }
import-refused-zip-entry-size = not a readable XLSX workbook: the entry { $name } is { $actual } bytes after unpacking, but { $stated } according to the archive directory
import-refused-zip-entry-not-utf8 = not a readable XLSX workbook: { $name } is not UTF-8
import-refused-xlsx-doctype = not a readable XLSX workbook: a part contains a DOCTYPE, and DTDs are not accepted
import-refused-xlsx-target-leaves = not a readable XLSX workbook: the target { $target } is outside the archive
import-refused-xlsx-shared-index = not a readable XLSX workbook: invalid shared-string index “{ $value }”
import-refused-xlsx-shared-missing = not a readable XLSX workbook: the shared string { $index } does not exist
import-refused-xlsx-no-workbook-part = not a readable XLSX workbook: no workbook part { $part }
import-refused-xlsx-sheet-relationship = not a readable XLSX workbook: the sheet relationship { $rid } is missing
import-refused-xlsx-no-sheet-part = not a readable XLSX workbook: no sheet part { $path }
import-refused-xlsx-row-number = not a readable XLSX workbook: invalid row number “{ $value }”
import-refused-xlsx-cell-reference = not a readable XLSX workbook: invalid cell reference “{ $value }”
import-refused-caex-root = the root element is “{ $root }”, not `CAEXFile`. This is not an AutomationML file.
import-refused-caex-version = the file is CAEX “{ $version }”. Only CAEX 2.15 and 3.0 are supported.
import-refused-caex-no-project = the file does not contain an AR APC project (an element with the role `AutomationProject`)
import-refused-caex-attribute-not-number = the attribute “{ $name }” of “{ $element }” is “{ $value }”, not a whole number
import-refused-file-ends-in-element = the file ends inside an element
import-refused-file-no-element = the file does not contain any element
import-refused-file-many-roots = the file contains more than one root element

import-word-name_why-empty = the archive entry name is empty
import-word-name_why-parent-segment = the archive entry name points outside the archive (“..”)
import-word-name_why-absolute = the archive entry name is an absolute path
import-word-name_why-backslash = the archive entry name contains a backslash
import-word-name_why-colon = the archive entry name contains “:” (a drive path)
import-word-name_why-control = the archive entry name contains NUL or a control character
import-word-name_why-empty-segment = the archive entry name has an empty or “.” segment
import-word-name_why-too-long = the archive entry name is too long
import-word-name_why-directory = the archive entry is a folder, but a file is expected
import-word-name_why-file-and-directory = the archive entry name is both a file and the folder of another entry
import-word-name_why-windows-character = the archive entry name contains a character Windows does not allow in a file name
import-word-name_why-trailing-dot = a part of the archive entry name ends with a dot or a space
import-word-name_why-device-name = a part of the archive entry name is a Windows device name (such as CON or NUL)

import-word-end_reason-terminal-id-not-of-element = terminal id does not belong to the element

import-word-limit_what-input-size = input size
import-word-limit_what-xml-depth = XML depth
import-word-limit_what-xml-node-count = XML node count
import-word-limit_what-xml-attribute-size = XML attribute size
import-word-limit_what-xml-attributes-per-element = XML attributes per element
import-word-limit_what-xml-attribute-count = XML attribute count
import-word-limit_what-xml-attribute-work = XML attribute comparisons
import-word-limit_what-xml-text-node = XML text node size
import-word-limit_what-xml-markup-characters = XML markup characters
import-word-limit_what-terminals-per-definition = terminals per element definition
import-word-limit_what-dxf-string-length = DXF string length
import-word-limit_what-dxf-memory-budget = DXF memory
import-word-limit_what-dxf-line-length = DXF line length
import-word-limit_what-dxf-block-expansion = DXF block expansion (shapes)
import-word-limit_what-table-files = table files
import-word-limit_what-expanded-archive-size = expanded archive size
import-word-limit_what-archive-entry-count = archive entry count
import-word-limit_what-archive-entry-size = archive entry size
import-word-limit_what-archive-entry-expansion-ratio = archive entry expansion ratio
import-word-limit_what-unpacked-workbook-size = unpacked workbook size
import-word-limit_what-shared-string-count = shared string count
import-word-limit_what-shared-strings-size = shared strings size
import-word-limit_what-shared-string-size = shared string size
import-word-limit_what-cell-text-size = cell text size
import-word-limit_what-row-count = row count
import-word-limit_what-column-count = column count
import-word-limit_what-cell-count = cell count
import-word-limit_what-cell-size = cell size
import-word-limit_what-file-size = file size
import-word-limit_what-unpacked-size = unpacked size
import-word-limit_what-parts = parts
import-word-limit_what-input-file-count = input file count
import-word-limit_what-expanded-input-size = expanded input size
import-word-limit_what-archive-size = archive size
import-word-limit_what-collection-size = collection size
import-word-limit_what-collection-files = collection files
import-word-limit_what-symbol-graphics = graphics per symbol
import-word-limit_what-read-graphics = graphics per import
import-word-limit_what-symbols = symbol count

import-refused-dwg-no-converter = DWG files are read with the ODA File Converter, which is not included with ElektraWatt. Install it from the Open Design Alliance. Then enter the path to the program with --converter, or in the window when asked.
import-refused-dwg-failed = The ODA File Converter failed: { $why }.
import-refused-dwg-exited = The ODA File Converter failed with exit code { $code }.
import-refused-dwg-timed-out = The ODA File Converter did not finish within { $seconds } seconds and was stopped.
import-refused-dwg-no-output = The ODA File Converter did not create a DXF file for the drawing.
import-refused-dwg-no-work-folder = The working folder for the DWG conversion could not be created.
import-refused-dwg-output-too-large = The DXF file from the ODA File Converter is larger than the import limit of { $limit }.
import-refused-dwg-cancelled = The conversion was cancelled.

import-refused-importer-panicked = The importer stopped on an internal error while reading { $file }. Nothing was imported.
import-refused-import-contract = The import of { $file } was stopped because { $breach }. Nothing was imported.
import-word-breach-shared-identity = two records have the same identity
import-word-breach-identity-not-from-key = the identity of a record does not match its source key
import-word-breach-other-lineage = a record refers to another import
import-word-breach-out-of-order = the records are out of order

import-refused-pdf-unreadable = the file is not a readable PDF (damaged or encrypted)
import-refused-pdf-too-many-pages = the PDF has { $pages } pages. The maximum is { $max }.
import-refused-pdf-no-page = the PDF has no page { $page }. Number of pages: { $pages }.
import-word-property_set-title-block = title-block
import-word-property_set-folio-property = folio property
import-refused-map-syntax = the column map cannot be read: { $reason }
import-refused-map-unknown-member = “{ $member }” is not a part member (manufacturer, part_number, type_designation, order_number, gtin, description[.<language>], kind, unit, tech_data.<key>, free_props.<key>, like, or a field's path)
import-refused-map-read-only-member = { $member } is not a single value in the data of a part and cannot be mapped to a column
import-refused-map-bad-key = “{ $member }”: the key is not an identifier
import-refused-map-bad-language = “description.{ $language }”: “{ $language }” is not a canonical language tag
import-refused-map-missing = the column map needs a column for { $member }
import-refused-map-empty-header = { $member }: the column header is empty
import-refused-map-mixed-description = `description` and `description.<language>` cannot be mapped together
import-word-ident_why-not-nfc = the text is not in Unicode Normalization Form C
import-word-ident_why-empty = the identifier is empty
import-word-ident_why-surrounding-whitespace = the identifier has leading or trailing white space
import-word-ident_why-control-character = the identifier contains a control character
import-word-ident_why-other = it is not an identifier
import-word-number_why-malformed = it is not a well-formed decimal
import-word-number_why-not-canonical = it is not in canonical form (at most 3 fraction digits, no trailing zeros, no '+', no '-0', no leading zeros)
import-word-number_why-out-of-range = it is out of range
import-word-number_why-other = it is not a valid decimal
import-word-colour_why-count = a colour has one or two codes
import-word-colour_why-company-code-is-iec = a company colour code may not be an IEC 60757 code
import-word-colour_why-other = it is not a valid colour
import-word-image_why-unknown-format = not an SVG, PNG or JPEG file
import-word-image_why-too-large = the file is larger than allowed for an image
import-word-image_why-too-many-nodes = the SVG file has too many elements
import-word-image_why-too-many-pixels = the image has more pixels than can be shown in a drawing. Scale it down and add it again.
import-word-image_why-damaged = the image header is damaged or cut short
import-word-image_why-not-base64 = the picture is not base64 text
import-word-image_why-unsafe-svg = the SVG file contains content that is not allowed
import-refused-source-key-bad = “{ $key }” is not a source key (1 to 64 characters: a-z, 0-9, `-`, `_`, `.`, but not `.` as the first character)
