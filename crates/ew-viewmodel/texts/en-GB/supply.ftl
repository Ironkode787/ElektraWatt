# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in en-GB: supplies, potentials and media. One message per key; `{ $p0 }`, `{ $p1 }`, ... are
# the arguments, always strings. The source language and the fallback of every other.

supply-in-remove = Remove the supply mark
supply-in-location = Comes from (location)
supply-in-device = Device there
supply-in-location-proposal = Supply
supply-place-ok = Place
supply-place-system = What comes in
supply-form-title = What comes in here
supply-names = Names
supply-names-hint = Separate the names with commas: L1, N, PE.
supply-no-names = Type the names first, separated by commas: L1, N, PE.
supply-voltage-phases = Between the phases, such as 400 V AC.
supply-voltage-hint = Such as 230 V AC or 24 V DC.
supply-voltage-untaken = No conductor below takes this voltage. Type it in the conductor's own row.
supply-conductors = Conductors
supply-column-at = Stands at
supply-column-name = Name
supply-column-conductor = Conductor
supply-column-voltage = Voltage
supply-not-placed = not placed
supply-foot-floating = Place puts the marks on the pointer: click where they come in. Esc there comes back to this form.
supply-foot-at = Place puts a mark at each terminal, with its potential, in one step to undo.
supply-foot-change = Apply changes the marks that stand here and their potentials, in one step to undo.
supply-unnamed = Give the conductor at { $p0 } a name, such as L1 or 24V.
toast-supply-left = { $p0 ->
    [one] { $p1 } is not placed: there is no free terminal for it
   *[other] { $p1 } are not placed: there is no free terminal for them
    }.
supply-row-refused = { $p0 }: { $p1 }
supply-notice = No supply reaches { $p0 } yet: its wires take default sizes.
supply-notice-more = { $p0 ->
        [one] No supply reaches { $p1 } and 1 more yet: their wires take default sizes.
       *[other] No supply reaches { $p1 } and { $p0 } more yet: their wires take default sizes.
    }
supply-notice-hide = Hide until the program closes
potential-offer-title = Potential { $p0 }?
potential-offer-title-new = New potential { $p0 }?
potential-offer-role = { $p0 } has the role { $p1 }
potential-offer-coil = { $p0 } returns a coil fed from { $p1 }
potential-offer-title-type = Type { $p0 }?
potential-offer-type = The name { $p0 } says the type; the type gives the wire its colour and cross-section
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
supply-group-leave = Take out of its group
