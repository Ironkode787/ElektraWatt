# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The words of the domain's kinds in en-GB (architecture §18): the checks, the lists, the commands and the session
# print them through `ew_derive::text`.

## A port's role, as the tube lists print it

port-role-supply = supply
port-role-working = working
port-role-exhaust = exhaust
port-role-pilot = pilot
port-role-pilot-exhaust = pilot exhaust
port-role-external-pilot = external pilot
port-role-consumer = consumer
port-role-sensing = sensing
port-role-other = port

## A line kind, as the tube lists print it

line-kind-working = working
line-kind-pilot = pilot
line-kind-exhaust = exhaust
line-kind-drain = drain
line-kind-flexible = flexible
line-kind-other = line

## A tube by its ends, and a junction as a tube's end

tube-ends = { $p0 } → { $p1 }
tube-end-junction = tee
junction-in = the junction in { $p0 }

## A cylinder sensor's position on its actuator (doc 11 §3.4): in a sentence, and as a row of the window names it

sensor-position-retracted = retracted
sensor-position-extended = extended
sensor-position-intermediate = intermediate { $p0 }
sensor-position-other = position
sensor-position-label-retracted = Retracted
sensor-position-label-extended = Extended
sensor-position-label-intermediate = Intermediate { $p0 }
sensor-position-label-other = Position
# A mounted sensor's automatic function text: the actuator's text, else its tag, and the position ("Clamp 1 retracted").
sensor-function-text = { $p0 } { $p1 }
# The positions a part of a valve terminal drawn over several pages holds, under its tag and part number and in a step's lines.
words-parts-positions = positions { $p0 }–{ $p1 }
words-parts-position = position { $p0 }
# A sensor's input as its Properties rows read it (the actuator list prints the address alone, or sensor-input-none).
sensor-input-wired = { $p0 } ({ $p1 })
sensor-input-plugged = { $p0 } (plugged into { $p1 })
sensor-input-none = not connected
# A sensor wired to terminals that lead to nothing in this project, in its Properties and in the actuator list.
sensor-input-leaves = wired to { $p0 }, from there to no input in this project
sensor-input-to = to { $p0 }
# A valve set spare without a function text of its own (doc 11 §8.4 rule 14).
valve-spare = Spare
# The value of a pressure regulator: the pressure it is set to, as the page and the device list print it.
fluid-value-set = set { $p0 } bar
# What a port takes, by its thread or for a tube, as a sentence about a plug names it.
port-size-thread = port thread { $p0 }
port-size-push-in = a push-in port of { $p0 } mm
port-size-external = external thread { $p0 }
port-size-stem = a stem of { $p0 } mm
port-size-barb = a barb for a tube of { $p0 } mm inside
port-kind-thread = an internal thread
port-kind-external = an external thread
port-kind-push-in = a push-in port
port-kind-stem = a stem
port-kind-barb = a barb
port-kind-unsaid = a port
joint-screwed = { $p0 } is screwed into port { $p1 } of { $p2 }: no tube.
joint-pushed = { $p0 } is pushed into port { $p1 } of { $p2 }: no tube.
both-ends-threads = Port { $p0 } of { $p1 } and port { $p2 } of { $p3 } both have an external thread: neither screws into the other. Turn one round, or choose another part.
both-ends-stems = Port { $p0 } of { $p1 } and port { $p2 } of { $p3 } are both a stem: neither goes into the other. Turn one round, or choose another part.
both-ends-thread-stem = Port { $p0 } of { $p1 } has an external thread and port { $p2 } of { $p3 } is a stem: neither goes into the other. Turn one round, or choose another part.
# How a sensor's signal reaches its input, the actuator list's Connected through: plugged into a socket, through
# terminals (strip and terminals, "-X1041:3,4,5"), or wired without one.
sensor-through-plugged = plugged into { $p0 }
sensor-through-plugged-with = plugged into { $p0 } with { $p1 }
sensor-through-terminals = through { $p0 }
sensor-through-direct = wired directly
sensor-through-lead = by { $p0 } through { $p1 }
sensor-through-lead-direct = by { $p0 }, wired directly

# What a list prints for the part of a pre-assembled cable without one: the device it comes with (doc 08 §7.3).
cable-comes-with = comes with { $p0 }

## A medium the derivation names

medium-kind-pneumatic = Pneumatic
medium-kind-vacuum = Vacuum
medium-kind-hydraulic = Hydraulic
medium-at = { $p0 }, { DECIMAL($p1) } bar
medium-regulated = { $p0 } → { DECIMAL($p1) } bar
medium-vacuum = vacuum (from { $p0 })
medium-exhaust = exhaust
medium-mixed = mixed

## A section divider's title and a section as the PDF's outline names it

divider-title = Section { $p0 } - Page { $p1 } - { $p2 } - { $p3 }
section-title = Section { $p0 } - { $p1 }

## A page's scale after its title in its title block ("Panel layout · Scale 1:10")

title-scale = Scale { $p0 }
title-scaled = { $p0 } · Scale { $p1 }

## A PLC channel, as the fluid findings name it

channel-of-module = channel { $p0 } of { $p1 }
channel-kind-di = DI
channel-kind-do = DO
channel-kind-ai = AI
channel-kind-ao = AO
channel-kind-counter = counter
channel-kind-io-link = IO-Link
channel-kind-supply = supply
channel-kind-multi-function = multi-function
channel-kind-other = other
channel-no-address = no address

## The category of an open item, as the list of open items prints it

open-item-tbd-value = TBD value
open-item-device-without-part = Device without part
open-item-unplaced-device = Unplaced device
open-item-unconnected-cp = Unconnected connection point
open-item-missing-length = Missing length

## A text style's name, as the Text styles page lists it and the symbol editor offers it

text-style-tag-main = Device tag
text-style-data-small = Small text
text-style-cp-small = Pin designation
text-style-pin = Pin text
text-style-xref-device = Cross-reference
text-style-marker = Wire marker
text-style-terminal = Terminal number
text-style-text-normal = Normal text
text-style-field-label = Field label
text-style-box-title = Box title
text-style-cover-table = Cover table
text-style-cover-title = Cover title
text-style-cover-subtitle = Cover subtitle
text-style-section-id = Section number
text-style-section-subtitle = Section subtitle
text-style-imported = Imported text of { $p0 } pt
text-style-imported-bold = Imported bold text of { $p0 } pt
text-style-own = A text style of this project

## A potential type and a circuit class, as the lists print them and the checks name them

potential-type-code = { $p0 }
potential-type-signal = signal
potential-type-undefined = undefined
potential-type-other = other
circuit-class-mains = mains
circuit-class-control = control
circuit-class-analogue = analogue
circuit-class-bus = bus
circuit-class-pe = PE
circuit-class-other = other

# Why a library's PLC profile is no address profile at hand (plc::unreadable_profile).
lib-profile-unreadable = the address profile { $p0 } cannot be read: { $p1 }

# Where a wire's property comes from: as the SQL view's provenance column words it (prop-source-*), and as the
# Properties grid's via chip words it (prop-via-*); a project default reads alike in both.
prop-source-override = override on the wire
prop-source-core = core { $p0 } of { $p1 }
prop-source-cable-core = cable core
prop-source-potential = potential definition
prop-source-colour-profile = colour profile { $p0 }
prop-source-rating = protected by { $p0 }, rated { $p1 } A · { $p2 }
prop-source-rating-return = returns the circuit of { $p0 }, rated { $p1 } A · { $p2 }
prop-source-rating-returns = size of the largest feeder, behind { $p0 }, rated { $p1 } A; it returns several circuits, their sum is not checked · { $p2 }
prop-source-rating-through = size of the largest feeder of the device before it, behind { $p0 }, rated { $p1 } A · { $p2 }
prop-source-size-profile = size profile { $p0 }
prop-source-built-in = built-in default of derivation profile { $p0 }
prop-via-core = from cable { $p0 }, core { $p1 }
prop-via-potential = potential definition { $p0 }
prop-via-colour-profile = potential { $p0 } · colour profile “{ $p1 }”
prop-via-rating = potential { $p0 } · protected by { $p1 }, rated { $p2 } A · { $p3 }
prop-via-rating-return = potential { $p0 } · returns the circuit of { $p1 }, rated { $p2 } A · { $p3 }
prop-via-rating-returns = potential { $p0 } · size of the largest feeder, behind { $p1 }, rated { $p2 } A; it returns several circuits, their sum is not checked · { $p3 }
prop-via-rating-through = potential { $p0 } · size of the largest feeder of the device before it, behind { $p1 }, rated { $p2 } A · { $p3 }
prop-via-size-profile = potential { $p0 } · size profile “{ $p1 }” · class { $p2 }
prop-via-built-in = built-in default: the project has no profile that sets it
prop-via-override = override

## Where a length comes from, as the wire list, the tube list and the cable overview print it

length-source-typed = entered by hand
length-source-cable = cable
length-source-from-part = from part
length-source-missing = missing
length-source-routed = routed
length-source-stale = stale
length-source-site = site
length-source-estimate = estimate

## A wire's way in its cabinet and its length (doc 12 §8, §9)

length-routed = Routed: { $p0 } of way, { $p1 } reserve at each end, rounded up to { $p2 }
length-routed-door = Routed: { $p0 } of way, { $p1 } reserve at each end and a { $p2 } door loop, rounded up to { $p3 }
length-over-front = { $p0 }. It runs over a device's front: the ducts give it no other way.
length-stale = Stale: { $p0 }. Route gives it a new way
length-no-way-yet = No way yet: Route on page { $p0 } gives it one, or type its length here
length-no-way = No way: { $p0 }
length-typed-routed = Entered by hand. Route gives it { $p0 }: clear the length to take it.
length-typed-by-hand = entered by hand
length-with-cable = cut with its cable { $p0 }
length-none = no length: type it here, or the fitter measures the wire
way-moved = { $p0 } moved
way-end-moved = its end moved from { $p0 } to { $p1 }
way-end-moved-to = its end moved to { $p0 }
way-end-moved-from = its end moved from { $p0 }
way-end-changed = its end changed
way-unplaced = { $p0 } is no longer placed
way-duct-changed = { $p0 } changed
way-duct-gone = a duct of its way is gone
no-way-unplaced = { $p0 } is not placed: place it, then route again
no-way-not-mounted = { $p0 } mounts on no surface of its own, so Route has no place to lay a way to: type the length
no-way-no-duct = { $p0 } meets no duct: draw a duct above or below { $p1 }, or type the length
no-way-no-duct-here = { $p0 } meets no duct: draw a duct above or below its device, or type the length
no-way-off-plate = { $p0 } is on { $p1 }: Route lays wires on the plate and into the doors; type the length
no-way-other-plate = { $p0 } is on { $p1 }, not on the plate Route lays wires on; type the length
no-way-two-doors = { $p0 } and { $p1 } are in two doors: Route lays no wire from door to door; type the length
no-way-ducts-apart = the duct at { $p0 } and the one at { $p1 } do not meet: join them with a duct, or type the length
no-way-door-size = { $p0 } gives no size, so Route finds no hinge edge: type the length
no-way-open-end = its end at the interruption point { $p0 } is open: give the point its partner, or type the length
no-way-no-location = its end { $p0 } is on a device without a location: give the device its location, then route again
way-pin-moved = { $p0 } stands elsewhere on its device: its part or its drawing changed
way-over-front = it runs over the front of { $p0 }, while the ducts give it another way
way-duct-or-door = { $p0 } or { $p1 } changed
way-direct = direct
way-door = door
duct-inner-area-part = { $p0 } mm² · the part's inner size
duct-inner-area-share = { $p0 } mm² · 0.85 × { $p1 } × { $p2 }: the part gives no inner size
duct-fill = { $p0 } % where fullest · the limit is { $p1 } %
duct-fill-over = { $p0 } % where fullest · over the limit of { $p1 } %
duct-fill-default = with default diameters (unverified)
duct-fill-without = { $p0 } without a diameter not counted
duct-wires-select = Select them
way-show-on = Show on { $p0 }
way-line = { $p0 }.
way-line-direct = From { $p0 } straight to { $p1 }.
way-line-from = From { $p0 }
way-line-into = into { $p0 }
way-line-along = along it
way-line-along-end = along it to its end
way-line-hinge = across the hinge onto the plate
way-line-hinge-to = across the hinge to { $p0 }
way-line-to = out to { $p0 }
# A way's end that names no pin.
way-end-open = an open end
way-route = Route
placement-ways-hold-one = 1 holds
placement-ways-hold = { $p0 } hold
placement-ways-stale-one = 1 no longer holds
placement-ways-stale = { $p0 } no longer hold
way-site-end-in = its end { $p0 } is in { $p1 }
way-site-end = its end { $p0 } is outside the cabinet
way-site-end-machine = its end { $p0 } is on the machine
place-on-machine = on the machine
place-the-machine = the machine
placement-reaches = { $p0 } mm from the plate
placement-reaches-room = { $p0 } mm from the plate; the closed door is { $p1 } mm away
placement-depth-unknown = depth not known: the closed door is not checked for it

## The rework list: what the fitter does, and what changed

rework-remove-device = Remove device
rework-remove-terminal = Remove terminal
rework-remove-cable = Remove cable
rework-replace-device = Replace device
rework-replace-terminal = Replace terminal
rework-replace-cable = Replace cable
rework-move-device = Move device
rework-move-terminal = Move terminal
rework-unplug = Unplug
rework-change-parts = Change parts
rework-pull = Pull
rework-pull-bus = Pull bus cable
rework-change-core = Change core
rework-pull-tube = Pull tube
rework-replace = Replace
rework-replace-tube = Replace tube
rework-move-end = Move end
rework-move-plug = Move plug
rework-reconnect = Take off and connect again
rework-remake-end = Re-make end
rework-check-length = Check length
rework-remark = Re-mark
rework-relabel = Re-label
rework-mount-device = Mount device
rework-add-terminal = Add terminal
rework-add-cable = Add cable
rework-add = Add
rework-add-bus = Add bus cable
rework-add-tube = Add tube
rework-plug-in = Plug in
rework-make-holes = Make holes
rework-mount = Mount
rework-move = Move
rework-slide = Slide
rework-take-out = Take out
rework-close-hole = Close hole
rework-check-setting = Check setting
rework-change-size = size { $p0 } → { $p1 }
rework-change-colour = colour { $p0 } → { $p1 }
rework-change-wire-part = wire part { $p0 } → { $p1 }
rework-change-end = end { $p0 } → { $p1 }
rework-change-end-stays = end { $p0 } → { $p1 }, the end at { $p2 } stays
rework-change-end-keeps = { $p0 }; { $p1 }
rework-change-end-anew = end { $p0 } → { $p1 }: a new wire is cut, both its ends made and marked anew
rework-change-keeps-both = it keeps its { $p0 } and its marker
rework-change-keeps-made = it keeps its { $p0 }
rework-change-keeps-marker = it keeps its marker
rework-step-mount = Drill and mount
rework-step-pull = Pull, take out and exchange
rework-step-ends = Move and re-make ends
rework-step-add = Add and replace
rework-step-mark = Mark and set
rework-step-numbered = { $p0 }. { $p1 }
rework-step-heading = { $p0 } ({ $p1 })
rework-order = The rows stand in the order a fitter works, step by step: { $p0 }.
rework-not-listed = Not on this list, so see the drawings: { $p0 }. No work in the cabinet: { $p1 }; a wire that only moved on a page or took another route; a new wire number that no marker prints.
rework-not-listed-strip-parts = where an end plate or a partition stands in its strip
rework-not-listed-hinge = the side a door hinges on
rework-not-listed-earth-bond = the earth bond of a rail or a plate
rework-not-listed-no-way = a cable, a tube or a wire that Route has not laid, in a duct that moved or went
rework-not-listed-staying = a tube or a bus cable that stays on a replaced device, which comes off and goes back on
rework-not-listed-plc-address = a PLC address, which the PLC program takes
rework-not-listed-part-named = a wire or a tube whose part has a name now and had none, in the size and colour it had
# A face or a cabinet the release has no layout of
rework-left-out-face = The release has no layout of { $p0 } of { $p1 }: what stands there is compared by its parts and wires alone, so see page { $p2 }.
rework-left-out-face-no-page = The release has no layout of { $p0 } of { $p1 }: what stands there is compared by its parts and wires alone, so see its layout.
rework-left-out-cabinet = The release has no layout of { $p0 }: what stands there is compared by its parts and wires alone, so see its layout pages.
# What the list does not compare, then what is no work for the fitter.
rework-change-part = part { $p0 } → { $p1 }
rework-change-fit = fit { $p0 } × { $p1 }
rework-change-take-off = take off { $p0 } × { $p1 }
rework-change-fit-bridge = fit the bridge { $p0 }
rework-change-fit-bridge-part = fit the bridge { $p0 } ({ $p1 })
rework-change-take-off-bridge = take off the bridge { $p0 }
rework-change-take-off-bridge-part = take off the bridge { $p0 } ({ $p1 })
rework-change-part-lost = take its part { $p0 } off
rework-change-part-new = fit its part { $p0 }
rework-change-location = location { $p0 } → { $p1 }
rework-change-seat = { $p0 } → { $p1 }
rework-seat = on { $p0 }
rework-seat-sensor = on { $p0 }, { $p1 }
rework-seat-position = on { $p0 }, position { $p1 }
rework-seat-slot = in { $p0 }, slot { $p1 }
rework-closure-plug = plug
rework-closure-silencer = silencer
rework-closure-blanked = blanked
rework-closure-other = closed another way
rework-closure-part = { $p0 } { $p1 }
rework-plug-at = { $p0 } at { $p1 }
rework-change-plug = plug { $p0 } → { $p1 }
rework-change-plug-out = plug out of { $p0 }
rework-change-plug-in = plug into { $p0 }
rework-change-core-same = core { $p0 } → { $p1 }
rework-core-of = core { $p0 } of { $p1 }
rework-core-none = a wire of its own
rework-change-bus-plug = plug at { $p0 }: { $p1 } → { $p2 }
rework-change-bus-between = from { $p0 } to { $p1 }
rework-bus-branch = branch
rework-change-plate = plate { $p0 } → { $p1 }
rework-change-tube = tube { $p0 } → { $p1 }
rework-change-fitting = fitting at { $p0 }: { $p1 } → { $p2 }
rework-change-remake = at { $p0 }: { $p1 } → { $p2 }
rework-change-remark = marker at { $p0 }: { $p1 } → { $p2 }
rework-change-relabel = { $p0 } → { $p1 }
rework-change-length = length { $p0 } → { $p1 }
rework-changes-between = { "; " }
# The cabinet: holes, rails and ducts, where a device or a terminal goes, what is set on a device
rework-holes = { $p0 } · { $p1 } mm from its { $p2 } corner
rework-holes-made = { $p0 }: { $p1 }
rework-holes-all = every hole of this face: see page { $p0 } and the hole table
rework-holes-all-no-page = every hole of this face: see its layout and the hole table
rework-holes-not-known = its holes are not known: its part gives none
rework-close = { $p0 } · { $p1 } at X { $p2 }, Y { $p3 } mm from its { $p4 } corner: nothing stands in it any more
rework-carrier-at = { $p0 } · { $p1 } from its { $p2 } corner
rework-carrier-line = centre line at { $p0 } { $p1 } mm, from { $p2 } { $p3 } to { $p4 } mm
rework-carrier-bent = { $p0 } · see its line on page { $p1 }
rework-carrier-bent-no-page = { $p0 } · see its line on the layout
cut-lengths-times = { $p0 } × { $p1 }
cut-lengths-comma = { $p0 }, { $p1 }
cut-lengths-and = { $p0 } and { $p1 }
rework-cut-to = cut to { $p0 } mm
rework-cut-from-to = cut to { $p0 } → { $p1 } mm
rework-parts-of = { $p0 } × { $p1 }
rework-duct-size = duct { $p0 } → { $p1 } mm
rework-with-everything = with everything on it
rework-reconnect-at = at { $p0 }, the wire stays
# The clamp's name in the release, and now
rework-reconnect-from = from { $p0 } to { $p1 }, the wire stays
rework-gland-again = open its gland { $p0 } and close it again on the new cable
rework-goes-over = what stands on it goes over to the new one
rework-slide-further = { $p0 } · { $p1 } mm further from its { $p2 }: { $p3 }
rework-slide-nearer = { $p0 } · { $p1 } mm nearer to its { $p2 }: { $p3 }
rework-slide-item = { $p0 } now from { $p1 } mm
rework-move-rail = { $p0 } · { $p1 } · { $p2 }–{ $p3 } → { $p4 }–{ $p5 } mm from its { $p6 }
rework-move-surface = { $p0 } · X { $p1 }, Y { $p2 } → X { $p3 }, Y { $p4 } mm from its { $p5 } corner{ $p6 }
rework-turn-left = turn it 90° anti-clockwise on its place
rework-turn-half = turn it 180° on its place
rework-turn-right = turn it 90° clockwise on its place
rework-turned-left = turn it 90° anti-clockwise
rework-turned-half = turn it 180°
rework-turned-right = turn it 90° clockwise
rework-place-missing = place missing
rework-piece = { $p0 }: { $p1 }
rework-piece-goes = { $p0 } goes here: { $p1 }
rework-piece-stood = { $p0 } comes off here: { $p1 }
rework-strip-terminal = terminal { $p0 }
rework-strip-terminals = terminals { $p0 } to { $p1 }, { $p2 } in all
rework-part-not-chosen = no part is chosen for it
rework-in = in { $p0 }
rework-in-see-page = in { $p0 }, see page { $p1 }
rework-see-page = see page { $p0 }
rework-on-machine = on the machine
rework-after = after { $p0 }
rework-first-on = first on { $p0 }
rework-setting = { $p0 } { $p1 } → { $p2 }
rework-setting-set-pressure = Set pressure
rework-setting-bus-address = Bus address
rework-setting-bus-address-at = Bus address at { $p0 }
rework-setting-termination = Termination
rework-setting-termination-at = Termination at { $p0 }
rework-setting-on = on
rework-setting-off = off
rework-reason-partner-pulled = its twin ferrule's partner { $p0 } at { $p1 } is pulled
rework-reason-partner-resized = its twin ferrule's partner { $p0 } at { $p1 } changed size
rework-reason-partner-left = its twin ferrule's partner { $p0 } no longer lands on { $p1 }
rework-reason-joined = { $p0 } now lands on { $p1 } as well
rework-reason-site-apart-partner = its twin ferrule's partner { $p0 } at { $p1 } is made on site, this wire in the shop
rework-reason-site-apart-own = this wire is made on site, its twin ferrule's partner { $p0 } at { $p1 } in the shop
rework-reason-clamp-pulled = { $p0 }, which shared a ferrule at { $p1 }, is pulled
rework-reason-clamp-resized = { $p0 }, which shared a ferrule at { $p1 }, changed size
rework-reason-clamp-left = { $p0 }, which shared a ferrule at { $p1 }, no longer lands there
rework-reason-clamp-part = the part at { $p0 } says other things of its clamp
rework-reason-setting = the workshop's { $p0 } changed
workshop-setting-reserve = Reserve per end
workshop-setting-door-loop = Door loop
workshop-setting-cut-to = Cut to
workshop-setting-ferrules = Ferrules
workshop-setting-two-wires = Two wires in one clamp
workshop-setting-stock = Stock
rework-reason-part-shared = its wire part is set on a connection it shares with { $p0 }
rework-reason-part-potential = its potential { $p0 } sets its wire part
rework-reason-part-rules = the project's wiring rules give its wire part
rework-reason-part-cable = its cable { $p0 } gives its wire part
rework-reason-part-stock = the workshop's Stock gives its wire part by its size and colour
rework-reason-device-gone = { $p0 } is removed
rework-reason-size-shared = its size is set on a connection it shares with { $p0 }
rework-reason-colour-shared = its colour is set on a connection it shares with { $p0 }
rework-reason-size-potential = its potential { $p0 } sets its size
rework-reason-colour-potential = its potential { $p0 } sets its colour
rework-reason-size-rules = the project's wiring rules give its size
rework-reason-colour-rules = the project's wiring rules give its colour
rework-reason-size-cable = its cable { $p0 } gives its size
rework-reason-colour-cable = its cable { $p0 } gives its colour
rework-reason-way-gone = its way was laid for the wiring of the release: Route lays it again
rework-reason-laid = Route laid its way
rework-reason-rerouted = Route laid its way again
rework-reason-way-stale = its way no longer holds: { $p0 }
rework-reason-not-in-stock = no wire part of the workshop stock matches { $p0 }, so the lists name no part for it
rework-reason-too-short = it is { $p0 } mm too short to reach { $p1 }: a new wire is cut
rework-reason-cable-too-short = it is { $p0 } mm too short to reach { $p1 }: a new cable is cut
rework-reason-tube-too-short = it is { $p0 } mm too short to reach { $p1 }: a new tube is cut
rework-reason-length-unknown = the new way's length is not known: check that the wire reaches
rework-reason-cable-reach = the new way's length is not known: check that the cable reaches
rework-reason-tube-reach = the new way's length is not known: check that the tube reaches
rework-reason-moved = { $p0 } is moved
rework-reason-replaced = { $p0 } is replaced
rework-reason-hinge = the hinge of { $p0 }
rework-reason-waits = { $p0 } stands there: take it out first, step { $p1 }
rework-reason-still-there = { $p0 } is still there: take it off first
rework-reason-larger-hole-thread = the hole there is larger and cannot take the new thread: do not drill it
rework-reason-larger-hole = the hole there is larger than the new one: do not drill it
rework-reason-not-in-stock-bare = it has neither a size nor a colour, by which the workshop stock gives a wire part, so the lists name no part for it

## An end's treatment, as the wire list's end cell prints it (doc 13 §4.4)

treatment-ferrule = ferrule
treatment-ferrule-size = ferrule { $p0 }
treatment-size-collar = { $p0 }, { $p1 } collar
treatment-collar = { $p0 } collar
treatment-twin = twin { $p0 } · { $p1 }
treatment-twin-alone = twin { $p0 }
treatment-ring-lug = ring lug
treatment-ring-lug-stud = ring lug { $p0 }
treatment-bare = bare
treatment-connector = connector
treatment-unknown = ?

## A colour in words (IEC 60757), for the key of the wire list's codes and a ferrule's collar (doc 13 §3.1, §4.4)

colour-bk = black
colour-bn = brown
colour-rd = red
colour-og = orange
colour-ye = yellow
colour-gn = green
colour-bu = blue
colour-vt = violet
colour-vt-also = purple
colour-gy = grey
colour-wh = white
colour-pk = pink
colour-gd = gold
colour-tq = turquoise
colour-sr = silver
colour-dark = dark { $p0 }
colour-light = light { $p0 }

## The label sets (doc 13 §5.3)

label-set-wire-markers = Wire markers
label-set-terminal-markers = Terminal markers
label-set-strip-markers = Strip markers
label-set-cable-markers = Cable markers
label-set-device-labels = Device labels
label-set-tube-markers = Tube markers
label-set-plates = Plates

## Where a label of a set goes, as Contents says it of a label file (doc 13 §5.3)

label-goes-wire = One at each end of a wire, naming the wire's other end.
label-goes-wire-number = One at each end of a wire, with the wire's number.
label-goes-wire-both = One at each end of a wire, naming the end it sits on, then the other end.
label-goes-wire-potential = One at each end of a wire, with the name of its potential.
label-goes-terminal = One on each terminal, a level of its own on a terminal of several, with its designation.
label-goes-strip = One at each strip's start on its rail, in the end bracket that stands there, with the strip's tag{ $borrowed ->
        [yes] ; it is printed on the terminals' marker, as the workshop stock holds no marker for strips.
       *[no] .
    }
label-goes-strip-no-bracket = One at the start of each strip, with the strip's tag{ $borrowed ->
        [yes] ; it is printed on the terminals' marker.
       *[no] .
    }
label-goes-cable = Two per cable, one at each end of its sheath, with the cable's tag.
label-goes-device = One per device, on the device where its For column says it stands, with its tag.
label-goes-device-beside = Two per device, one on the device and one beside it on the plate, where its For column says it stands, with its tag.
label-goes-tube = One at each end of a tube, naming the tube's other end (its tag where it has one).
label-goes-plate = One under each device in the door, with its function text.

## A strip accessory's kind (07 §2.5): the strip editor's rows and the assembly list's Item

accessory-end-plate = End plate
accessory-end-clamp = End bracket
accessory-partition = Partition plate
accessory-marker = Marker carrier
accessory-cover = Cover
accessory-other = Accessory
accessory-end-plate-plural = End plates
accessory-end-clamp-plural = End brackets
accessory-partition-plural = Partition plates
accessory-marker-plural = Marker carriers
accessory-cover-plural = Covers
accessory-other-plural = Accessories
## An added part of a copy its device uses more than once, by its number (doc 12 §2.3): "EW-GEN-MCB-4 (added part 2)"
word-added-use = { $p0 } (added part { $p1 })
# An added part's own placement in a sentence: its device, then the part ("-102F1's AUX-W").
placement-added = { $p0 }'s { $p1 }
## The surfaces of a cabinet (doc 12 §2.8)

surface-plate = Mounting plate
surface-door = Door
surface-door-left = Left door
surface-door-right = Right door
surface-door-n = Door { $p0 }
surface-left = Left side
surface-right = Right side
surface-top = Top
surface-bottom = Bottom
surface-other = Surface
surface-on-page = { $p0 }, page { $p1 }
surface-in-cabinet = { $p0 } of { $p1 }
surface-of-plate = { $p0 } mounting plate
surface-of-door = { $p0 } door
surface-of-door-left = { $p0 } left door
surface-of-door-right = { $p0 } right door
surface-of-door-n = { $p0 } door { $p1 }
surface-of-left = { $p0 } left side
surface-of-right = { $p0 } right side
surface-of-top = { $p0 } top
surface-of-bottom = { $p0 } bottom
surface-of-other = { $p0 } surface
surface-the-plate = the mounting plate
surface-the-door = the door
surface-the-door-left = the left door
surface-the-door-right = the right door
surface-the-door-n = door { $p0 }
surface-the-left = the left side
surface-the-right = the right side
surface-the-top = the top
surface-the-bottom = the bottom
surface-the-other = a surface
surface-seen-front = seen from the front
surface-seen-outside = seen from outside
surface-seen-left = seen from the left
surface-seen-right = seen from the right
surface-seen-above = seen from above; the door's edge at the bottom
surface-seen-below = seen from below; the door's edge at the top
surface-caption = { $p0 }, { $p1 }
# Parts of a kind as a heading of many names them: the list of Parts, the order list's headings (doc 13 §3.7).
part-kind-device-plural = Devices
part-kind-terminal-plural = Terminals
part-kind-cable-plural = Cables
part-kind-wire-plural = Wires
part-kind-ferrule-plural = Ferrules
part-kind-marker-plural = Markers
part-kind-duct-plural = Ducts
part-kind-rail-plural = Rails
part-kind-busbar-plural = Busbars
part-kind-end-bracket-plural = End brackets
part-kind-enclosure-plural = Enclosures
part-kind-mounting-plate-plural = Mounting plates
part-kind-tube-plural = Tubes
part-kind-accessory-plural = Accessories
part-kind-configured-plural = Configured products
part-kind-gland-plural = Glands
part-kind-other-plural = Other parts
# A part of another kind for a thing its records make one kind (doc 12 §3.1): the part dialog's greyed row and the refusal.
part-kind-only-enclosure = A part of another kind: { $p0 } takes an enclosure only
part-kind-only-mounting-plate = A part of another kind: { $p0 } takes a mounting plate only
part-kind-only-cable = A part of another kind: { $p0 } takes a cable only
part-kind-only-blanking-plate = A part of another kind: { $p0 } is a blanking plate
# The same rule the other way: what lets a part stand at such a thing, under the part the dialog shows. A cable part that
# lists its cores has them counted against the cable's wires.
part-kind-stands-cores = It can stand there. It has room for every wire of { $p0 }.
part-kind-stands-cable = It can stand there. { $p0 } takes a cable, and this is one.
part-kind-stands-enclosure = It can stand there. { $p0 } takes an enclosure, and this is one.
part-kind-stands-mounting-plate = It can stand there. { $p0 } takes a mounting plate, and this is one.
part-kind-stands-blanking-plate = It can stand there. { $p0 } is a blanking plate, and this part can be one.
part-kind-stands-placeholder = It can stand there. Its type is not known yet.
# The things on a face counted by their kind (doc 12-3d §12.6): "4 devices, 3 cable glands".
thing-devices = { $count ->
        [one] 1 device
       *[other] { $n } devices
    }
thing-glands = { $count ->
        [one] 1 cable gland
       *[other] { $n } cable glands
    }
thing-holes = { $count ->
        [one] 1 hole
       *[other] { $n } holes
    }
thing-rails = { $count ->
        [one] 1 rail
       *[other] { $n } rails
    }
thing-ducts = { $count ->
        [one] 1 duct
       *[other] { $n } ducts
    }
corner-bottom-left = Bottom left
corner-bottom-right = Bottom right
corner-top-left = Top left
corner-top-right = Top right
hinge-left = Left
hinge-right = Right
hinge-word = Hinge
door-edge-word = Door's edge
template-file = { $p0 } { $p1 } template
template-edge-left = Left edge of the { $p0 }: lay this edge on it
template-edge-right = Right edge of the { $p0 }: lay this edge on it
template-edge-top = Top edge of the { $p0 }: lay this edge on it
template-edge-bottom = Bottom edge of the { $p0 }: lay this edge on it
template-edge-side-left = Left edge of the { $p0 }, at the cabinet's left as you face its door: lay this edge on it
template-edge-side-right = Right edge of the { $p0 }, at the cabinet's right as you face its door: lay this edge on it
template-edge-back = Back edge of the { $p0 }, away from the door: lay this edge on it
template-edge-door = Door's edge of the { $p0 }: lay this edge on it
template-band-what = { $p0 } · { $p1 } { $p2 } · { $p3 }
template-band-sheet = Sheet { $p0 } of { $p1 }, row { $p2 }, column { $p3 }: { $p4 }–{ $p5 } mm from the { $p6 }, { $p7 }–{ $p8 } mm from the { $p9 }
template-band-datum = Hole table: X and Y from the { $p0 } corner, marked 0
template-band-larger = Drawn across the sheets, with the centre and the corners crossed on each: { $p0 }
template-band-joins-both = Join: lay the dashed edges on the tinted { $p0 } mm of sheet { $p1 } on the left and of sheet { $p2 } below
template-band-joins-left = Join: lay the dashed edge on the tinted { $p0 } mm of sheet { $p1 } on the left
template-band-joins-below = Join: lay the dashed edge on the tinted { $p0 } mm of sheet { $p1 } below
template-band-joined = Join: the sheets beside it lie on its tinted { $p0 } mm
template-bar = 100 mm: print at actual size (100 %) and measure this bar
drill-datum = 0,0: { $p0 } corner of the { $p1 }, { $p2 }
word-edge-left = left edge
word-edge-right = right edge
word-edge-top = top edge
word-edge-bottom = bottom edge

## How a part mounts, and a carrier's label (doc 12 §2.5)

mount-screw = screw-mounted
mount-busbar-adapter = busbar adapter
mount-door-cutout = in a cut-out
mount-on-parent = mounted on its parent
mount-none = not mounted
carrier-rail = Rail { $p0 }
carrier-duct = Duct { $p0 }
carrier-rail-in-sentence = rail { $p0 }
carrier-duct-in-sentence = duct { $p0 }

## Why a hole's size does not read (doc 12 §2.5)

hole-error-no-number = Give the size in millimetres, as 4.5 or 22.
hole-error-not-a-screw = “{ $p0 }” is no screw size: type one of { $p1 }.
hole-error-not-a-cutout = “{ $p0 }” is no round cut-out: type one of { $p1 } mm.
hole-error-not-a-gland = “{ $p0 }” is no gland thread: type one of { $p1 }.
hole-error-not-rect = “{ $p0 }” is no rectangular cut-out: type width × height, then R and the corner radius if it has one, as 92 × 92 R 2.
hole-error-not-positive = A size must be greater than 0 mm.
part-range-order = The fewest positions, { $p0 }, are more than the most, { $p1 }.
part-range-no-count = A range of positions needs the part's count: fill in Positions.
part-range-leaves-out = A range of { $p0 } to { $p1 } positions leaves out the part's { $p2 }: the part's count lies in its range.
part-range-not-divided = A range of positions needs the same outputs on every position: { $p0 } outputs do not divide over { $p1 } positions.
part-range-not-solenoids = A range of positions needs the same outputs on every position: { $p0 } outputs are not the solenoids of { $p1 } positions.
part-range-pin = With { $p0 } positions solenoid { $p1 } needs plug pin { $p2 }: the plug has { $p3 } pins.

## How a hole is made and what it is (doc 13 §9.2)

made-tap = Ø { $p0 }, tap { $p1 }
hole-what-round = Hole Ø { $p0 }
hole-what-fixing = Fixing { $p0 }
hole-what-cutout = Round cut-out { $p0 }
hole-what-gland = Gland { $p0 }
hole-what-rect = Rectangular cut-out { $p0 } × { $p1 }
corner-in-sentence-bottom-left = bottom-left
corner-in-sentence-bottom-right = bottom-right
corner-in-sentence-top-left = top-left
corner-in-sentence-top-right = top-right
hole-table-heading = { $p0 }, page { $p1 }, { $p2 }, centres measured from the { $p3 } corner
hole-table-heading-sized = { $p0 } { $p1 } mm, page { $p2 }, { $p3 }, centres measured from the { $p4 } corner

## Where a device stands (doc 13 §6.1)

rail-start-left = left end
rail-start-right = right end
rail-start-bottom = lower end
rail-start-top = upper end
carrier-on-page = { $p0 } · { $p1 }
place-on-rail = { $p0 } · { $p1 } · { $p2 }–{ $p3 } mm from its { $p4 }
place-on-surface = { $p0 } · X { $p1 }, Y { $p2 } mm from its { $p3 } corner{ $p4 }
place-hole = , in hole { $p0 }
place-holes = , in holes { $p0 }
place-on-parent-at = on { $p0 }, position { $p1 }
place-on-parent = on { $p0 }
place-on-tube = on the tube from { $p0 }
place-in-port = in port { $p0 }
place-on-unknown = on another device, which the project does not name

## A bus station's address as a drawing prints it, its address after the word
bus-node = Node { $p0 }
bus-node-tbd = Node TBD

## An open item's placeholder value and non-device wire marker end prefixes
value-tbd = TBD
marker-end-ext = ext. { $p0 }
marker-end-open = open { $p0 }

# What protects a wire, within a sentence: where it is no device but the supply, by where that comes from.
protector-supply = the supply { $p0 }
protector-supply-unnamed = the supply
