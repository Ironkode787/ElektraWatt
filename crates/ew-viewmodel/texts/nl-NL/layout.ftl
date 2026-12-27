# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in nl-NL: the cabinet layout: racks, arranging, enclosures and stations. Every key of the
# en-GB file of the same name, with the same arguments; a message missing here falls back to en-GB. Product and file
# names, rule IDs, command names, key caps, identifiers and units are not translated.

layout-not-json = geen JSON: { $p0 }
layout-not-object = een werkruimtebestand moet een JSON-object zijn
layout-schema = `$schema` is niet ew.workspace/1
layout-name-missing = `name` ontbreekt
layout-root-missing = `root` ontbreekt
layout-no-page-view = de paginaweergave ontbreekt
layout-too-deep = de indeling is te diep genest
layout-too-many = de indeling heeft te veel knooppunten
layout-pane-twice = het paneel “{ $p0 }” komt twee keer voor
layout-node-object = een knooppunt moet een JSON-object zijn
layout-unknown-member = onbekend veld “{ $p0 }”
layout-pane-name = `pane` moet een naam zijn
layout-unknown-pane = onbekend paneel “{ $p0 }”
layout-tabs-list = `tabs` moet een lijst zijn
layout-tabs-empty = `tabs` is leeg
layout-split-dir = `split` moet horizontal of vertical zijn
layout-children-list = `children` moet een lijst zijn
layout-children-empty = `children` is leeg
layout-child-object = een onderliggend knooppunt moet een JSON-object zijn
layout-share = `share` moet een positief geheel getal zijn
layout-node-missing = `node` ontbreekt
layout-node-kind = een knooppunt moet `pane`, `tabs` of `split` hebben
rack-max-modules = Het maximum is { $p0 } modules.
rack-slot = Slot
rack-module = Module
rack-part = Artikel
rack-free = vrij
rack-blank = blindplaat
rack-empty = leeg
rack-position = Positie { $p0 }
rack-order-code = { $p0 }: { $p1 }
rack-fact-positions = Posities
rack-fact-range = { $p0 } tot { $p1 }
rack-fact-positions-fixed = { $p0 } posities
rack-fact-order-code = Bestelcode { $p0 }
rack-fact-none = geen
rack-fact-field = { $p0 } van { $p1 }
rack-fact-tip = Klik om het te wijzigen
rack-count-range = { $p0 } kan { $p1 } tot { $p2 } posities hebben. Typ een geheel getal binnen dat bereik.
rack-count-one-size = { $p0 } bestaat maar in één maat, met { $p1 } posities.
rack-multipin = Multipin, bedraad via de stekker
rack-draw-plug = Teken de stekker
rack-goto-plug = Ga naar de stekker
rack-todo-plug = De stekker van { $p0 } staat nog niet op een elektrische pagina.
rack-drives = Stuurt
rack-state = Status
rack-state-used = In gebruik
rack-state-spare = Reserve
rack-state-reserved = Gereserveerd
rack-state-not-fitted = Niet geplaatst
rack-blank-plate = Blindplaat
rack-pin-wired = { $p0 } aansluiting { $p1 } ({ $p2 })
rack-pin = { $p0 } aansluiting { $p1 }
rack-fill = Vullen
rack-empty-range = Leegmaken
rack-fill-down = Omlaag vullen
rack-paste = Plakken
rack-choose-one = Kies één positie
rack-choose-position = Zet eerst de cursor op een positie.
rack-range-no-valve = Het bereik bevat geen ventiel.
rack-state-no-valve = Een lege positie of een blindplaat heeft geen status.
rack-fill-down-nothing = Positie { $p0 } bevat geen artikel om omlaag te vullen.
rack-paste-on-position = Plak artikelnummers op een ventielpositie. Zet de cursor op de eerste positie die u wilt vullen.
rack-paste-unknown = { $p0 } is geen artikel in het project of de bibliotheken ervan.
rack-paste-two = Twee artikelen hebben het nummer { $p0 }. Kies er een in de lijst Artikel van de positie.
rack-paste-not-valve = { $p0 } is geen ventiel voor een ventieleiland. Zo'n ventiel moet magneetspoelen hebben en mag geen PLC-gegevens hebben.
rack-paste-past-end = Regel { $p0 } zou op positie { $p1 } komen, maar { $p2 } heeft er maar { $p3 }. Verhoog eerst het aantal posities in de kop.
rack-paste-nothing = Het klembord bevat geen artikelnummer.
rack-paste-lead = { $p0 ->
        [one] 1 positie verandert
       *[other] { $p0 } posities veranderen
    }, { $p1 ->
        [one] 1 regel wordt overgeslagen
       *[other] { $p1 } regels worden overgeslagen
    }
rack-bad-slot = “{ $p0 }” is geen slot. Typ een getal, of een rek en een slot zoals 1.3.
rack-slot-taken = Slot { $p0 } is al bezet door { $p1 }. Kies een vrij slot.
rack-slot-not-free = Slot { $p0 } is geen vrij slot van het station. Kies een vrij slot.
module-safety-title = Veiligheidsgegevens
channel-settings-title = Modus en veiligheid
layout-on-rail = { $p0 } zit op { $p1 } en kan alleen langs een rail { $p2 } schuiven. Sleep het langs { $p1 } of naar een andere rail.
layout-wrong-rail = { $p0 } wordt op een rail { $p2 } gemonteerd en past niet op { $p1 }. Zet het op een rail { $p2 }.
layout-off-rail = { $p0 } wordt op een rail { $p1 } gemonteerd. Zet het op een rail.
layout-wrong-turn = Gebruik { $p0 } om een plaatsing op de plaat te draaien, en { $p1 } om er een op een rail om te keren.
layout-blocked = Geblokkeerd door { $p0 }
layout-one-at-a-time = Er kan maar één apparaat tegelijk worden gedraaid, en er zijn { $p0 } items geselecteerd. Selecteer er één.
layout-way-right = naar rechts
layout-way-left = naar links
layout-way-down = omlaag
layout-way-up = omhoog
layout-moved-things = { $p0 } mm { $p1 } verschoven: { $p2 }.
layout-moved-over-edge = Nu over de rand of in de randmarge: { $p0 }. De controle meldt dit.
layout-drag-readout = dx { $p0 } · dy { $p1 } mm
layout-chip-face = { $p0 } · X { $p1 } · Y { $p2 }
layout-chip-rail = { $p0 } · { $p1 } op { $p2 }
layout-placed = { $p0 ->
        [0] { $p1 } geplaatst { $p2 } · hier is niets meer te plaatsen
        [one] { $p1 } geplaatst { $p2 } · nog 1 te plaatsen
       *[other] { $p1 } geplaatst { $p2 } · nog { $p0 } te plaatsen
    }
layout-place-rail = op { $p0 } bij { $p1 }
layout-place-face = { $p0 ->
        [door] in de deur
        [plate] op de plaat
        [top] op de bovenkant
        [bottom] op de onderkant
       *[other] op de zijwand
    } bij X { $p1 }, Y { $p2 }
layout-card-place = { $p0 } plaatsen
layout-card-from-rail = mm langs { $p0 } vanaf het { $p1 }
layout-card-from = mm vanaf de hoek { $p0 }
layout-measure-unread = Typ een lengte in millimeter, zoals 370
layout-nothing-waits-here = { $p0 ->
        [one] Er is niets te plaatsen op dit vlak. 1 apparaat hoort op een ander vlak. De HUD van de pagina ervan toont welk
       *[other] Er is niets te plaatsen op dit vlak. { $p0 } apparaten horen op een ander vlak. De HUD van hun pagina toont welk
    }.
layout-nothing-waits = Er is niets te plaatsen op { $p0 ->
        [door] deze deur
        [plate] deze plaat
        [left] deze zijwand
        [right] deze zijwand
        [top] deze bovenkant
        [bottom] deze onderkant
       *[other] dit vlak
    }. Elk apparaat van { $p1 } dat hier hoort, is geplaatst.
layout-rail-end = Aan het einde van de rail
layout-no-room = Daar is geen ruimte
layout-typed-moved = { $p0 }: { $p1 } staat op { $p2 } mm.
layout-take-off-plate = Van de plaat halen
layout-take-off-door = Van de deur halen
layout-take-off-left = Van de linkerzijwand halen
layout-take-off-right = Van de rechterzijwand halen
layout-take-off-top = Van de bovenkant halen
layout-take-off-bottom = Van de onderkant halen
layout-taken-off = { $p0 ->
        [one] { $p1 } is eraf gehaald en staat nu in Ongeplaatste apparaten.
       *[other] { $p0 } apparaten zijn eraf gehaald en staan nu in Ongeplaatste apparaten.
    }
layout-live-rail = { $p0 }, { $p1 } op { $p2 } mm, { $p3 }
layout-live-plate = { $p0 }, plaat op { $p1 }, { $p2 } mm
layout-findings = { $p0 ->
        [one] 1 bevinding
       *[other] { $p0 } bevindingen
    }
layout-findings-none = geen bevindingen
layout-mode-free = Vrij
layout-mode-push = Duwen
layout-mode-swap = Wisselen
layout-grid-5 = 5 mm
layout-grid-1 = 1 mm
layout-options-mode = Plaatsingsmodus
layout-options-grid = Rasterstap
draw-start-x = Begin X
draw-start-y = Begin Y
draw-end-x = Eind X
draw-end-y = Eind Y
draw-length-field = Lengte
draw-direction = Richting
draw-dir-horizontal = Horizontaal
draw-dir-vertical = Verticaal
draw-hud-xy = X { $p0 } · Y { $p1 } mm
draw-hud-xy-snap = X { $p0 } · Y { $p1 } mm · { $p2 }
draw-snap-edge = Plaatrand
draw-snap-carrier = Rail/kabelgoot
draw-hud-rail-drawing = L { $p0 } mm · Eind X { $p1 }, Y { $p2 } mm
draw-hud-duct-len = L { $p0 } mm · { $p1 } × { $p2 } mm · Eind X { $p3 }, Y { $p4 } mm
draw-hud-duct-total = L { $p0 } mm (Totaal { $p1 } mm) · { $p2 } × { $p3 } mm · Eind X { $p4 }, Y { $p5 } mm
draw-place-exact = Plaatsen
draw-finish-exact = Voltooien
draw-measure-positive = Typ een lengte boven 0 mm
enclosure-new-title = Kast maken
enclosure-new-ok = Maken
enclosure-new-location = Nieuwe locatie
auto-fill-title = Rail automatisch vullen
auto-fill-ok = Vullen
auto-fill-order-schematic = Schema
auto-fill-order-dt = DT
auto-fill-devices-all = Aangevinkt: de apparaten van de kast waarvan het artikel op een rail gaat. Als een apparaat niet op een rail kan, staat de reden erbij. Een aangevinkt apparaat zonder locatie krijgt de locatie van de kast.
auto-fill-devices-marked = { $p0 ->
        [one] Aangevinkt: het apparaat dat in Ongeplaatste apparaten is gemarkeerd
       *[other] Aangevinkt: de { $p0 } apparaten die in Ongeplaatste apparaten zijn gemarkeerd
    }.
auto-fill-cause-all-placed = Elk apparaat van { $p0 } is al geplaatst.
auto-fill-cause-none = Nog geen apparaat heeft de locatie { $p0 }. Stel deze locatie voor de apparaten in bij Eigenschappen, onder Structuur.
auto-fill-cause-no-rail-part = Er is geen ongeplaatst apparaat met een artikel waarvan bekend is dat het op een rail gaat.
fill-row-not = { $p0 }: { $p1 }
layout-show-item-numbers = Positienummers tonen
enclosure-new-no-part = Er staat geen kastartikel in het project of in een geïnstalleerde bibliotheek. Gebruik Nieuwe kast… in de lijst om er een te maken.
enclosure-draw-here = { $p0 } van { $p1 } op deze pagina tekenen
enclosure-draw-new-page = { $p0 } van { $p1 } op een nieuwe paneellayoutpagina tekenen
enclosure-create-new-page = Maken en op een nieuwe paneellayoutpagina tekenen
enclosure-create-only = Alleen maken
enclosure-change-part = Kast wijzigen…
enclosure-part-card-title = { $p0 } wordt { $p1 }
enclosure-part-kept-from = Alles op elk vlak behoudt de plaats ten opzichte van het nulpunt: { $p0 }.
enclosure-part-kept-datum = Alles op elk vlak behoudt de plaats ten opzichte van de nulpunthoek van dat vlak.
enclosure-on-this-page = De kast wordt op deze pagina getekend, met de montageplaat.
enclosure-not-layout = Deze pagina is geen paneellayoutpagina.
# $p0: the surface the page shows with its cabinet.
enclosure-page-taken = Deze pagina toont al { $p0 }.
enclosure-new-page = De kast wordt getekend op een nieuwe paneellayoutpagina, pagina { $p0 } in sectie { $p1 }. Gebruik Alleen maken om de kast te maken zonder die te tekenen.
enclosure-new-page-front = De kast wordt getekend op een nieuwe paneellayoutpagina, pagina { $p0 }. Gebruik Alleen maken om de kast te maken zonder die te tekenen.
enclosure-has-one = { $p1 } heeft de kast { $p0 } al, artikel { $p2 }. De knop tekent die ongewijzigd.
enclosure-drawn-page = De nieuwe paneellayoutpagina is pagina { $p0 } in sectie { $p1 }.
enclosure-drawn-page-front = De nieuwe paneellayoutpagina is pagina { $p0 }.
enclosure-shown-here = { $p1 } heeft de kast { $p0 } al, en die staat op deze pagina. Kies een andere locatie voor een nieuwe kast, of wijzig deze kast.
enclosure-layout-title = Kastlayout
auto-fill-devices = { $p0 ->
        [one] 1 apparaat
       *[other] { $p0 } apparaten
    }
rack-new-title = Nieuw station
rack-create = Maken
rack-kind = Stationtype
rack-kind-cpu = PLC (CPU)
rack-kind-remote = Decentrale I/O
rack-kind-valve-terminal = Ventieleiland
rack-kind-compact = Compact apparaat
rack-choose-head = Kies het kopartikel van het station
rack-new-part = Nieuw artikel…
rack-plc = De PLC waar dit station bij hoort
rack-new-plc = Nieuwe PLC
rack-gives = Kanalen
rack-function = Functie
rack-addresses = Adressen
rack-new-module = nieuw
rack-no-part-fits = In dit slot is geen moduleartikel toegestaan
rack-addresses-moved = De adressen van de modules zijn met hun slots meegeschoven.
rack-next-overview = De overzichtspagina maken
rack-next-bus = Op een buspagina zetten…
rack-next-fluid = Op een fluïdpagina tekenen…
# Elke kant van een station wordt op een pagina van zijn soort getekend, vanuit zijn eigen regel onder Te doen.
rack-next-electrical = Op een elektrische pagina tekenen…
rack-draw-here = Op pagina { $p0 } tekenen
rack-put-here = Op pagina { $p0 } zetten
rack-draw-new-electrical = Op een nieuwe elektrische pagina tekenen
rack-put-new-bus = Op een nieuwe buspagina zetten
rack-draw-new-fluid = Op een nieuwe fluïdpagina tekenen
rack-todo-electrical-side = De elektrische kant van { $p0 }, met de voeding en uitgangen als apparaatkader, staat nog niet op een elektrische pagina.
# Het kenmerk van een station, of van een kaart, gewijzigd in het stationsoverzicht.
rack-rename-station = Kenmerk { $p0 }: klik om het te wijzigen
rack-rename-module = Het kenmerk van { $p0 } wijzigen
rack-draft-tag = Kenmerk
rack-draft-tag-field = Kenmerk van het nieuwe station
rack-draft-tag-page = volgt uit de pagina waarop het getekend wordt
rack-draft-tag-tip = Klik om een eigen kenmerk in te vullen. Dat wordt vastgezet als het station wordt gemaakt. Als het leeg is, volgt het kenmerk uit de pagina waarop het station wordt getekend.
rack-tag-chip = Kenmerk { $p0 }
rack-rename-tip = Klik om het kenmerk te wijzigen (F2)
rack-rename-field = Kenmerk van { $p0 }
rack-rename-plc = PLC { $p0 }: klik om de naam te wijzigen
rack-rename-plc-tip = Klik om de naam van de PLC te wijzigen
rack-rename-plc-field = Naam van PLC { $p0 }
rack-rename-plc-taken = Een andere PLC in het project heet al { $p0 }. Typ een andere naam, of druk op Esc om deze te houden.
rack-rename-plc-bad = { $p0 } is geen geldige PLC-naam. Typ letters, cijfers en - of _, zonder spaties.
rack-rename-taken = Een ander apparaat heeft al het kenmerk { $p0 }. Typ een ander kenmerk, of druk op Esc om dit te houden.
rack-not-described = Het artikel heeft geen gegevens over de modules. Voeg ze toe zoals ze gebouwd worden.
choose-station-title = Bij welk station hoort { $p0 }?
choose-station-text = De module is getekend op een pagina zonder station. Kies het station waaraan u de module wilt toevoegen. Als u annuleert, blijft de module onder Modules zonder station staan.
choose-station-button = { $p0 }
rack-kind-cpu-tip = Een PLC met een CPU die de bus aanstuurt
rack-kind-remote-tip = Decentraal I/O-station (interfacemodule op een bus)
rack-kind-valve-terminal-tip = Ventieleiland met busknooppunt
rack-kind-compact-tip = Compact apparaat met eigen kanalen
rack-no-head-part = Er staat geen artikel van deze soort in de bibliotheken. Gebruik Nieuw artikel… om er een te maken.
rack-use-device = { $p0 } gebruiken, dat al op de bus staat
rack-bus-page-title = Bus
rack-no-bus-interface = Het artikel van { $p0 } heeft geen businterface en kan niet op een buspagina worden getekend. Kies een artikel met een busknooppunt.
rack-bus-drawn = Elke businterface van { $p0 } staat al op pagina { $p1 }
rack-next-draw-on = Tekenen op pagina { $p0 } { $p1 }
rack-draw-new-page = Nieuwe pagina…
rack-draw-page-title = PLC
rack-card-page-title = PLC { $p0 }
rack-page-choice = { $p0 } { $p1 }
put-station-title = Station op deze pagina zetten
put-station-here = { $p0 } hier zetten
put-station-new = Een nieuw station
put-station-new-module = Een nieuwe module

# A station's view: its rack as a tab beside the page tabs (doc 10 §6).
station-tab-title = { $p0 } · rek
station-tab-title-positions = { $p0 } · posities
station-discard-title = Het nieuwe station sluiten?
station-discard-text = Het station is nog niet gemaakt. Als u het tabblad sluit, gaan het gekozen kopartikel en de modules verloren.
station-discard-close = Sluiten zonder te maken
rack-move-to = Naar pagina { $p0 } { $p1 }
rack-move-to-new-page = Naar een nieuwe pagina
rack-valve-on-slot = Een ventiel hoort op een ventielpositie, niet in een slot
rack-module-on-position = Een module hoort in een slot, niet op een ventielpositie
rack-part-not-in-slot = Niet toegestaan in slot { $p0 }. Het hoort in slot { $p1 }.
rack-part-no-module = { $p0 } is de kop van een station, geen module. In een slot kan alleen een module.
rack-no-free-position = Elke ventielpositie van { $p0 } is gevuld. Maak er eerst een leeg.
rack-full = Elk slot van het station is bezet. Verwijder eerst een module.
rack-takes-no-modules = Dit station kan geen modules hebben, omdat het artikel er geen slots voor heeft
rack-part-no-functions = Dit artikel kan niet worden getekend omdat het geen aansluitingen heeft. Vul in Artikelen onder PLC een Aansluitingspatroon of de voedingsaansluitingen in en sla het op.
rack-todo = Te doen
rack-todo-none = Niets te doen. De slots voldoen aan de regels van het station en elke module is getekend.
rack-todo-create = Gebruik Maken om het station met deze modules te maken. Tot die tijd wordt er niets opgeslagen.
rack-todo-show = Tonen
rack-todo-no-part = { $p0 } heeft geen artikel.
rack-todo-undrawn = Nog niet op een elektrische pagina: { $p0 }. Een kenmerk krijgt een nummer als het op een pagina getekend wordt.
rack-todo-card-rest = Een deel van de kanalen van { $p0 } staat nog niet op een pagina.
rack-card-no-room = Op pagina { $p1 } is geen plaats voor { $p0 }. Open Rek… en gebruik de regel onder Te doen om die op een andere pagina te tekenen.
rack-tag-unnumbered = { $p0 } krijgt een nummer als het op een pagina getekend wordt. Gebruik de regel onder Te doen om het te tekenen.
rack-todo-bus = De buskant van { $p0 }, met de buspoorten, staat nog niet op een buspagina.
rack-todo-fluid = De pneumatische kant van { $p0 }, met de ventielen op hun posities, staat nog niet op een fluïdpagina.
rack-todo-valves = Ventielen van { $p0 } staan niet getekend op hun posities, of de voedingspoorten ontbreken.
rack-todo-overview = Een overzichtspagina toont zijn posities en ventielen.
rack-group-cpu = CPU's
rack-group-interface = Interfacemodules
rack-group-valve-terminal = Ventieleilanden
rack-group-di = Digitale ingangen
rack-group-do = Digitale uitgangen
rack-group-analogue = Analoog
rack-group-other = Overige modules
rack-group-valve = Ventielen
rack-catalogue = Catalogus
rack-catalogue-filter = De catalogus filteren
rack-catalogue-hint = Dubbelklik op een artikel om het in het gekozen slot te zetten, of sleep het naar een slot.
rack-catalogue-heads = Dubbelklik op een artikel om het als kop van het station te gebruiken.
rack-catalogue-empty = Geen artikel uit de bibliotheken past hier. Gebruik Nieuw artikel… om er een te maken.
rack-catalogue-no-hit = Geen artikel past bij het filter.
rack-belongs-to = Hoort bij PLC: { $p0 }
rack-drawn-on = Getekend op
rack-page = Pagina { $p0 }
# Een ventieleiland over meerdere pagina's getekend (doc 11 §3.2): zijn regel met delen en de opties die zijn delen wijzigen.
rack-parts-line = Getekend in { $p0 } delen:
rack-parts-start = Hier een deel beginnen
rack-parts-to-before = Naar het vorige deel
rack-parts-to-next = Naar het volgende deel
rack-parts-to-page = Deel naar pagina
rack-parts-new-page = Een nieuwe pagina na { $p0 }
rack-parts-join = De tekening samenvoegen
rack-no-part = Geen artikel
rack-choose-part = Artikel kiezen…
rack-draw-own-pages = Elke kaart op een eigen pagina tekenen
rack-draw-one-page = Alles op één pagina…
rack-draw-on-page = Op een pagina tekenen…
rack-head-row = Kop
rack-word-cpu = CPU
rack-word-interface = IM
rack-word-valve-terminal = VE
rack-word-valve = Ventiel
rack-word-blank = Blind
rack-free-slot = Vrij slot { $p0 }
rack-free-position = Lege positie { $p0 }
rack-place-slot = Slot { $p0 }, { $p1 }
rack-place-position = Positie { $p0 }, { $p1 }
rack-place-head = Kop, { $p0 }
rack-channels-of = Kanalen van { $p0 }
rack-channels-none = { $p0 } heeft geen kanalen.
rack-channels-select = Kies een module om zijn kanalen te zien.
rack-channels = Kanalen
rack-channel = Kanaal
rack-channel-address = Adres
rack-channel-symbol = Symboolnaam
rack-channel-wired = Bedraad naar
rack-channel-goto = Naar { $p0 }
rack-channel-function = Functietekst
rack-channel-symbol-of = Symboolnaam van { $p0 }
rack-channel-function-of = Functietekst van { $p0 }
rack-channel-edit-tip = Klik om te bewerken. Enter bevestigt, Tab gaat naar het volgende kanaal, Esc annuleert.
rack-channel-function-tip = De functietekst van het apparaat dat op dit kanaal is aangesloten. Klik om te bewerken. Enter bevestigt, Tab gaat naar het volgende kanaal, Esc annuleert.
rack-channel-bad = “{ $p0 }” is hier niet geldig.
rack-put-blank = Blindplaat
rack-draw-on-new-page = Op een nieuwe pagina tekenen
arrange-lead = Schikken en routeren: { $p0 }. { $p1 }. { $p2 }. Er is nog niets veranderd.
arrange-symbols = { $p0 ->
        [one] 1 symbool verschuift
       *[other] { $p0 } symbolen verschuiven
    }
arrange-across = { $p0 }, waarvan { $p1 } over het blad
arrange-wires = { $p0 ->
        [one] 1 draad wordt gerouteerd
       *[other] { $p0 } draden worden gerouteerd
    }
arrange-yours = { $p0 }, waarvan { $p1 } door u getekend
arrange-figures = { $p0 }, { $p1 }, { $p2 }, { $p3 }, { $p4 }
arrange-crossings = { $p0 ->
        [one] 1 kruising
       *[other] { $p0 } kruisingen
    }
arrange-bends = { $p0 ->
        [one] 1 knik
       *[other] { $p0 } knikken
    }
arrange-straight = { $p0 ->
        [one] 1 draad recht
       *[other] { $p0 } draden recht
    }
arrange-through = { $p0 ->
        [one] 1 draad door een tekst
       *[other] { $p0 } draden door een tekst
    }
arrange-faults = { $p0 ->
        [one] 1 fout
       *[other] { $p0 } fouten
    }
arrange-now = Nu: { $p0 }
arrange-then = Daarna: { $p0 }
arrange-heading-parts = Symbolen
arrange-heading-wires = Draden die u zelf tekende
arrange-heading-left = Blijft zoals het is
arrange-right = { $p0 ->
        [one] 1 stap naar rechts
       *[other] { $p0 } stappen naar rechts
    }
arrange-left = { $p0 ->
        [one] 1 stap naar links
       *[other] { $p0 } stappen naar links
    }
arrange-up = { $p0 ->
        [one] 1 stap omhoog
       *[other] { $p0 } stappen omhoog
    }
arrange-down = { $p0 ->
        [one] 1 stap omlaag
       *[other] { $p0 } stappen omlaag
    }
arrange-a-symbol = een symbool zonder kenmerk
arrange-unticked = blijft staan (u hebt het uitgevinkt)
arrange-his = krijgt een nieuwe route
arrange-his-unticked = houdt zijn route (u hebt hem uitgevinkt)
arrange-kept = op zijn plaats gehouden
arrange-place-up = boven zijn aansluiting
arrange-place-down = onder zijn aansluiting
arrange-place-left = links van zijn aansluiting
arrange-place-right = rechts van zijn aansluiting
arrange-in-way-room = er is geen ruimte { $p0 }, dus het symbool blijft staan
arrange-in-way-part = { $p1 } staat op de plaats { $p0 }, dus het symbool blijft staan
arrange-in-way-edge = de plaats { $p0 } ligt buiten het tekengebied, dus het symbool blijft staan
arrange-in-way-text-of = op de plaats { $p0 } zou een draad door een tekst van { $p1 } lopen, dus het symbool blijft staan
arrange-in-way-text = op de plaats { $p0 } zou een draad door een tekst lopen, dus het symbool blijft staan
arrange-in-way-wire = op de plaats { $p0 } zou een draad door een aansluitpunt of langs een andere draad lopen, dus het symbool blijft staan
arrange-in-way-texts = op de plaats { $p0 } zou een tekst over een andere tekst of een symbool vallen, dus het symbool blijft staan
arrange-in-way-crossings = op de plaats { $p0 } zouden de draden meer kruisen dan nu, dus het symbool blijft staan
arrange-in-way-no-gain = de plaats { $p0 } zou de pagina niet beter maken, dus het symbool blijft staan
arrange-beyond = het staat te ver buiten het blad om te schikken, dus het symbool en de draden blijven staan
arrange-hint = Vink een rij uit om dat symbool of die draad te laten zoals het is. De pagina toont dan het nieuwe resultaat, precies zoals Toepassen het tekent.
arrange-hold-b = Houd B ingedrukt om de pagina te zien zoals die nu is.
arrange-moved = { $p0 ->
        [one] 1 symbool verschoven
       *[other] { $p0 } symbolen verschoven
    }
arrange-routed = { $p0 ->
        [one] 1 draad gerouteerd
       *[other] { $p0 } draden gerouteerd
    }
arrange-blocked = Niets te schikken: { $p0 }
arrange-blocked-more = { $p0 ->
        [one] En nog 1. Wijs hier aan, of zie Notificaties
       *[other] En nog { $p0 }. Wijs hier aan, of zie Notificaties
    }.
arrange-blocked-symbol = { $p0 }: { $p1 }.
arrange-blocked-unrouted = { $p0 } heeft geen route en is als gestreepte lijn getekend.
arrange-held-order = De strook bij { $p0 } blijft ongewijzigd. De klemmen zijn in een andere volgorde op de kaart aangesloten dan op de strook.
arrange-held-room = De strook bij { $p0 } blijft ongewijzigd. Tussen de kanalen van de kaart is te weinig ruimte voor de klemmen.
arrange-held-part = De strook bij { $p0 } blijft ongewijzigd. { $p1 } staat in de weg.
arrange-held-sheet = De strook bij { $p0 } blijft ongewijzigd. Als de strook wordt geopend, komt die buiten het tekengebied.
arrange-held-worse = De strook bij { $p0 } blijft ongewijzigd. Als de strook in de eigen volgorde wordt geopend, kruisen de draden meer dan nu. Controleer de klemmen die buiten die volgorde zijn aangesloten.
arrange-blocked-faults = { $p0 ->
        [one] 1 fout blijft op de pagina en wordt gemeld door Project controleren
       *[other] { $p0 } fouten blijven op de pagina en worden gemeld door Project controleren
    }.

# Surface… (doc 12 §3.8)
surface-chooser-title = Welk vlak?
feature-form-title = Een gat toevoegen
feature-form-title-of = Een gat toevoegen aan { $p0 }
feature-form-add = Toevoegen
feature-form-kind = Soort
feature-form-size = Grootte
feature-form-purpose = Voor
feature-form-xy = Vul X en Y van het midden van het gat in, in millimeters gemeten vanaf de nulpunthoek van het vlak.
feature-form-size-missing = Vul de grootte van het gat in: een diameter voor een gat, M3 tot M8 voor een bevestiging, 16, 22 of 30 voor een ronde uitsparing, M12 tot M63 voor een wartel, breedte × hoogte voor een rechthoekige uitsparing.
reason-no-glands = Deze kast heeft geen kabelwartels om te plaatsen.
reason-glands-wrong-surface = Kabelwartels kunnen alleen op een wand-, boven- of ondervlak van een kast worden geplaatst.
reason-glands-no-cables = Het project bevat nog geen kabels.
reason-glands-no-diameter = { $p0 ->
        [one] 1 kabel die deze kast verlaat heeft geen buitendiameter op zijn artikel.
       *[other] { $p0 } kabels die deze kast verlaten hebben geen buitendiameter op hun artikel.
    }
reason-glands-none-seals = { $p0 ->
        [one] 1 kabel die deze kast verlaat heeft een buitendiameter ({ $p1 } mm) waarvoor geen wartel in de werkplaatsvoorraad past.
       *[other] { $p0 } kabels die deze kast verlaten hebben een buitendiameter waarvoor geen wartel in de werkplaatsvoorraad past.
    }
reason-glands-location-mismatch = Geen kabel verlaat deze kast. Elke kabel heeft beide einden in één locatie, of heeft een einde dat niet is aangesloten of op een apparaat zonder locatie zit. Stel de locatie in van de apparaten buiten de kast.
reason-glands-all-located = Geen kabel verlaat deze kast. Elke kabel heeft beide einden in één locatie, of heeft een einde dat niet is aangesloten. Stel voor de apparaten buiten de kast een andere locatie in, bij Locatie in Eigenschappen.
reason-glands-pre-assembled = De kabels die { $p0 } verlaten zijn voorgemonteerd en hebben geen wartel nodig. Als een kabel er toch een nodig heeft, kies die dan bij Wartel in de eigenschappen van de kabel.
reason-glands-already-placed = Alle kabelwartels van deze kast zijn al geplaatst.
gland-note-new-gland = Nieuwe kabelwartel…
surface-chooser-title-of = Welk vlak van { $p0 }?
surface-chooser-text = Een vlak wordt op een eigen pagina getekend, gezien vanaf de kant waar eraan gewerkt wordt.
surface-chooser-field = Vlak
surface-chooser-size = Afmetingen
surface-chooser-page-head = Pagina
surface-chooser-new-page = Tekenen op een nieuwe pagina
surface-chooser-go = Naar pagina { $p0 }
surface-chooser-hinged = scharnier { $p0 }
surface-chooser-page = pagina { $p0 }
surface-chooser-new = nieuwe pagina
surface-chooser-line = Het vlak wordt op een passende schaal getekend op een nieuwe pagina na de pagina van de montageplaat, met een legendapagina.
surface-chooser-shown = Het staat op pagina { $p0 }.
toast-surface-drawn = { $p0 } is getekend op pagina { $p1 }, met zijn legendapagina.
canvas-surface-entry = Vlak: { $p0 }
reason-surface-no-plate-page = De montageplaat van de kast staat nog niet op een pagina. Teken die eerst met Kast….
error-no-surface = De kast heeft geen vlak “{ $p0 }”.
layout-cutout = { $p0 } komt in een uitsparing van een deur of een wand. Plaats het op de pagina van de deur.
layout-open-door = Deur openen
reason-layout-cutout = Het artikel komt in een uitsparing van een deur of een wand.
hud-layout-door = Deur
# De pagina van een deur waar de controle van de gesloten deur niet kan oordelen of de deur sluit (doc 12 §7).
hud-door-no-room = De gesloten deur van { $p0 } wordt niet gecontroleerd. De kast is ingesteld zonder diepte tussen de plaat en de deur
# Hetzelfde, waar ook het artikel van de kast zo'n diepte niet geeft: beide stappen, in hun volgorde.
hud-door-no-room-part = De gesloten deur van { $p0 } wordt niet gecontroleerd. De kast en het artikel hebben geen diepte tussen de plaat en de deur. Vul die diepte in bij het artikel en kies dan Kast wijzigen…
hud-door-unjudged = { $p0 ->
        [one] De gesloten deur wordt niet gecontroleerd voor 1 apparaat zonder diepte: { $p1 }
       *[other] De gesloten deur wordt niet gecontroleerd voor { $p0 } apparaten zonder diepte, zoals { $p1 }
    }
hud-layout-cutout = { $p0 ->
        [one] 1 apparaat komt in een uitsparing
       *[other] { $p0 } apparaten komen in een uitsparing
    }
hud-layout-bottom = Onderkant
hud-layout-glands = { $p0 ->
        [one] 1 wartel te plaatsen
       *[other] { $p0 } wartels te plaatsen
    }
drilling-title = Boortekeningen exporteren
drilling-export = Exporteren
drilling-template = Boormal om op ware grootte te printen (PDF)
drilling-dxf = DXF voor een machine
drilling-paper = Papier
drilling-dir = Map
drilling-surfaces = Vlakken met gaten
drilling-surface = Vlak
drilling-tick = Exporteren
drilling-row = { $p0 } · pagina { $p1 } · { $p2 } · { $p3 } · { $p4 }
drilling-written-both = een boormal en een DXF
drilling-written-template = een boormal
drilling-written-dxf = een DXF
drilling-written-each = elk van { $p0 }
drilling-holes = { $p0 ->
        [one] 1 gat
       *[other] { $p0 } gaten
    }
drilling-sheets = { $p0 ->
        [one] 1 blad
       *[other] { $p0 } bladen
    }
drilling-nothing = Kies de boormal, de DXF of allebei.
drilling-none-ticked = Vink ten minste één vlak aan.
reason-no-holes = Geen vlak van dit project heeft al gaten.
choice-a4 = A4
choice-a3 = A3
canvas-keep-as-hole = Als gat houden
canvas-move-to-location = Naar locatie verplaatsen…
reason-unknown-surface = Er bestaat geen vlak met die naam in dit project.

# De titel van een legendapagina, die het blok in elke geleverde taal bewaart (doc 12 §5.4): `{layout}` drukt het
# folio van de layoutpagina af, zodat een hernummerde layout zijn legenda hernoemt.
layout-legend-title = Legenda bij layout { "{" }layout{ "}" }
