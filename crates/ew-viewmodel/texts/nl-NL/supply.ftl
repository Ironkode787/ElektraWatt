# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in nl-NL: supplies, potentials and media. Every key of the en-GB file of the same name, with
# the same arguments; a message missing here falls back to en-GB. Product and file names, rule IDs, command names, key
# caps, identifiers and units are not translated.

supply-in-remove = Voedingsmarkering verwijderen
supply-in-location = Komt van (locatie)
supply-in-device = Apparaat op die locatie
supply-varies-new = { $p0 }, nieuw: { $p1 }
supply-in-location-proposal = Voeding
supply-place-ok = Plaatsen
supply-place-system = Voedingssysteem
supply-form-title = Binnenkomende voeding
supply-names = Namen
supply-names-hint = Scheid de namen met komma's: L1, N, PE.
supply-no-names = Typ eerst de namen, gescheiden door komma's: L1, N, PE.
supply-voltage-phases = Tussen de fasen, zoals 400 V AC.
supply-voltage-hint = Zoals 230 V AC of 24 V DC.
supply-voltage-untaken = Deze spanning geldt voor geen van de geleiders hieronder. Vul de spanning in de rij van de geleider in.
supply-conductors = Geleiders
supply-column-at = Geplaatst bij
supply-column-name = Naam
supply-column-conductor = Geleider
supply-column-voltage = Spanning
supply-not-placed = niet geplaatst
supply-foot-floating = Na Plaatsen hangen de markeringen aan de aanwijzer. Klik waar ze binnenkomen. Met Esc keert u terug naar dit formulier.
supply-foot-at = Plaatsen zet bij elke klem een markering met de potentiaal. Dit is één stap in Ongedaan maken.
supply-foot-change = Toepassen wijzigt de markeringen die hier staan en hun potentialen. Dit is één stap in Ongedaan maken.
supply-unnamed = Voer een naam in voor de geleider bij { $p0 }, zoals L1 of 24V.
toast-supply-left = { $p0 ->
    [one] { $p1 } is niet geplaatst. Er is geen vrije klem voor
   *[other] { $p1 } zijn niet geplaatst. Er zijn geen vrije klemmen voor
    }.
toast-supply-again = { $p0 ->
    [one] { $p1 } komt elders al binnen en komt nu ook hier binnen, met een eigen herkomst. De potentiaal is niet gewijzigd
   *[other] { $p1 } komen elders al binnen en komen nu ook hier binnen, met een eigen herkomst. De potentialen zijn niet gewijzigd
    }.
supply-in-elsewhere = { $p1 } komt al binnen{ $p2 ->
    [none] {""}
   *[other] {" "}bij { $p2 }
    }{ $p3 ->
    [none] {""}
   *[other] {" "}op pagina { $p3 }
    }{ $p4 ->
    [none] {""}
   *[other] , uit { $p4 }
    }{ $p0 ->
    [0] {""}
    [one] {" "}en op nog 1 plek
   *[other] {" "}en op nog { $p0 } plekken
    }. Gebruik Plaatsen om die ook hier te laten binnenkomen, met de herkomst hieronder. De potentiaal verandert niet.
supply-name-borne = { $p0 ->
    [one] Een andere potentiaal heet al { $p1 } (bij { $p2 }{ $p3 ->
        [none] {""}
       *[other] , pagina { $p3 }
        }) en is niet met deze plek verbonden. In de tekening zijn het twee potentialen met dezelfde naam. Is het één geleider, verbind ze dan met een onderbrekingspunt op elke pagina. Zo niet, geef deze dan een andere naam.
   *[other] Andere potentialen heten al { $p1 } (de eerste bij { $p2 }{ $p3 ->
        [none] {""}
       *[other] , pagina { $p3 }
        }) en zijn niet met deze plekken verbonden. In de tekening heeft elke naam twee potentialen. Zijn het dezelfde geleiders, verbind ze dan met onderbrekingspunten op elke pagina. Zo niet, geef deze dan andere namen.
    }
supply-row-refused = { $p0 }: { $p1 }
supply-notice = { $p0 } is nog niet op een voeding aangesloten. De draden krijgen standaarddoorsneden.
supply-notice-more = { $p0 ->
        [one] { $p1 } en nog 1 zijn nog niet op een voeding aangesloten. De draden krijgen standaarddoorsneden.
       *[other] { $p1 } en nog { $p0 } zijn nog niet op een voeding aangesloten. De draden krijgen standaarddoorsneden.
    }
supply-notice-hide = Verbergen tot het programma sluit
potential-offer-title = Potentiaal { $p0 }?
potential-offer-title-new = Nieuwe potentiaal { $p0 }?
potential-offer-role = { $p0 } heeft de rol { $p1 }
potential-offer-coil = { $p0 } is de terugleiding van een spoel gevoed uit { $p1 }
potential-offer-title-type = Type { $p0 }?
potential-offer-type = De naam { $p0 } geeft het type aan. Het type bepaalt de kleur en doorsnede van de draad.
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
