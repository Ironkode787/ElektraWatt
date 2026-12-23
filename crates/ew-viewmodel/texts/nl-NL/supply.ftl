# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in nl-NL: supplies, potentials and media. Every key of the en-GB file of the same name, with
# the same arguments; a message missing here falls back to en-GB. Product and file names, rule IDs, command names, key
# caps, identifiers and units are not translated.

supply-in-remove = Voedingsmarkering verwijderen
supply-in-location = Komt van (locatie)
supply-in-device = Apparaat daar
supply-in-location-proposal = Voeding
supply-place-ok = Plaatsen
supply-place-system = Wat binnenkomt
supply-form-title = Wat hier binnenkomt
supply-names = Namen
supply-names-hint = Scheid de namen met komma's: L1, N, PE.
supply-no-names = Typ eerst de namen, gescheiden door komma's: L1, N, PE.
supply-voltage-phases = Tussen de fasen, zoals 400 V AC.
supply-voltage-hint = Zoals 230 V AC of 24 V DC.
supply-voltage-untaken = Geen geleider hieronder neemt deze spanning over. Typ hem in de rij van de geleider zelf.
supply-conductors = Geleiders
supply-column-at = Staat bij
supply-column-name = Naam
supply-column-conductor = Geleider
supply-column-voltage = Spanning
supply-not-placed = niet geplaatst
supply-foot-floating = Plaatsen zet de markeringen op de aanwijzer: klik waar ze binnenkomen. Esc brengt u daar terug naar dit formulier.
supply-foot-at = Plaatsen zet bij elke klem een markering met haar potentiaal, in één stap ongedaan te maken.
supply-foot-change = Toepassen wijzigt de markeringen die hier staan en hun potentialen, in één stap ongedaan te maken.
supply-unnamed = Geef de geleider bij { $p0 } een naam, zoals L1 of 24V.
toast-supply-left = { $p0 ->
    [one] { $p1 } is niet geplaatst: er is geen vrije klem voor
   *[other] { $p1 } zijn niet geplaatst: er zijn geen vrije klemmen voor
    }.
supply-row-refused = { $p0 }: { $p1 }
supply-notice = Nog geen voeding bereikt { $p0 }: de draden ervan krijgen standaarddoorsneden.
supply-notice-more = { $p0 ->
        [one] Nog geen voeding bereikt { $p1 } en nog 1: de draden ervan krijgen standaarddoorsneden.
       *[other] Nog geen voeding bereikt { $p1 } en nog { $p0 }: de draden ervan krijgen standaarddoorsneden.
    }
supply-notice-hide = Verbergen tot het programma sluit
potential-offer-title = Potentiaal { $p0 }?
potential-offer-title-new = Nieuwe potentiaal { $p0 }?
potential-offer-role = { $p0 } heeft de rol { $p1 }
potential-offer-coil = { $p0 } is de terugleiding van een spoel gevoed uit { $p1 }
potential-offer-title-type = Type { $p0 }?
potential-offer-type = De naam { $p0 } noemt het type; het type geeft de draad zijn kleur en doorsnede
potential-offer-accept = Accepteren
potential-offer-decline = Afwijzen
medium-new-title = Nieuw medium
medium-preset-compressed-air = Perslucht
medium-preset-vacuum = Vacuüm
medium-preset-hydraulic-oil = Hydraulische olie
medium-preset-cooling-water = Koelwater
medium-preset-lubricant = Smeermiddel
medium-preset-inert-gas = Inert gas (stikstof)
medium-preset-choice = { $p0 }, { $p1 } bar
fluid-settings-title = Instellingen fluïdtechniek
valve-terminal-title = Ventieleiland
valve-terminal-draw-here = { $p0 } hier tekenen
valve-terminal-new = Een nieuw ventieleiland…
fluid-page-title = Pneumatiek
# Dezelfde opdrachten op een positie van een ventieleiland (rechtsklik op een positie): de woorden van het ventiel.
valve-plc-module-replace = Ventiel vervangen
valve-plc-module-remove = Positie leegmaken
valve-plc-module-draw = Ventiel op een pagina tekenen
valve-plc-module-goto = Naar de pagina van het ventiel
valve-plc-module-left = Ventiel naar links
valve-plc-module-right = Ventiel naar rechts
supply-group-join = Deze voedingspunten groeperen
supply-group-leave = Uit de groep halen
