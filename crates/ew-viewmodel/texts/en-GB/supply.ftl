# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in en-GB: supplies, potentials and media. One message per key; `{ $p0 }`, `{ $p1 }`, ... are
# the arguments, always strings. The source language and the fallback of every other.

supply-in-remove = Remove the supply mark
supply-in-location = Comes from (location)
supply-in-device = Device at that location
supply-varies-new = { $p0 }, new: { $p1 }
supply-in-location-proposal = Supply
supply-place-ok = Place
supply-place-system = Supply system
supply-form-title = Incoming supply
supply-names = Names
supply-names-hint = Separate the names with commas: L1, N, PE.
supply-no-names = Type the names first, separated by commas: L1, N, PE.
supply-voltage-phases = Between the phases, such as 400 V AC.
supply-voltage-hint = Such as 230 V AC or 24 V DC.
supply-voltage-untaken = This voltage does not apply to any conductor below. Enter it in the row of the conductor.
supply-conductors = Conductors
supply-column-at = Placed at
supply-column-name = Name
supply-column-conductor = Conductor
supply-column-voltage = Voltage
supply-not-placed = not placed
supply-foot-floating = After Place, the marks are on the pointer. Click where they come in. Esc returns to this form.
supply-foot-at = Place adds a mark with its potential at each terminal. This is one undo step.
supply-foot-change = Apply changes the marks placed here and their potentials. This is one undo step.
supply-unnamed = Enter a name for the conductor at { $p0 }, such as L1 or 24V.
toast-supply-left = { $p0 ->
    [one] { $p1 } is not placed. There is no free terminal for it
   *[other] { $p1 } are not placed. There is no free terminal for them
    }.
toast-supply-again = { $p0 ->
    [one] { $p1 } already comes in elsewhere and now comes in here too, with its own origin. The potential is unchanged
   *[other] { $p1 } already come in elsewhere and now come in here too, with their own origin. Their potentials are unchanged
    }.
supply-in-elsewhere = { $p1 } already comes in{ $p2 ->
    [none] {""}
   *[other] {" "}at { $p2 }
    }{ $p3 ->
    [none] {""}
   *[other] {" "}on page { $p3 }
    }{ $p4 ->
    [none] {""}
   *[other] , from { $p4 }
    }{ $p0 ->
    [0] {""}
    [one] {" "}and at 1 more place
   *[other] {" "}and at { $p0 } more places
    }. Use Place to add it here as well, with the origin below. The potential does not change.
supply-name-borne = { $p0 ->
    [one] Another potential is already named { $p1 } (at { $p2 }{ $p3 ->
        [none] {""}
       *[other] , page { $p3 }
        }) and is not connected to this place. In the drawing they are two potentials with the same name. If it is one conductor, connect them with an interruption point on each page. If not, enter another name for this one.
   *[other] Other potentials are already named { $p1 } (the first at { $p2 }{ $p3 ->
        [none] {""}
       *[other] , page { $p3 }
        }) and are not connected to these places. In the drawing each name has two potentials. If they are the same conductors, connect them with interruption points on each page. If not, enter other names for these.
    }
supply-row-refused = { $p0 }: { $p1 }
supply-notice = { $p0 } is not connected to a supply yet. The wires get default sizes.
supply-notice-more = { $p0 ->
        [one] { $p1 } and 1 more are not connected to a supply yet. The wires get default sizes.
       *[other] { $p1 } and { $p0 } more are not connected to a supply yet. The wires get default sizes.
    }
supply-notice-hide = Hide until the program closes
potential-offer-title = Potential { $p0 }?
potential-offer-title-new = New potential { $p0 }?
potential-offer-role = { $p0 } has the role { $p1 }
potential-offer-coil = { $p0 } is the return of a coil fed from { $p1 }
potential-offer-title-type = Type { $p0 }?
potential-offer-type = The name { $p0 } indicates the type. The type sets the colour and cross section of the wire.
potential-offer-accept = Accept
potential-offer-decline = Decline
medium-new-title = New medium
medium-preset-compressed-air = Compressed air
medium-preset-vacuum = Vacuum
medium-preset-hydraulic-oil = Hydraulic oil
medium-preset-cooling-water = Cooling water
medium-preset-lubricant = Lubricant
medium-preset-inert-gas = Inert gas (nitrogen)
medium-preset-choice = { $p0 }, { $p1 } bar
fluid-settings-title = Fluid settings
valve-terminal-title = Valve terminal
valve-terminal-draw-here = Draw { $p0 } here
valve-terminal-new = A new valve terminal…
fluid-page-title = Pneumatics
# The same commands on a valve position of a valve terminal (a right click on a position): the valve's words.
valve-plc-module-replace = Replace valve
valve-plc-module-remove = Empty the position
valve-plc-module-draw = Draw valve on a page
valve-plc-module-goto = Go to the valve's page
valve-plc-module-left = Move valve left
valve-plc-module-right = Move valve right
supply-group-join = Group these supply points
supply-group-leave = Remove from the group
