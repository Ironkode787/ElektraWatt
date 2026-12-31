# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The words of the domain's kinds in nl-NL (architecture §18).

## A port's role, as the tube lists print it

port-role-supply = voeding
port-role-working = werkpoort
port-role-exhaust = ontluchting
port-role-pilot = stuurpoort
port-role-pilot-exhaust = stuurontluchting
port-role-external-pilot = externe stuurlucht
port-role-consumer = verbruiker
port-role-sensing = meetpoort
port-role-other = poort

## A line kind, as the tube lists print it

line-kind-working = werkleiding
line-kind-pilot = stuurleiding
line-kind-exhaust = ontluchtingsleiding
line-kind-drain = lekleiding
line-kind-flexible = flexibele leiding
line-kind-other = leiding

## A tube by its ends, and a junction as a tube's end

tube-ends = { $p0 } → { $p1 }
tube-end-junction = T-stuk
junction-in = de aftakking in { $p0 }

## A cylinder sensor's position on its actuator (doc 11 §3.4): in a sentence, and as a row of the window names it

sensor-position-retracted = ingetrokken
sensor-position-extended = uitgeschoven
sensor-position-intermediate = tussenstand { $p0 }
sensor-position-other = stand
sensor-position-label-retracted = Ingetrokken
sensor-position-label-extended = Uitgeschoven
sensor-position-label-intermediate = Tussenstand { $p0 }
sensor-position-label-other = Stand
# A mounted sensor's automatic function text: the actuator's text, else its tag, and the position ("Clamp 1 retracted").
sensor-function-text = { $p0 } { $p1 }
# The positions a part of a valve terminal drawn over several pages holds, under its tag and part number and in a step's lines.
words-parts-positions = posities { $p0 }–{ $p1 }
words-parts-position = positie { $p0 }
# A sensor's input as its Properties rows read it (the actuator list prints the address alone, or sensor-input-none).
sensor-input-wired = { $p0 } ({ $p1 })
sensor-input-plugged = { $p0 } (ingestoken in { $p1 })
sensor-input-none = niet aangesloten
# A sensor wired to terminals that lead to nothing in this project, in its Properties and in the actuator list.
sensor-input-leaves = bedraad naar { $p0 }, maar niet aangesloten op een ingang in dit project
sensor-input-to = naar { $p0 }
# A valve set spare without a function text of its own (doc 11 §8.4 rule 14).
valve-spare = Reserve
# The value of a pressure regulator: the pressure it is set to, as the page and the device list print it.
fluid-value-set = ingesteld { $p0 } bar
# What a port takes, by its thread or for a tube, as a sentence about a plug names it.
port-size-thread = schroefdraad { $p0 }
port-size-push-in = een insteek voor een slang van { $p0 } mm
port-size-external = een buitendraad { $p0 }
port-size-stem = een steeknippel van { $p0 } mm
port-size-barb = een slangpilaar voor een slang van { $p0 } mm binnen
port-kind-thread = een binnendraad
port-kind-external = een buitendraad
port-kind-push-in = een insteek voor een slang
port-kind-stem = een steeknippel
port-kind-barb = een slangpilaar
port-kind-unsaid = een poort
joint-screwed = { $p0 } is zonder slang in poort { $p1 } van { $p2 } geschroefd.
joint-pushed = { $p0 } is zonder slang in poort { $p1 } van { $p2 } gestoken.
both-ends-threads = Poort { $p0 } van { $p1 } en poort { $p2 } van { $p3 } hebben allebei een buitendraad en kunnen niet in elkaar worden geschroefd. Draai er een om of kies een ander artikel.
both-ends-stems = Poort { $p0 } van { $p1 } en poort { $p2 } van { $p3 } zijn allebei een steeknippel en passen niet in elkaar. Draai er een om of kies een ander artikel.
both-ends-thread-stem = Poort { $p0 } van { $p1 } heeft een buitendraad en poort { $p2 } van { $p3 } is een steeknippel. Ze passen niet in elkaar. Draai er een om of kies een ander artikel.
# How a sensor's signal reaches its input, the actuator list's Connected through: plugged into a socket, through
# terminals (strip and terminals, "-X1041:3,4,5"), or wired without one.
sensor-through-plugged = ingestoken in { $p0 }
sensor-through-plugged-with = ingestoken in { $p0 } met { $p1 }
sensor-through-terminals = via { $p0 }
sensor-through-direct = rechtstreeks bedraad
sensor-through-lead = met { $p0 } via { $p1 }
sensor-through-lead-direct = met { $p0 }, rechtstreeks bedraad

# What a list prints for the part of a pre-assembled cable without one: the device it comes with (doc 08 §7.3).
cable-comes-with = hoort bij { $p0 }

## A section divider's title and a section as the PDF's outline names it

divider-title = Sectie { $p0 } - Pagina { $p1 } - { $p2 } - { $p3 }
section-title = Sectie { $p0 } - { $p1 }

## A medium the derivation names

medium-kind-pneumatic = Pneumatisch
medium-kind-vacuum = Vacuüm
medium-kind-hydraulic = Hydraulisch
medium-at = { $p0 }, { DECIMAL($p1) } bar
medium-regulated = { $p0 } → { DECIMAL($p1) } bar
medium-vacuum = vacuüm (uit { $p0 })
medium-mixed = gemengd
title-scale = Schaal { $p0 }
title-scaled = { $p0 } · Schaal { $p1 }
medium-exhaust = ontluchting

## A PLC channel, as the fluid findings name it

channel-kind-di = DI
channel-kind-do = DO
channel-kind-ai = AI
channel-kind-ao = AO
channel-kind-counter = teller
channel-kind-io-link = IO-Link
channel-kind-supply = voeding
channel-kind-multi-function = multifunctie
channel-kind-other = overig
channel-of-module = kanaal { $p0 } van { $p1 }
channel-no-address = geen adres

## The category of an open item, as the list of open items prints it

open-item-tbd-value = Waarde n.t.b.
open-item-device-without-part = Apparaat zonder artikel
open-item-unplaced-device = Niet geplaatst apparaat
open-item-unconnected-cp = Niet aangesloten aansluitpunt
open-item-missing-length = Lengte ontbreekt

## A text style's name, as the Text styles page lists it and the symbol editor offers it

text-style-tag-main = Apparaatkenmerk
text-style-data-small = Kleine tekst
text-style-cp-small = Aansluitaanduiding
text-style-pin = Pentekst
text-style-xref-device = Kruisverwijzing
text-style-marker = Draadmerker
text-style-terminal = Klemnummer
text-style-titleblock-notice = Titelblokmededeling
text-style-text-normal = Normale tekst
text-style-field-label = Veldlabel
text-style-box-title = Tabeltitel
text-style-cover-table = Tabel voorblad
text-style-cover-title = Titel voorblad
text-style-cover-subtitle = Ondertitel voorblad
text-style-section-id = Sectienummer
text-style-section-subtitle = Ondertitel sectie
text-style-imported = Geïmporteerde tekst van { $p0 } pt
text-style-imported-bold = Geïmporteerde vette tekst van { $p0 } pt
text-style-own = Een tekststijl van dit project

## A potential type and a circuit class, as the lists print them and the checks name them

potential-type-code = { $p0 }
potential-type-signal = signaal
potential-type-undefined = onbepaald
potential-type-other = overig
circuit-class-mains = net
circuit-class-control = sturing
circuit-class-analogue = analoog
circuit-class-bus = bus
circuit-class-pe = PE
circuit-class-other = overig

# Why a library's PLC profile is no address profile at hand (plc::unreadable_profile).
lib-profile-unreadable = het adresprofiel { $p0 } kan niet worden gelezen: { $p1 }

# Where a wire's property comes from: as the SQL view's provenance column words it (prop-source-*), and as the
# Properties grid's via chip words it (prop-via-*); a project default reads alike in both.
prop-source-override = overschreven op de draad
prop-source-core = ader { $p0 } van { $p1 }
prop-source-cable-core = kabelader
prop-source-potential = potentiaaldefinitie
prop-source-colour-profile = kleurprofiel { $p0 }
prop-source-rating = beveiligd door { $p0 }, { $p1 } A · { $p2 }
prop-source-rating-return = retour van de stroomkring van { $p0 }, { $p1 } A · { $p2 }
prop-source-rating-returns = maat van de grootste voeding, achter { $p0 }, { $p1 } A · retour van meerdere stroomkringen, som niet gecontroleerd · { $p2 }
prop-source-rating-through = maat van de grootste voeding van het apparaat ervoor, achter { $p0 }, { $p1 } A · { $p2 }
prop-source-size-profile = doorsnedeprofiel { $p0 }
prop-source-built-in = ingebouwde standaard van afleidingsprofiel { $p0 }
prop-via-core = van kabel { $p0 }, ader { $p1 }
prop-via-potential = potentiaaldefinitie { $p0 }
prop-via-colour-profile = potentiaal { $p0 } · kleurprofiel “{ $p1 }”
prop-via-rating = potentiaal { $p0 } · beveiligd door { $p1 }, { $p2 } A · { $p3 }
prop-via-rating-return = potentiaal { $p0 } · retour van de stroomkring van { $p1 }, { $p2 } A · { $p3 }
prop-via-rating-returns = potentiaal { $p0 } · maat van de grootste voeding, achter { $p1 }, { $p2 } A · retour van meerdere stroomkringen, som niet gecontroleerd · { $p3 }
prop-via-rating-through = potentiaal { $p0 } · maat van de grootste voeding van het apparaat ervoor, achter { $p1 }, { $p2 } A · { $p3 }
prop-via-size-profile = potentiaal { $p0 } · doorsnedeprofiel “{ $p1 }” · klasse { $p2 }
prop-via-built-in = ingebouwde standaard, niet ingesteld door een profiel in het project
prop-via-override = overschreven

## Where a length comes from, as the wire list, the tube list and the cable overview print it

length-source-typed = handmatig ingevuld
length-source-cable = kabel
length-source-from-part = uit artikel
length-source-missing = ontbreekt
length-source-routed = gerouteerd
length-source-stale = verouderd
length-source-site = ter plaatse
length-source-not-laid = niet gelegd
length-not-connected = niet aangesloten
length-not-fitted = { $p0 } niet geplaatst
length-source-estimate = schatting

## A wire's way in its cabinet and its length (doc 12 §8, §9)

length-routed = Gerouteerd: { $p0 } route, { $p1 } reserve aan elk eind, naar boven afgerond op { $p2 }
length-routed-door = Gerouteerd: { $p0 } route, { $p1 } reserve aan elk eind en een deurlus van { $p2 }, naar boven afgerond op { $p3 }
length-over-front = { $p0 }. De draad loopt over de voorkant van een apparaat omdat er geen andere route door de kabelgoten is.
length-stale = Verouderd: { $p0 }. Gebruik Routeren om de draad opnieuw te routeren.
length-no-way-yet = Nog niet gerouteerd. Gebruik Routeren op pagina { $p0 }, of voer de lengte hier in.
length-no-way = Geen route: { $p0 }
length-typed-routed = Handmatig ingevuld. De gerouteerde lengte is { $p0 }. Maak de lengte leeg om die te gebruiken.
length-typed-by-hand = handmatig ingevuld
length-with-cable = met de kabel { $p0 } op maat geknipt
length-none = geen lengte. Voer die hier in, of laat de bedrader de draad meten.
length-none-shared = geen lengte. Laat de bedrader de draad meten.
length-no-way-yet-shared = Nog niet gerouteerd. Gebruik Routeren op pagina { $p0 }.
way-moved = { $p0 } is verplaatst
way-end-moved = het eind ging van { $p0 } naar { $p1 }
way-end-moved-to = het eind ging naar { $p0 }
way-end-moved-from = het eind ging weg van { $p0 }
way-end-changed = het eind is gewijzigd
way-unplaced = { $p0 } is niet meer geplaatst
way-duct-changed = { $p0 } is veranderd
way-duct-gone = een kabelgoot in de route is verwijderd
no-way-unplaced = { $p0 } is niet geplaatst. Plaats het en routeer opnieuw.
no-way-not-mounted = { $p0 } is niet op een vlak gemonteerd en kan niet worden gerouteerd{ $p1 }
no-way-no-duct = er is geen kabelgoot bij { $p0 }. Teken een kabelgoot boven of onder { $p1 }{ $p2 }
no-way-no-duct-here = er is geen kabelgoot bij { $p0 }. Teken een kabelgoot boven of onder het apparaat{ $p1 }
no-way-blocked = tussen { $p0 } en de kabelgoot zit een ander apparaat. Verplaats dat apparaat of de kabelgoot{ $p1 }
no-way-off-plate = { $p0 } zit op { $p1 }. Routeren legt alleen draden op de montageplaat en naar de deuren{ $p2 }
no-way-other-plate = { $p0 } zit op { $p1 }, niet op de montageplaat waarop Routeren draden legt{ $p2 }
no-way-two-doors = { $p0 } en { $p1 } zitten in twee deuren. Routeren legt geen draden van deur naar deur{ $p2 }
no-way-ducts-apart = de kabelgoot bij { $p0 } en die bij { $p1 } zijn niet verbonden. Verbind ze met een kabelgoot{ $p2 }
no-way-door-size = { $p0 } heeft geen maat, dus de scharnierkant is niet bekend{ $p1 }
no-way-open-end = het eind bij onderbrekingspunt { $p0 } is open. Koppel het onderbrekingspunt aan de tegenhanger{ $p1 }
no-way-no-location = eind { $p0 } zit aan een apparaat zonder locatie. Stel de locatie van het apparaat in en routeer opnieuw.
no-way-or-length = , of voer de lengte in.
no-way-enter-length = . Voer de lengte in.
no-way-stop = {"."}
way-pin-moved = { $p0 } zit nu elders op het apparaat omdat het artikel of de tekening is gewijzigd
way-over-front = hij loopt over de voorkant van { $p0 }, terwijl er een andere route door de kabelgoten is
way-duct-or-door = { $p0 } of { $p1 } is veranderd
way-direct = direct
way-door = deur
duct-inner-area-part = { $p0 } mm² · binnenmaat van het artikel
duct-inner-area-share = { $p0 } mm² · { $p3 } × { $p1 } × { $p2 } · geen binnenmaat in het artikel
duct-fill = vulgraad { $p0 } % op het volste punt · maximaal { $p1 } %
duct-fill-over = vulgraad { $p0 } % op het volste punt · boven het maximum van { $p1 } %
duct-fill-default = met standaarddiameters (niet geverifieerd)
duct-fill-without = { $p0 } zonder diameter niet meegeteld
duct-wires-select = Selecteer ze
way-show-on = Toon op { $p0 }
way-line = { $p0 }.
way-line-direct = Van { $p0 } recht naar { $p1 }.
way-line-from = Van { $p0 }
way-line-into = in { $p0 }
way-line-along = erlangs
way-line-along-end = erlangs tot het eind
way-line-hinge = over het scharnier naar de montageplaat
way-line-hinge-to = over het scharnier naar { $p0 }
way-line-to = naar { $p0 }
way-end-open = een open eind
way-route = Routeren
placement-ways-hold-one = 1 geldig
placement-ways-hold = { $p0 } geldig
placement-ways-stale-one = 1 niet meer geldig
placement-ways-stale = { $p0 } niet meer geldig
way-site-end-in = het eind { $p0 } zit in { $p1 }
way-site-end = het eind { $p0 } zit buiten de kast
way-site-end-machine = het eind { $p0 } zit op de machine
place-on-machine = op de machine
place-the-machine = de machine
place-no-location = geen locatie
placement-reaches = { $p0 } mm vanaf de montageplaat
placement-reaches-room = { $p0 } mm vanaf de montageplaat, de gesloten deur staat op { $p1 } mm
placement-depth-unknown = diepte niet bekend. De afstand tot de gesloten deur wordt niet gecontroleerd.

## The rework list: what the fitter does, and what changed

rework-remove-device = Apparaat verwijderen
rework-remove-terminal = Klem verwijderen
rework-remove-cable = Kabel verwijderen
rework-replace-device = Apparaat vervangen
rework-replace-terminal = Klem vervangen
rework-replace-cable = Kabel vervangen
rework-move-device = Apparaat verplaatsen
rework-move-terminal = Klem verplaatsen
rework-unplug = Stekker losnemen
rework-change-parts = Artikelen wijzigen
rework-pull = Uittrekken
rework-pull-bus = Buskabel verwijderen
rework-change-core = Andere ader nemen
rework-pull-tube = Slang verwijderen
rework-replace = Vervangen
rework-replace-tube = Slang vervangen
rework-move-end = Einde verleggen
rework-move-plug = Stekker omsteken
rework-reconnect = Losnemen en weer aansluiten
rework-remake-end = Einde opnieuw afwerken
rework-check-length = Lengte nakijken
rework-remark = Merker vervangen
rework-relabel = Label vervangen
rework-mount-device = Apparaat monteren
rework-add-terminal = Klem toevoegen
rework-add-cable = Kabel toevoegen
rework-add = Toevoegen
rework-add-bus = Buskabel toevoegen
rework-add-tube = Slang toevoegen
rework-plug-in = Stekker insteken
rework-make-holes = Gaten maken
rework-mount = Monteren
rework-move = Verplaatsen
rework-slide = Opschuiven
rework-take-out = Verwijderen
rework-close-hole = Gat afdichten
rework-check-setting = Instelling nakijken
rework-change-size = doorsnede { $p0 } → { $p1 }
rework-change-colour = kleur { $p0 } → { $p1 }
rework-change-wire-part = draadartikel { $p0 } → { $p1 }
rework-change-end = einde { $p0 } → { $p1 }
rework-change-end-stays = einde { $p0 } → { $p1 }, het einde op { $p2 } blijft
rework-change-end-keeps = { $p0 }, { $p1 }
rework-change-end-anew = einde { $p0 } → { $p1 }, dus knip een nieuwe draad, werk beide einden af en merk ze
rework-change-keeps-both = { $p0 } en merker blijven
rework-change-keeps-made = { $p0 } blijft
rework-change-keeps-marker = de merker blijft
rework-change-keeps-both-moved = { $p0 } en de merker op het verplaatste einde blijven
rework-change-keeps-marker-moved = de merker op het verplaatste einde blijft
rework-change-keeps-other-marker-new = { $p0 }, de merker op het andere einde is nieuw
rework-step-mount = Boren en monteren
rework-step-pull = Uittrekken, demonteren en omwisselen
rework-step-ends = Einden verleggen en opnieuw afwerken
rework-step-add = Toevoegen en vervangen
rework-step-mark = Merken en instellen
rework-step-numbered = { $p0 }. { $p1 }
rework-step-heading = { $p0 } ({ $p1 })
rework-order = De rijen staan in de volgorde van het werk: { $p0 }.
rework-not-listed = Niet op deze lijst, kijk dus op de tekeningen: { $p0 }. Geen werk in de kast: { $p1 }; een draad die alleen op een pagina verschoof of een andere route kreeg; een nieuw draadnummer dat op geen merker staat.
rework-not-listed-strip-parts = de plaats van een eindplaat of een scheidingsplaat in een strook
rework-not-listed-hinge = de scharnierkant van een deur
rework-not-listed-earth-bond = de PE-potentiaalverbinding van een rail of een montageplaat
rework-not-listed-no-way = een kabel, een slang of een draad die Routeren niet heeft gelegd, in een kabelgoot die is verplaatst of verwijderd
rework-not-listed-staying = een slang of een buskabel die eraf en er weer op moet als het apparaat wordt vervangen
rework-not-listed-plc-address = een PLC-adres, dat in het PLC-programma wordt ingesteld
rework-not-listed-part-named = een draad of slang die geen artikel had en er nu wel een heeft, met dezelfde maat en kleur
# A face or a cabinet the release has no layout of
rework-left-out-face = De vrijgave heeft geen layout van { $p0 } van { $p1 }. Alleen de artikelen en draden daar zijn vergeleken. Kijk op pagina { $p2 }.
rework-left-out-face-no-page = De vrijgave heeft geen layout van { $p0 } van { $p1 }. Alleen de artikelen en draden daar zijn vergeleken. Kijk op de layout ervan.
rework-left-out-cabinet = De vrijgave heeft geen layout van { $p0 }. Alleen de artikelen en draden daar zijn vergeleken. Kijk op de layoutpagina's ervan.
# What the list does not compare, then what is no work for the fitter.
rework-change-part = artikel { $p0 } → { $p1 }
rework-change-fit = monteer { $p0 } × { $p1 }
rework-change-take-off = verwijder { $p0 } × { $p1 }
rework-change-fit-bridge = monteer de brug { $p0 }
rework-change-fit-bridge-part = monteer de brug { $p0 } ({ $p1 })
rework-change-take-off-bridge = verwijder de brug { $p0 }
rework-change-take-off-bridge-part = verwijder de brug { $p0 } ({ $p1 })
rework-change-part-lost = verwijder artikel { $p0 }
rework-change-part-new = monteer artikel { $p0 }
rework-change-location = locatie { $p0 } → { $p1 }
rework-change-seat = { $p0 } → { $p1 }
rework-seat = op { $p0 }
rework-seat-sensor = op { $p0 }, { $p1 }
rework-seat-position = op { $p0 }, positie { $p1 }
rework-seat-slot = in { $p0 }, slot { $p1 }
rework-closure-plug = blindstop
rework-closure-silencer = geluiddemper
rework-closure-blanked = afgeblind
rework-closure-other = anders afgesloten
rework-closure-part = { $p0 } { $p1 }
rework-plug-at = { $p0 } op { $p1 }
rework-change-plug = stekker { $p0 } → { $p1 }
rework-change-plug-out = stekker uit { $p0 }
rework-change-plug-in = stekker in { $p0 }
rework-change-core-same = ader { $p0 } → { $p1 }
rework-core-of = ader { $p0 } van { $p1 }
rework-core-none = een aparte draad
rework-change-bus-plug = stekker op { $p0 }: { $p1 } → { $p2 }
rework-change-bus-between = van { $p0 } naar { $p1 }
rework-bus-branch = aftakking
rework-change-plate = plaatje { $p0 } → { $p1 }
rework-change-tube = slang { $p0 } → { $p1 }
rework-change-fitting = koppeling op { $p0 }: { $p1 } → { $p2 }
rework-change-remake = op { $p0 }: { $p1 } → { $p2 }
rework-change-remark = merker op { $p0 }: { $p1 } → { $p2 }
rework-change-relabel = { $p0 } → { $p1 }
rework-change-length = lengte { $p0 } → { $p1 }
rework-changes-between = { "; " }
# The cabinet: holes, rails and ducts, where a device or a terminal goes, what is set on a device
rework-holes = { $p0 } · { $p1 } mm vanaf de hoek { $p2 }
rework-holes-made = { $p0 }: { $p1 }
rework-holes-all = alle gaten op dit vlak, zie pagina { $p0 } en de gatentabel
rework-holes-all-no-page = alle gaten op dit vlak, zie de layout en de gatentabel
rework-holes-not-known = de gaten zijn niet bekend. Het artikel heeft geen gatgegevens.
rework-close = { $p0 } · { $p1 } op X { $p2 }, Y { $p3 } mm vanaf de hoek { $p4 }, niet meer in gebruik
rework-carrier-at = { $p0 } · { $p1 } vanaf de hoek { $p2 }
rework-carrier-line = hartlijn op { $p0 } { $p1 } mm, van { $p2 } { $p3 } tot { $p4 } mm
rework-carrier-bent = { $p0 } · zie zijn lijn op pagina { $p1 }
rework-carrier-bent-no-page = { $p0 } · zie zijn lijn op de layout
cut-lengths-times = { $p0 } × { $p1 }
cut-lengths-comma = { $p0 }, { $p1 }
cut-lengths-and = { $p0 } en { $p1 }
rework-cut-to = afgezaagd op { $p0 } mm
rework-cut-from-to = afgezaagd op { $p0 } → { $p1 } mm
rework-parts-of = { $p0 } × { $p1 }
rework-duct-size = kabelgoot { $p0 } → { $p1 } mm
rework-with-everything = met alles wat erop staat
rework-reconnect-at = bij { $p0 }, de draad blijft
# The clamp's name in the release, and now
rework-reconnect-from = van { $p0 } naar { $p1 }, de draad blijft
rework-gland-again = wartel { $p0 } losdraaien en weer aandraaien op de nieuwe kabel
rework-goes-over = zet alles wat erop staat over op de nieuwe
rework-slide-further = { $p0 } · { $p1 } mm verder van het { $p2 }: { $p3 }
rework-slide-nearer = { $p0 } · { $p1 } mm dichter bij het { $p2 }: { $p3 }
rework-slide-item = { $p0 } nu vanaf { $p1 } mm
rework-slide-item-centre = { $p0 } nu met het midden op { $p1 } mm
rework-move-rail = { $p0 } · { $p1 } · { $p2 } → { $p3 } mm vanaf het { $p4 }
rework-move-surface = { $p0 } · X { $p1 }, Y { $p2 } → X { $p3 }, Y { $p4 } mm vanaf de hoek { $p5 }{ $p6 }
rework-turn-left = draai het 90° linksom op zijn plaats
rework-turn-half = draai het 180° op zijn plaats
rework-turn-right = draai het 90° rechtsom op zijn plaats
rework-turned-left = draai het 90° linksom
rework-turned-half = draai het 180°
rework-turned-right = draai het 90° rechtsom
rework-place-missing = plaats ontbreekt
rework-piece = { $p0 }: { $p1 }
rework-piece-goes = { $p0 } komt hier: { $p1 }
rework-piece-stood = { $p0 } gaat hier weg: { $p1 }
rework-strip-terminal = klem { $p0 }
rework-strip-terminals = klemmen { $p0 } t/m { $p1 }, { $p2 } in totaal
rework-part-not-chosen = geen artikel gekozen
rework-in = in { $p0 }
rework-in-see-page = in { $p0 }, zie pagina { $p1 }
rework-see-page = zie pagina { $p0 }
rework-on-machine = op de machine
rework-after = na { $p0 }
rework-first-on = eerste op { $p0 }
rework-setting = { $p0 } { $p1 } → { $p2 }
rework-setting-set-pressure = Ingestelde druk
rework-setting-bus-address = Busadres
rework-setting-bus-address-at = Busadres op { $p0 }
rework-setting-termination = Afsluitweerstand
rework-setting-termination-at = Afsluitweerstand op { $p0 }
rework-setting-on = aan
rework-setting-off = uit
rework-wire-was = { $p0 } (was { $p1 })
rework-reason-partner-pulled = { $p0 } op { $p1 }, in dezelfde twin-adereindhuls, is uitgetrokken
rework-reason-partner-resized = { $p0 } op { $p1 }, in dezelfde twin-adereindhuls, heeft een andere doorsnede
rework-reason-partner-left = { $p0 }, in dezelfde twin-adereindhuls, is niet meer aangesloten op { $p1 }
rework-reason-joined = { $p0 } is nu ook aangesloten op { $p1 }
rework-reason-site-apart-partner = { $p0 } op { $p1 }, in dezelfde twin-adereindhuls, wordt ter plaatse gemaakt en deze draad in de werkplaats
rework-reason-site-apart-own = deze draad wordt ter plaatse gemaakt en { $p0 } op { $p1 }, in dezelfde twin-adereindhuls, in de werkplaats
rework-reason-clamp-pulled = { $p0 }, die een adereindhuls deelde op { $p1 }, is uitgetrokken
rework-reason-clamp-resized = { $p0 }, die een adereindhuls deelde op { $p1 }, heeft een andere doorsnede
rework-reason-clamp-left = { $p0 }, die een adereindhuls deelde op { $p1 }, is daar niet meer aangesloten
rework-reason-clamp-part = de klemgegevens van het artikel op { $p0 } zijn gewijzigd
rework-reason-setting = de werkplaatsinstelling { $p0 } is gewijzigd
workshop-setting-reserve = Reserve per eind
workshop-setting-door-loop = Deurlus
workshop-setting-cut-to = Afkorten op
workshop-setting-ferrules = Adereindhulzen
workshop-setting-two-wires = Twee draden in één klem
workshop-setting-stock = Voorraad
rework-reason-part-shared = het draadartikel is ingesteld op een verbinding die wordt gedeeld met { $p0 }
rework-reason-part-potential = het draadartikel wordt bepaald door potentiaal { $p0 }
rework-reason-part-rules = het draadartikel wordt bepaald door de bedradingsregels van het project
rework-reason-part-cable = het draadartikel wordt bepaald door kabel { $p0 }
rework-reason-part-stock = het draadartikel is op doorsnede en kleur gekozen uit de Voorraad van de werkplaats
rework-reason-device-gone = { $p0 } is verwijderd
rework-reason-size-shared = de doorsnede is ingesteld op een verbinding die wordt gedeeld met { $p0 }
rework-reason-colour-shared = de kleur is ingesteld op een verbinding die wordt gedeeld met { $p0 }
rework-reason-size-potential = de doorsnede wordt bepaald door potentiaal { $p0 }
rework-reason-colour-potential = de kleur wordt bepaald door potentiaal { $p0 }
rework-reason-size-rules = de doorsnede wordt bepaald door de bedradingsregels van het project
rework-reason-colour-rules = de kleur wordt bepaald door de bedradingsregels van het project
rework-reason-size-cable = de doorsnede wordt bepaald door kabel { $p0 }
rework-reason-colour-cable = de kleur wordt bepaald door kabel { $p0 }
rework-reason-way-gone = de route is gemaakt voor de bedrading van de vrijgave. Gebruik Routeren om de draad opnieuw te routeren.
rework-reason-laid = Routeren heeft de draad gelegd
rework-reason-rerouted = Routeren heeft de draad opnieuw gelegd
rework-reason-way-stale = de route is niet meer geldig: { $p0 }
rework-reason-not-in-stock = geen draadartikel in de werkplaatsvoorraad past bij { $p0 }. De lijsten tonen er geen artikel voor.
rework-reason-too-short = hij is { $p0 } mm te kort om { $p1 } te bereiken. Knip een nieuwe draad.
rework-reason-cable-too-short = hij is { $p0 } mm te kort om { $p1 } te bereiken. Knip een nieuwe kabel.
rework-reason-tube-too-short = hij is { $p0 } mm te kort om { $p1 } te bereiken. Knip een nieuwe slang.
rework-reason-length-unknown = de lengte van de nieuwe route is niet bekend. Controleer of de draad lang genoeg is.
rework-reason-cable-reach = de lengte van de nieuwe route is niet bekend. Controleer of de kabel lang genoeg is.
rework-reason-tube-reach = de lengte van de nieuwe route is niet bekend. Controleer of de slang lang genoeg is.
rework-reason-moved = { $p0 } is verplaatst
rework-reason-replaced = { $p0 } is vervangen
rework-reason-hinge = het scharnier van { $p0 }
rework-reason-waits = { $p0 } zit nog op die plaats. Demonteer dat eerst, zie stap { $p1 }.
rework-reason-still-there = { $p0 } zit daar nog. Haal dat eerst weg.
rework-reason-larger-hole-thread = het bestaande gat is te groot voor de nieuwe schroefdraad. Boor het niet.
rework-reason-larger-hole = het bestaande gat is groter dan het nieuwe. Boor het niet.
rework-reason-not-in-stock-bare = hij heeft geen doorsnede en geen kleur, dus er kan geen draadartikel uit de werkplaatsvoorraad worden gekozen. De lijsten tonen er geen artikel voor.

## An end's treatment, as the wire list's end cell prints it (doc 13 §4.4)

treatment-ferrule = adereindhuls
treatment-ferrule-size = adereindhuls { $p0 }
treatment-size-collar = { $p0 }, kraag { $p1 }
treatment-collar = kraag { $p0 }
treatment-twin = twin-adereindhuls { $p0 } · { $p1 }
treatment-twin-alone = twin-adereindhuls { $p0 }
treatment-ring-lug = ringkabelschoen
treatment-ring-lug-stud = ringkabelschoen { $p0 }
treatment-bare = kaal
treatment-connector = connector
treatment-unknown = ?

## A colour in words (IEC 60757), for the key of the wire list's codes and a ferrule's collar (doc 13 §3.1, §4.4)

colour-bk = zwart
colour-bn = bruin
colour-rd = rood
colour-og = oranje
colour-ye = geel
colour-gn = groen
colour-bu = blauw
colour-vt = violet
colour-vt-also = paars
colour-gy = grijs
colour-wh = wit
colour-pk = roze
colour-gd = goud
colour-tq = turkoois
colour-sr = zilver
colour-dark = donker{ $p0 }
colour-light = licht{ $p0 }

## The label sets (doc 13 §5.3)

label-set-wire-markers = Draadmerkers
label-set-terminal-markers = Klemmerkers
label-set-strip-markers = Klemmenstrookmerkers
label-set-cable-markers = Kabelmerkers
label-set-device-labels = Apparaatlabels
label-set-tube-markers = Slangmerkers
label-set-plates = Frontplaatjes

## Where a label of a set goes, as Contents says it of a label file (doc 13 §5.3)

label-goes-wire = Eén aan elk eind van een draad, met het andere eind van de draad.
label-goes-wire-number = Eén aan elk eind van een draad, met het draadnummer.
label-goes-wire-both = Eén aan elk eind van een draad, met het eind waar hij zit en dan het andere eind.
label-goes-wire-potential = Eén aan elk eind van een draad, met de naam van de potentiaal.
label-goes-terminal = Eén op elke klem, met de aanduiding. Een klem met meer etages heeft er één per etage.
label-goes-strip = Eén bij het begin van elke klemmenstrook op de rail, in de eindsteun, met het kenmerk van de strook{ $borrowed ->
        [yes] . Het kenmerk wordt op de merker van de klemmen gedrukt omdat de werkplaatsvoorraad geen merker voor klemmenstroken heeft.
       *[no] .
    }
label-goes-strip-no-bracket = Eén aan het begin van elke klemmenstrook, met het kenmerk van de strook{ $borrowed ->
        [yes] . Het kenmerk wordt op de merker van de klemmen gedrukt.
       *[no] .
    }
label-goes-cable = Twee per kabel, één aan elk eind van de mantel, met het kenmerk van de kabel.
label-goes-device = Eén op elk apparaat, met het kenmerk. De kolom For geeft aan waar het apparaat staat.
label-goes-device-beside = Twee per apparaat, één op het apparaat en één ernaast op de plaat, met het kenmerk. De kolom For geeft aan waar het apparaat staat.
label-goes-tube = Eén aan elk eind van een slang, met het andere eind van de slang, of het kenmerk als dat er is.
label-goes-plate = Eén onder elk apparaat in de deur, met de functietekst.

## A strip accessory's kind (07 §2.5): the strip editor's rows and the assembly list's Item

accessory-end-plate = Eindplaat
accessory-end-clamp = Eindsteun
accessory-partition = Scheidingsplaat
accessory-marker = Markeringsdrager
accessory-cover = Afdekking
accessory-other = Toebehoren
accessory-end-plate-plural = Eindplaten
accessory-end-clamp-plural = Eindsteunen
accessory-partition-plural = Scheidingsplaten
accessory-marker-plural = Markeringsdragers
accessory-cover-plural = Afdekkingen
accessory-other-plural = Toebehoren
## Een toegevoegd artikel van een kopie die het apparaat meer dan eens gebruikt, met zijn nummer (doc 12 §2.3)
word-added-use = { $p0 } (toegevoegd artikel { $p1 })
# De eigen plaatsing van een toegevoegd artikel in een zin: het artikel, dan zijn apparaat ("AUX-W van -102F1").
placement-added = { $p1 } van { $p0 }
## De vlakken van een kast (doc 12 §2.8)

surface-plate = Montageplaat
surface-door = Deur
surface-door-left = Linkerdeur
surface-door-right = Rechterdeur
surface-door-n = Deur { $p0 }
surface-left = Linkerzijwand
surface-right = Rechterzijwand
surface-top = Bovenkant
surface-bottom = Onderkant
surface-other = Vlak
surface-on-page = { $p0 }, pagina { $p1 }
surface-in-cabinet = { $p0 } van { $p1 }
surface-of-plate = { $p0 } montageplaat
surface-of-door = { $p0 } deur
surface-of-door-left = { $p0 } linkerdeur
surface-of-door-right = { $p0 } rechterdeur
surface-of-door-n = { $p0 } deur { $p1 }
surface-of-left = { $p0 } linkerzijwand
surface-of-right = { $p0 } rechterzijwand
surface-of-top = { $p0 } bovenkant
surface-of-bottom = { $p0 } onderkant
surface-of-other = { $p0 } vlak
surface-the-plate = de montageplaat
surface-the-door = de deur
surface-the-door-left = de linkerdeur
surface-the-door-right = de rechterdeur
surface-the-door-n = deur { $p0 }
surface-the-left = de linkerzijwand
surface-the-right = de rechterzijwand
surface-the-top = de bovenkant
surface-the-bottom = de onderkant
surface-the-other = een vlak
surface-seen-front = van voren gezien
surface-seen-outside = van buiten gezien
surface-seen-left = van links gezien
surface-seen-right = van rechts gezien
surface-seen-above = van boven gezien, de deurkant onder
surface-seen-below = van onderen gezien, de deurkant boven
surface-caption = { $p0 }, { $p1 }
# Parts of a kind as a heading of many names them: the list of Parts, the order list's headings (doc 13 §3.7).
part-kind-device-plural = Apparaten
part-kind-terminal-plural = Klemmen
part-kind-cable-plural = Kabels
part-kind-wire-plural = Draden
part-kind-ferrule-plural = Adereindhulzen
part-kind-marker-plural = Merkers
part-kind-duct-plural = Kabelgoten
part-kind-rail-plural = Rails
part-kind-busbar-plural = Stroomrails
part-kind-end-bracket-plural = Eindsteunen
part-kind-enclosure-plural = Kasten
part-kind-mounting-plate-plural = Montageplaten
part-kind-tube-plural = Slangen
part-kind-accessory-plural = Toebehoren
part-kind-configured-plural = Samengestelde producten
part-kind-gland-plural = Wartels
part-kind-other-plural = Overige artikelen
# A part of another kind for a thing its records make one kind (doc 12 §3.1): the part dialog's greyed row and the refusal.
part-kind-only-enclosure = Een artikel van een andere soort: { $p0 } kan alleen een kast hebben
part-kind-only-mounting-plate = Een artikel van een andere soort: { $p0 } kan alleen een montageplaat hebben
part-kind-only-cable = Een artikel van een andere soort: { $p0 } kan alleen een kabel hebben
part-kind-only-blanking-plate = Een artikel van een andere soort: { $p0 } is een blindplaat
# The same rule the other way: what lets a part stand at such a thing, under the part the dialog shows. A cable part that
# lists its cores has them counted against the cable's wires.
part-kind-stands-cores = Het past hier. Er is plaats voor elke draad van { $p0 }.
part-kind-stands-cable = Het past hier. { $p0 } neemt een kabel, en dit is er een.
part-kind-stands-cable-many = Het past hier. { $p0 } nemen een kabel, en dit is er een.
part-kind-stands-many = Het past hier. { $p0 } nemen dit soort artikel.
part-kind-stands-enclosure = Het past hier. { $p0 } neemt een kast, en dit is er een.
part-kind-stands-mounting-plate = Het past hier. { $p0 } neemt een montageplaat, en dit is er een.
part-kind-stands-blanking-plate = Het past hier. { $p0 } is een blindplaat, en dit artikel kan er een zijn.
part-kind-stands-placeholder = Het past hier. Het type is nog onbekend.
# The things on a face counted by their kind (doc 12-3d §12.6): "4 devices, 3 cable glands".
thing-devices = { $count ->
        [one] 1 apparaat
       *[other] { $n } apparaten
    }
thing-glands = { $count ->
        [one] 1 kabelwartel
       *[other] { $n } kabelwartels
    }
thing-holes = { $count ->
        [one] 1 gat
       *[other] { $n } gaten
    }
thing-rails = { $count ->
        [one] 1 rail
       *[other] { $n } rails
    }
thing-ducts = { $count ->
        [one] 1 kabelgoot
       *[other] { $n } kabelgoten
    }
corner-bottom-left = Linksonder
corner-bottom-right = Rechtsonder
corner-top-left = Linksboven
corner-top-right = Rechtsboven
hinge-left = Links
hinge-right = Rechts
hinge-word = Scharnier
door-edge-word = Deurkant
template-file = { $p0 } { $p1 } boormal
template-edge-left = Leg deze kant tegen de linkerkant van de { $p0 }
template-edge-right = Leg deze kant tegen de rechterkant van de { $p0 }
template-edge-top = Leg deze kant tegen de bovenkant van de { $p0 }
template-edge-bottom = Leg deze kant tegen de onderkant van de { $p0 }
template-edge-side-left = Leg deze kant tegen de linkerkant van de { $p0 }, links in de kast als u voor de deur staat
template-edge-side-right = Leg deze kant tegen de rechterkant van de { $p0 }, rechts in de kast als u voor de deur staat
template-edge-back = Leg deze kant tegen de achterkant van de { $p0 }, van de deur af
template-edge-door = Leg deze kant tegen de deurkant van de { $p0 }
template-band-what = { $p0 } · { $p1 } { $p2 } · { $p3 }
template-band-sheet = Blad { $p0 } van { $p1 }, rij { $p2 }, kolom { $p3 }: { $p4 }–{ $p5 } mm vanaf de { $p6 }, { $p7 }–{ $p8 } mm vanaf de { $p9 }
template-band-datum = Gatentabel: X en Y vanaf de hoek { $p0 }, met 0 gemarkeerd
template-band-larger = Over meerdere bladen getekend, met het midden en de hoeken op elk blad gemarkeerd: { $p0 }
template-band-joins-both = Aansluiten: leg de gestreepte randen op de getinte { $p0 } mm van blad { $p1 } links en van blad { $p2 } eronder
template-band-joins-left = Aansluiten: leg de gestreepte rand op de getinte { $p0 } mm van blad { $p1 } links
template-band-joins-below = Aansluiten: leg de gestreepte rand op de getinte { $p0 } mm van blad { $p1 } eronder
template-band-joined = Aansluiten: leg de bladen ernaast op de getinte { $p0 } mm
template-bar = 100 mm: print op ware grootte (100 %) en meet deze balk
drill-datum = 0,0: hoek { $p0 } van de { $p1 }, { $p2 }
word-edge-left = linkerkant
word-edge-right = rechterkant
word-edge-top = bovenkant
word-edge-bottom = onderkant

## Hoe een artikel gemonteerd wordt, en het label van een drager (doc 12 §2.5)

mount-screw = geschroefd
mount-busbar-adapter = stroomrailadapter
mount-door-cutout = in een uitsparing
mount-on-parent = op een ander apparaat gemonteerd
mount-none = niet gemonteerd
carrier-rail = Rail { $p0 }
carrier-duct = Kabelgoot { $p0 }
carrier-rail-in-sentence = rail { $p0 }
carrier-duct-in-sentence = kabelgoot { $p0 }

## Waarom de maat van een gat niet te lezen is (doc 12 §2.5)

hole-error-no-number = Voer de maat in millimeter in, zoals 4,5 of 22.
hole-error-not-a-screw = “{ $p0 }” is geen schroefmaat. Voer een van deze in: { $p1 }.
hole-error-not-a-cutout = “{ $p0 }” is geen maat voor een ronde uitsparing. Voer een van deze in: { $p1 } mm.
hole-error-not-a-gland = “{ $p0 }” is geen wartelschroefdraad. Voer een van deze in: { $p1 }.
hole-error-not-rect = “{ $p0 }” is geen maat voor een rechthoekige uitsparing. Voer breedte × hoogte in, zoals 92 × 92. Voeg voor afgeronde hoeken R en de hoekstraal toe, zoals 92 × 92 R 2.
hole-error-not-positive = Een maat moet groter zijn dan 0 mm.
part-range-order = Het minimale aantal posities, { $p0 }, is hoger dan het maximum, { $p1 }.
part-range-no-count = Vul Posities in voordat u een bereik van posities invoert.
part-range-leaves-out = Het artikel heeft { $p2 } posities. Dat valt buiten het bereik van { $p0 } tot { $p1 }. Kies een bereik waar dit aantal in valt.
part-range-not-divided = Voor een bereik van posities moet elke positie evenveel uitgangen hebben. { $p0 } uitgangen zijn niet over { $p1 } posities te verdelen.
part-range-not-solenoids = Voor een bereik van posities moet elke positie evenveel uitgangen hebben. { $p0 } uitgangen komen niet overeen met de magneetspoelen van { $p1 } posities.
part-range-pin = Bij { $p0 } posities heeft magneetspoel { $p1 } stekkerpen { $p2 } nodig, maar de stekker heeft maar { $p3 } pennen.

## Hoe een gat gemaakt wordt en wat het is (doc 13 §9.2)

made-tap = Ø { $p0 }, { $p1 } tappen
hole-what-round = Gat Ø { DECIMAL($p0) }
hole-what-fixing = Bevestiging { $p0 }
hole-what-cutout = Ronde uitsparing { $p0 }
hole-what-gland = Wartel { $p0 }
hole-what-rect = Rechthoekige uitsparing { DECIMAL($p0) } × { DECIMAL($p1) }
corner-in-sentence-bottom-left = linksonder
corner-in-sentence-bottom-right = rechtsonder
corner-in-sentence-top-left = linksboven
corner-in-sentence-top-right = rechtsboven
hole-table-heading = { $p0 }, pagina { $p1 }, { $p2 }, middens gemeten vanaf de hoek { $p3 }
hole-table-heading-sized = { $p0 } { $p1 } mm, pagina { $p2 }, { $p3 }, middens gemeten vanaf de hoek { $p4 }

## Waar een apparaat staat (doc 13 §6.1)

rail-start-left = linkeruiteinde
rail-start-right = rechteruiteinde
rail-start-bottom = onderste uiteinde
rail-start-top = bovenste uiteinde
carrier-on-page = { $p0 } · { $p1 }
place-centre-at = midden op { $p0 }
place-from-at = vanaf { $p0 }
place-starts-at = begint { $p0 }
place-span = { $p0 }–{ $p1 }
place-on-rail = { $p0 } · { $p1 } · { $p2 } mm vanaf het { $p3 }
place-on-surface = { $p0 } · X { $p1 }, Y { $p2 } mm vanaf de hoek { $p3 }{ $p4 }
place-hole = , in gat { $p0 }
place-holes = , in gaten { $p0 }
place-on-parent-at = op { $p0 }, positie { $p1 }
place-on-parent = op { $p0 }
place-on-tube = op de slang vanaf { $p0 }
place-in-port = in poort { $p0 }
place-on-unknown = op een onbekend apparaat

## A bus station's address as a drawing prints it, its address after the word
bus-node = Knooppunt { $p0 }
bus-node-tbd = Knooppunt TBD

## An open item's placeholder value and non-device wire marker end prefixes
value-tbd = n.t.b.
marker-end-ext = ext. { $p0 }
marker-end-open = open { $p0 }

# Wat een draad beveiligt, in een zin: als het geen apparaat is maar de voeding, met waar ze vandaan komt.
protector-supply = de voeding { $p0 }
protector-supply-unnamed = de voeding
aspect-word-functional-assignment = Functietoewijzing
aspect-word-function = Functie
aspect-word-installation-site = Installatieplaats
aspect-word-location = Locatie
aspect-word-document-kind = Documentsoort
aspect-word-user-defined = Door de gebruiker gedefinieerd
aspect-word-type = Type
aspect-word-product = Product
typed-node-other-aspect = “{ $p0 }” begint met { $p1 }, het teken van { $p2 }. { $p3 } begint met { $p4 }.
typed-node-second-sign = “{ $p0 }” bevat een tweede aspectteken { $p1 }. Voer één aanduiding in.
