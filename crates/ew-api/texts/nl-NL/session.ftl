# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of `ew-api` in nl-NL: what the session refuses or names: the edits of a table, the part editor, the find
# pane's fields, the symbol importers, the libraries' states. Every key of the en-GB file of the same name, with the
# same arguments; a message missing here falls back to en-GB. Product and file names, rule IDs, command names, key
# caps, identifiers and units are not translated.

ports-plugged-with = { $p0 } dicht gezet met { $p1 }.
ports-plugged-none-fits = { $p0 } dicht gezet. Geen blindstop past in { $p1 }. Maak er een in Artikelen en gebruik daarna Koppelingen voorstellen… om die toe te wijzen.
ports-plugged-no-size = { $p0 } dicht gezet. Het artikel van het ventiel heeft geen schroefdraad of steekmaat voor deze poorten. Vul die in bij Artikelen.
ports-first = Poorten { $p0 } van { $p1 }
ports-first-one = Poort { $p0 } van { $p1 }
ports-next = poorten { $p0 } van { $p1 }
ports-next-one = poort { $p0 } van { $p1 }
ports-and = {" en "}
error-part-length = “{ $p0 }” is geen lengte. Vul millimeters in, zoals 45 of 22,5.
error-part-lengths-comma = “{ $p0 }” is als één maat of als twee te lezen. Zet een spatie tussen twee maten en gebruik een punt in een maat zoals 6.35.
error-part-above-zero = Vul bij { $p0 } een lengte groter dan 0 mm in, zoals 32.
error-part-hole-incomplete = Gat { $p0 } heeft { $p1 } nodig.
part-hole-cell-x = een X
part-hole-cell-y = een Y
part-hole-cell-kind = een soort
part-hole-cell-size = een maat
part-hole-and = {" en "}
error-part-cell-needed = Rij { $p0 } heeft hier een waarde nodig.
error-part-value-needed = Vul ook { $p0 } in. Het artikel kan niet met alleen de andere waarden worden opgeslagen.
error-part-row-twice = Rij { $p0 } heeft { $p1 } { $p2 }, net als een eerdere rij. Vul een andere waarde in.
error-part-row = Rij { $p0 }, { $p1 }: { $p2 }.
error-parts-written-partly = { $p0 } opgeslagen. { $p1 } niet opgeslagen omdat de bibliotheek niet geschreven kon worden: { $p2 }
error-part-gland-incomplete = Vul de schroefdraad van de wartel in, en de kleinste en grootste kabel die hij afdicht.
error-part-gland-range = De grootste kabel die een wartel afdicht kan niet kleiner zijn dan de kleinste.
error-part-range-end = Een bereik van posities heeft zowel Min. aantal posities als Max. aantal posities nodig. Vul beide in, of maak beide leeg voor een ventieleiland van één maat.
error-order-code-names-part = Bestelcode { $p0 } wordt in de stuklijst gebruikt om { $p1 } te bestellen. Verwijder die bij Bestelcodes in Eigenschappen.
error-order-code-text = { $p0 } kan geen bestelcode zijn. Een bestelcode is één regel tekst.
label-order-code = Bestelcode { $p0 }
error-part-hole-off = Gat { $p0 } op { $p1 }, { $p2 } mm ligt buiten de voorkant, die { $p3 } × { $p4 } mm is. Het midden wordt gemeten vanaf de linkeronderhoek van de voorkant.
error-part-front-round = Een ronde voorkant heeft dezelfde breedte en hoogte nodig. Vul beide in bij Afmetingen en montage, of kies Rechthoek.
error-part-outline-locked = Het vooraanzicht van een artikel uit een bibliotheek kan niet worden gewijzigd. Gebruik Contour importeren… voor een eigen artikel van het project of voor een nieuw artikel.
error-part-outline-unreadable = { $p0 } is niet te lezen: { $p1 }
error-part-accessory = Er is geen artikel met nummer { $p0 }
# A number typed for a part: $p0 the number, $p1 the makers that have it, $p2 the first of them before the number.
error-part-several-makers = Meer fabrikanten hebben het nummer { $p0 }: { $p1 }. Schrijf de fabrikant voor het nummer: { $p2 }.
error-stock-kind = { $p0 } is geen draad, adereindhuls, merker of kabelwartel. Alleen die kunnen in de voorraad.
error-stock-gone = Het artikel staat niet meer in de bibliotheek en kan niet aan de voorraad worden toegevoegd
stock-follows-gland = De wartel is nu { $p0 } voor { $p1 }.
stock-follows-no-gland = Er is nu geen wartel voor { $p0 } in de voorraad.
stock-follows-hole = Het gat past niet meer bij de wartel voor { $p0 }. Voer Controleren uit en pas de oplossing toe om het gat de juiste maat te geven.
stock-follows-taken = { $p0 } nu gebruikt: { $p1 }.
stock-follows-dropped = { $p0 } niet meer gebruikt: { $p1 }.
stock-follows-nothing = Dit heeft niets in het project gewijzigd.
error-part-accessory-kind = { $p0 } is geen toebehoren. Draden, adereindhulzen en merkers worden van de draden geteld. Voeg het toe aan de werkplaatsvoorraad, op het blad van het artikel in Artikelen.
reason-no-terminal-def = Het project heeft geen klemdefinitie om in te voegen
reason-no-accessory-part = Het project heeft geen artikel voor dit toebehoren. Sluit er eerst een in.
refusal-accessory-none-end-plate = Er staat nog geen eindplaat in Artikelen. Maak er een in Artikelen (soort Toebehoren, soort toebehoren Eindplaat), of kies een artikel.
refusal-accessory-none-partition = Er staat nog geen scheidingsplaat in Artikelen. Maak er een in Artikelen (soort Toebehoren, soort toebehoren Scheidingsplaat), of kies een artikel.
refusal-accessory-none-cover = Er staat nog geen afdekking in Artikelen. Maak er een in Artikelen (soort Toebehoren, soort toebehoren Afdekking), of kies een artikel.
refusal-accessory-none-marker = Er staat nog geen markeringsdrager in Artikelen. Maak er een in Artikelen (soort Toebehoren, soort toebehoren Markeringsdrager), of kies een artikel.
refusal-accessory-unsaid-end-plate = Geen artikel in Artikelen is als eindplaat aangemerkt. Geef een artikel op, of stel de Soort toebehoren van een artikel in bij Artikelen.
refusal-accessory-unsaid-partition = Geen artikel in Artikelen is als scheidingsplaat aangemerkt. Geef een artikel op, of stel de Soort toebehoren van een artikel in bij Artikelen.
refusal-accessory-unsaid-cover = Geen artikel in Artikelen is als afdekking aangemerkt. Geef een artikel op, of stel de Soort toebehoren van een artikel in bij Artikelen.
refusal-accessory-unsaid-marker = Geen artikel in Artikelen is als markeringsdrager aangemerkt. Geef een artikel op, of stel de Soort toebehoren van een artikel in bij Artikelen.
note-accessory-unsaid-end-plate = Geen artikel in Artikelen is als eindplaat aangemerkt. Kies er een onder Soort niet opgegeven, of stel de Soort toebehoren van een artikel in bij Artikelen.
note-accessory-unsaid-partition = Geen artikel in Artikelen is als scheidingsplaat aangemerkt. Kies er een onder Soort niet opgegeven, of stel de Soort toebehoren van een artikel in bij Artikelen.
note-accessory-unsaid-cover = Geen artikel in Artikelen is als afdekking aangemerkt. Kies er een onder Soort niet opgegeven, of stel de Soort toebehoren van een artikel in bij Artikelen.
note-accessory-unsaid-marker = Geen artikel in Artikelen is als markeringsdrager aangemerkt. Kies er een onder Soort niet opgegeven, of stel de Soort toebehoren van een artikel in bij Artikelen.
# $p0 een artikelnummer, $p1 de soort die het artikel zegt, $p2 de soort waarvoor het genoemd is (accessory-kind-a-*).
refusal-accessory-other-kind = { $p0 } is { $p1 }, niet { $p2 }.
accessory-kind-a-end-plate = een eindplaat
accessory-kind-a-partition = een scheidingsplaat
accessory-kind-a-cover = een afdekking
accessory-kind-a-marker = een markeringsdrager
refusal-strip-nothing = niets te bewerken
refusal-strip-no-accessory = de klemmenstrook heeft geen toebehoren { $p0 }
refusal-strip-accessory-part = een toebehoren heeft een artikel nodig
refusal-strip-accessory-kind = “{ $p0 }” is niet een van { $p1 }
refusal-strip-end-bracket = De eindsteunen van { $p0 } volgen uit de rail, één aan elk eind. Kies het artikel op een rij Eindsteun.
refusal-strip-no-bracket = { $p0 } heeft geen artikel voor de eindsteunen dat weggelaten kan worden.
refusal-strip-gesture-alone = invoegen of verplaatsen kan niet met een andere bewerking worden gecombineerd
refusal-strip-no-part = het project heeft geen artikel “{ $p0 }” van soort { $p1 }
refusal-strip-no-part-either = het project heeft geen artikel “{ $p0 }” van soort { $p1 } of { $p2 }
refusal-strip-not-strip = het apparaat is geen klemmenstrook. Kies een klemmenstrook.
refusal-strip-not-terminal = de rij is geen klem
refusal-strip-terminal-strip = de klem hoort niet bij een klemmenstrook
refusal-strip-insert-count = voeg ten minste één klem in
refusal-strip-designation-one = een aanduiding kan maar aan één klem worden gegeven
refusal-strip-unknown = het project heeft geen klemmenstrook { $p0 }. Kies er een uit de lijst, of kies Nieuwe strook.
table-accessory-row = rij met toebehoren
table-pos-move = rijen verplaatsen met Alt+Up en Alt+Down
table-no-bridge = de klem heeft geen brug
table-bridge-how = markeer de rijen van twee of meer klemmen van de strook en druk op F2 in deze kolom. Of kies Klemmen bruggen in het menu van een klem op de pagina.
reason-swap-two-cores = Markeer twee aders van één kabel
reason-swap-cores-unwired = Geen van beide aders heeft een verbinding
# A damaged copy written from its library, with the version written.
refusal-words-copy-at-version = { $p0 } in versie { $p1 }
refusal-words-part-kind = { $p0 }
refusal-words-cp-other-page = een aansluitpunt van een andere pagina
# The property grid's own parse errors: a typed value that is not one of its field's type.
refusal-input-scale = “{ $p0 }” is geen schaal. Typ 1:n, waarbij n een geheel getal is van 1 tot en met 4294967295.
refusal-input-decimal = “{ $p0 }” is geen decimaal getal
refusal-input-out-of-range = “{ $p0 }” ligt buiten het bereik
refusal-input-awg = “{ $p0 }” is geen AWG-maat
refusal-input-mm = “{ $p0 }” is geen lengte. Typ millimeters (ten hoogste 6 decimalen), of een lengte met eenheid, zoals 2 m of 35 cm.
refusal-input-rect = “{ $p0 }” is geen rechthoek. Typ de positie en de grootte in millimeters, zoals 20; 15 mm · 60 × 40 mm.
refusal-input-point = “{ $p0 }” is geen punt. Typ de twee coördinaten in millimeters, zoals 20; 15,5 mm.
refusal-input-colour-alias = “{ $p0 }” is geen kleurcode. Bedoelt u { $p1 } { $p2 }? Toegestaan: { $p3 }.
refusal-input-colour = “{ $p0 }” is geen bekende kleur. Typ een code ({ $p1 }) of een naam zoals blauw.
refusal-input-colour-none = vul één of twee kleurcodes in
refusal-input-colour-count = een kleur kan maar één of twee codes hebben
refusal-input-text-control = een tekst mag geen regeleinden of stuurtekens bevatten
refusal-input-yes-no = “{ $p0 }” is geen ja of nee
refusal-input-whole = “{ $p0 }” is geen geheel getal
refusal-input-bus-address = “{ $p0 }” is geen busadres. Typ een stationsnummer, een PROFINET-naam met IP-adres, pos en alias (EtherCAT), port en nummer (IO-Link), of TBD.
refusal-input-range = { $p0 } ligt buiten het bereik. De waarde moet tussen { $p1 } en { $p2 } liggen.
refusal-input-below = { $p0 } is lager dan { $p1 }
refusal-input-above = { $p0 } is hoger dan { $p1 }
refusal-input-no-unit = “{ $p0 }” heeft geen eenheid. Eenheden: { $p1 }.
refusal-input-ac-dc = “{ $p0 }”: typ alleen het getal en de eenheid, zoals 24 V. DC of AC wordt ingesteld in de definitie van de potentiaal.
# Een getypte functie of locatie die niet te lezen is ($p0 het aspect, een zelfstandig naamwoord met een hoofdletter; $p1 zoals getypt).
typed-node-missing = { $p0 } “{ $p1 }” staat niet in het project. Maak die eerst aan in Projectstructuur. Typ een lager niveau achter het niveau erboven, zoals { $p2 }A1{ $p2 }B2.
typed-node-several = { $p0 } “{ $p1 }” komt meer dan eens voor in het project. Typ een van deze voluit: { $p2 }.
refusal-input-form = het project heeft geen formulier “{ $p0 }”. Beschikbaar: { $p1 }.
library-form-frame = Kader
library-form-title-block = Titelblok
library-form-cover = Voorblad
library-form-divider = Sectiescheiding
library-form-report = Rapportpagina
library-form-label = Label
library-form-other = Formulier
library-form-named = { $p0 } { $p1 }
library-form-own-landscape = { $p0 } { $p1 } liggend, op { $p2 }
library-form-own-portrait = { $p0 } { $p1 } staand, op { $p2 }
library-form-on-no-page = geen pagina
library-form-numbered = { $p0 } ({ $p1 })
refusal-input-shown = dit veld kan niet worden bewerkt
refusal-tech-value = { $p0 } is geen technische waarde ({ $p1 }). Typ een getal met een eenheid, zoals 16 A, of een woord, zoals C.
refusal-tech-value-device = het apparaat staat niet in het project
refusal-input-no-part-copy = het project heeft geen artikelkopie “{ $p0 }”
refusal-input-part-other-kind = { $p0 } is een artikel van een andere soort. Kies er een uit de lijst.
error-no-part = Het project heeft geen artikel met artikelnummer { $p0 }. Kies een artikel uit de lijst.
error-not-one-of = “{ $p0 }” is geen van de keuzes: { $p1 }.
refusal-input-not-a-value = “{ $p0 }” is geen van de waarden voor dit veld: { $p1 }
refusal-input-not-a-column-value = “{ $p0 }” is geen van de waarden: { $p1 }
refusal-input-ambiguous = “{ $p0 }” is op meer dan één manier te lezen. Typ het zo dat het maar op één manier te lezen is.
refusal-input-two-readings = “{ $p0 }” kan { $p1 } of { $p2 } betekenen. Typ wat u bedoelt.
refusal-input-quantity = “{ $p0 }” is geen hoeveelheid groter dan 0
refusal-input-not-a-field = “{ $p0 }” is geen veld van { $p1 }
refusal-input-plc-address = vul een adres (bijvoorbeeld Q0.1), auto, excluded of tbd in
refusal-input-plc-target = “{ $p0 }” is geen apparaat met een functie als doel
refusal-ref-not-uuid = “{ $p0 }”: geen UUID
refusal-ref-no-record = “{ $p0 }”: niet gevonden in het project
refusal-ref-section-number = “{ $p0 }”: een sectienummer moet een geheel getal zijn
refusal-ref-no-section = Het project heeft nog geen sectie { $p1 }. Maak die met Nieuwe sectie… (de mapknop boven de paginalijst, of Pagina ▸ Nieuwe sectie…) en kies die dan hier.
refusal-ref-no-folio = “{ $p0 }”: geen getekende pagina heeft dit folio
refusal-ref-folio-many = “{ $p0 }”: { $p1 } getekende pagina's hebben dit folio. Gebruik `id:<uuid>`.
refusal-ref-no-tag = “{ $p0 }”: geen apparaat heeft dit kenmerk
refusal-ref-no-tag-forms = “{ $p0 }”: geen apparaat heeft dit kenmerk. Een verwijzing is een kenmerk (`-101Q1`, een klem als `-X1031:5`), `tag:<tag>`, `section:<number>`, `folio:<label>` of `id:<uuid>`.
refusal-ref-ambiguous = “{ $p0 }” is dubbelzinnig. { $p1 } apparaten hebben dit kenmerk ({ $p2 }). Gebruik de volledige aanduiding of `id:<uuid>` van één apparaat.
refusal-ref-candidate = { $p0 } als “id:{ $p1 }”
refusal-ref-not-text = `ref` moet een tekst `<kind>:<value>` zijn
plc-export-unconfirmed = De startadressen van de modules zijn nog niet uit de PLC-software geïmporteerd. Controleer de adressen in de PLC-software, of importeer het bestand ervan met Import uit PLC.
refusal-input-plc-slot = “{ $p0 }” is geen slot. Vul een slotnummer (3), een rek en een slot (1.3) of auto in.
refusal-input-metres = “{ $p0 }” is geen lengte in meters (bijvoorbeeld 12,5 m)
refusal-input-cable-length = “{ $p0 }” is geen lengte. Vul een lengte in meters of millimeters in (bijvoorbeeld 12,5 m of 500 mm), Ontbreekt of Uit het artikel.
# A clipboard fragment that does not read: its kind of failure and each line's reason.
refusal-fragment-not = het klembord bevat geen ElektraWatt-fragment
refusal-fragment-newer = gekopieerd uit een nieuwere versie van ElektraWatt met een nieuwer formaat ({ $p0 })
refusal-fragment-too-large = het fragment is te groot: { $p0 }
refusal-fragment-line = fragmentregel { $p0 }: { $p1 }
refusal-fragment-bytes = groter dan { $p0 }
refusal-fragment-line-bytes = regel { $p0 } is langer dan { $p1 }
refusal-fragment-line-depth = regel { $p0 } is dieper genest dan { $p1 }
refusal-fragment-records = meer dan { $p0 } items
refusal-fragment-object = een regel van een fragment moet een JSON-object zijn
refusal-fragment-header-line = regel 2 moet de kop `$fragment` zijn
refusal-fragment-older = gekopieerd uit een ouder ElektraWatt-formaat. Open dat project eerst met deze versie en sla het op.
refusal-fragment-kind = een item van de soort { $p0 } kan niet worden geplakt. Alleen apparaten, functies, symbolen, verbindingen, aftakkingen, potentiaaldefinities, mediumdefinities, media, pagina-items en structuurkaders kunnen worden geplakt.
refusal-fragment-id-twice = de identiteit van het item staat er twee keer
refusal-fragment-unknown-line = een onbekende `$`-regel
refusal-fragment-no-kind = een regel zonder `$k` is geen item
refusal-fragment-no-header = de kop `$fragment` ontbreekt
refusal-fragment-header-object = de kop `$fragment` moet een object zijn
refusal-fragment-header-member = de kop heeft geen “{ $p0 }”
refusal-fragment-format-text = `format` moet een tekst zijn
refusal-fragment-format-version = `format` { $p0 } is geen versie
refusal-fragment-project = `project` moet een UUID zijn
refusal-fragment-grid = `grid` moet [num, den] van positieve gehele getallen zijn
refusal-fragment-page-kind = `page_kind` moet een tekst zijn
refusal-fragment-anchor = `anchor` moet [x, y] in nm zijn
refusal-fragment-ghost = `ghost` moet een lijst van [x0, y0, x1, y1] zijn
refusal-fragment-free = `free` moet een lijst van nummers van rechthoeken van `ghost` zijn
refusal-fragment-node-object = `$node` moet een object zijn
refusal-fragment-node-members = `$node` heeft de leden id, aspect, path en aliases
refusal-fragment-node-needs = `$node` vraagt een identiteit, een aspect en een pad
refusal-fragment-name-needs = `$name` moet de leden id (een identiteit) en name (een tekst) hebben
refusal-fragment-node-aliases = `aliases` moet een lijst van teksten zijn
refusal-page-copy-page-twice = de pagina staat er twee keer
refusal-page-copy-grids = de gekopieerde pagina's hebben verschillende verbindingsrasters. Kopieer de pagina's van elk raster apart.
refusal-page-copy-code = { $p0 } is geen structuurcode
refusal-page-copy-ip-join = de onderbrekingspunten { $p0 } in de kopie zouden verbonden zijn met de punten waarvan ze gekopieerd zijn. Geef ze andere namen bij Hernoemen (bijvoorbeeld { $p1 } = { $p1 }.2).
refusal-macro-value-set-none = waardenset “{ $p0 }” is niet gevonden. De macro heeft geen waardensets.
refusal-macro-value-set-unknown = waardenset “{ $p0 }” is niet gevonden. De macro heeft { $p1 }.
# revision.approve, revision.release and project.assets.purge: the refusals of ew-api's own.
refusal-revision-approve-direct = een revisie kan alleen worden goedgekeurd met Revisie goedkeuren… op het opgeslagen project
refusal-revision-release-direct = een revisie kan alleen worden vrijgegeven met Revisie vrijgeven… op het opgeslagen project
refusal-purge-read-only = het project is alleen-lezen geopend. Open het om te bewerken vóór het opruimen.
refusal-purge-quarantined = het project heeft regels in quarantaine in { $p0 }. Herstel ze vóór het opruimen.
refusal-purge-unsaved = het project heeft niet-opgeslagen wijzigingen. Sla op vóór het opruimen.
refusal-purge-recovery = er zijn niet-opgeslagen wijzigingen van een onverwacht beëindigde sessie. Herstel of verwerp ze vóór het opruimen.
refusal-purge-incomplete = de laatste opslag is onvolledig en moet eerst worden voltooid
refusal-purge-external = het project is op schijf gewijzigd. Voeg de wijziging eerst samen.
refusal-purge-stale = { $p0 } van de vermelde afbeeldingen kunnen niet meer worden opgeruimd. Er is niets verwijderd. Bekijk het voorbeeld opnieuw.
# The form for one image.
refusal-purge-stale-one = 1 van de vermelde afbeeldingen kan niet meer worden opgeruimd. Er is niets verwijderd. Bekijk het voorbeeld opnieuw.
refusal-purge-unreadable = een bestand van het project kon niet worden gelezen. Er is niets verwijderd.
refusal-purge-save = de opslag die de afbeeldingen verwijdert is mislukt: { $p0 }
refusal-purge-human-only = een persoon moet het opruimen bevestigen. Er is niets verwijderd. Bevestig het in ElektraWatt of met ew project assets purge op de opdrachtregel.
# Update from library of the damaged library copies: the refusals of ew-api's own.
refusal-update-copies-no-library = geen bibliotheek op deze computer heeft een leesbare versie van { $p0 }. Er is niets geschreven.
refusal-update-copies-misfit = de bibliotheekversies van de beschadigde kopieën passen niet bij het project. Er is niets geschreven.
refusal-update-copies-locked = een andere sessie heeft het project open. Er is niets geschreven.
refusal-update-copies-read-only = het project kan alleen als alleen-lezen worden geopend, om een andere reden dan de beschadigde bibliotheekkopieën. Er is niets geschreven.
refusal-update-copies-findings = het project is alleen-lezen vanwege andere integriteitsbevindingen. Er is niets geschreven.
refusal-update-copies-save = het bijwerken kon niet worden weggeschreven: { $p0 }
saveerr-read-only = het project is alleen-lezen
saveerr-lock-lost = het project is ergens anders geopend om te bewerken
saveerr-external = het project is op schijf gewijzigd
saveerr-failed = een bestand kon niet worden geschreven. Op schijf is niets gewijzigd.
saveerr-incomplete = het opslaan is onvolledig. Het wordt voltooid als het project weer wordt geopend.
saveerr-pending = een eerdere opslag is nog onvolledig
saveerr-generation-limit = dit project heeft het maximale aantal keren opslaan bereikt. Gebruik Opslaan als… om het in een nieuwe map op te slaan.
saveerr-other = het project kon niet worden geschreven
props-position-number = Typ een ventielpositie, zoals 2.
props-position-no-terminal = Het ventiel staat niet op een ventieleiland. Plaats het in het apparaatkader van een ventieleiland, of gebruik Ventiel toevoegen in het menu van het ventieleiland.
props-supply-no-mark = Het punt heeft geen voedingsmarkering. Klik er met rechts op en kies eerst Binnenkomende voeding markeren…
refusal-layout-length = Typ een lengte in millimeters, zoals 158.5.
refusal-variant-no-part = Het apparaat heeft geen artikel met varianten.
refusal-variant-unknown = { $p0 } heeft geen variant { $p1 }. Kies er een uit de lijst.
refusal-length-no-holder = Er is geen lengte ingesteld. Een brug, een kabelader en een stuk dat meerdere draden delen, kunnen geen eigen lengte hebben. Selecteer alleen draden.
refusal-end-no-holder = Het einde van deze draad kan niet worden ingesteld, omdat elke verbinding van de draad met een andere draad wordt gedeeld.
refusal-end-treatment-unknown = { $p0 } is geen afwerking. Kies adereindhuls, twin-adereindhuls, ringkabelschoen of kaal.
refusal-end-part-unknown = Het project heeft geen artikel { $p0 } voor een adereindhuls of ringkabelschoen. Kies er een uit de lijst.
refusal-gland-part-unknown = Het project heeft geen wartelartikel { $p0 }. Kies een wartel met Artikel kiezen…
fill-not-no-part = nog geen artikel. Kies er een met Artikel kiezen…
fill-not-stated = de montage van artikel { $p0 } is niet opgegeven. Vul Montage op in bij Artikelen.
fill-not-otherwise = { $p0 }, niet op een rail
refusal-layout-length-comma = Typ een lengte in millimeters, zoals 158,5.
refusal-layout-lengths-two = Typ twee lengtes in millimeters, zoals 40, 740.
refusal-layout-hole-row = Die rij is geen gat van het patroon.
refusal-layout-lengths-two-comma = Typ twee lengtes in millimeters, zoals 40; 740.
refusal-layout-lengths-three = Typ drie lengtes in millimeters, zoals 10, 20, 0.
refusal-layout-lengths-three-comma = Typ drie lengtes in millimeters, zoals 10; 20; 0.
refusal-layout-length-above-zero = Typ een lengte groter dan 0 mm.
refusal-layout-tube-no-port = De slang eindigt niet op een poort waaraan het medium kan worden gedefinieerd.
refusal-layout-device-no-fluid-port = Het apparaat heeft geen fluïdpoort waaraan het medium kan worden gedefinieerd.
refusal-input-pressure = “{ $p0 }” is geen druk. Typ een waarde in bar, zoals 6. Een vacuüm ligt onder nul, zoals -0,9.
refusal-layout-medium-not-here = Hier is geen medium gedefinieerd. Het medium komt door de ventielen. Verwijder het bij de persluchtvoeding waar het vandaan komt.
refusal-layout-medium-choose = Kies een van de media van het project.
refusal-layout-placement-gone = De plaatsing staat niet meer in het project.
refusal-layout-carrier-gone = De drager staat niet meer in het project.
refusal-layout-page-gone = De pagina staat niet meer in het project.
refusal-layout-choose-flip = Kies Normal of Flipped.
refusal-layout-choose-angle = Kies 0°, 90°, 180° of 270°.
refusal-layout-choose-yes-no = Kies ja of nee.
refusal-layout-choose-hinge = Kies Links of Rechts.
refusal-layout-choose-corner = Kies de hoek waarvandaan de gaten gemeten worden, of de standaard van het project.
surface-alike = { $p0 } ({ $p1 })
surface-datum-project = Standaard van het project: { $p0 }
refusal-layout-choose-labels = Kies Kenmerken, Positienummers, Beide of Kenmerken of nummers.
refusal-layout-choose-label-mode = Kies Afgekort of Volledig.
refusal-layout-row-not-here = Deze rij kan hier niet worden gewijzigd.
refusal-layout-placement-no-part = { $p0 } gebruikt artikel { $p1 } niet. Kies in deze rij een van de artikelen van het apparaat, of gebruik Artikel vervangen… in het menu van deze plaatsing.
refusal-layout-no-rail-part = Het project heeft geen railartikel { $p0 }. Kies er een uit de lijst.
refusal-layout-no-duct-part = Het project heeft geen kabelgootartikel { $p0 }. Kies er een uit de lijst.
refusal-layout-surface-gone = Dat montagevlak bestaat niet meer. Kies er een uit de lijst.
refusal-layout-no-surface = Het project heeft geen montagevlak { $p0 }. Kies er een uit de lijst.
refusal-layout-surface-many = Meer dan één montagevlak heet { $p0 }. Kies er een uit de lijst.
refusal-layout-surface-first = Kies eerst het montagevlak.
find-field-function-text = Functietekst
find-field-tag = Kenmerk
find-field-property = Eigenschap
find-field-title = Titel
find-field-description = Omschrijving
find-field-process-tag = Proceskenmerk
find-field-part-number = Artikelnummer
# Why a search cannot run, in words, never the parser's own text.
find-error-regex = De reguliere expressie is niet bruikbaar. Controleer de haakjes, herhalingen en escapetekens, of maak de expressie eenvoudiger.
find-error-too-long = De reguliere expressie is langer dan { $p0 } tekens
# Find's page, Go to page and every other place a folio names no page.
error-no-folio = Geen pagina heeft het folio “{ $p0 }”.
find-fixed-frozen-tail = het getoonde kenmerk eindigt niet op zijn vastgezette tekst
find-fixed-derived = het kenmerk is berekend. Wijzig de nummering of zet het kenmerk vast.
find-fixed-quantity = dit is een grootheid. Bewerk deze in Eigenschappen.
find-fixed-library-copy = dit is een kopie van een bibliotheekartikel. Werk deze bij vanuit de bibliotheek.
find-fixed-prefix = de treffer bevat een deel van het structuurvoorvoegsel of het achtervoegsel :cp. Wijzig de structuur.
find-fixed-key = de treffer bevat een deel van de sleutel van de eigenschap. Bewerk deze in Eigenschappen.
find-fixed-merge = de vervanging zou aan de tekst ernaast vastzitten. Bewerk deze in Eigenschappen.
table-no-record = geen record van deze soort
table-define-alone = een potentiaal zonder definitie kan alleen op de eigen rij worden gedefinieerd
refusal-potential-unnamed = Geef deze potentiaal eerst een naam of een type, zoals 24V of L+.
refusal-potential-voltage = “{ $p0 }” is geen spanning. Typ een getal en V, zoals 24 V DC.
table-reason-derived = berekend
table-reason-generated = gegenereerd
table-reason-no-command = niet te wijzigen in deze tabel
table-reason-end-outside = buiten het project gemaakt
table-reason-end-shared = elke verbinding van deze draad wordt met een andere draad gedeeld
table-reason-property-grid = bewerk in het eigenschappenraster
table-reason-window = bewerk in het venster
table-same-record = hetzelfde record als rij { $p0 }
table-same-bridge = dezelfde brug als rij { $p0 }
table-gesture-edit = bewerken
table-gesture-fill-down = omlaag vullen
table-gesture-pattern-fill = patroon vullen
table-gesture-paste = plakken
table-gesture-clear = wissen
table-row-pages = pagina
table-rows-pages = pagina's
table-row-devices = apparaat
table-rows-devices = apparaten
table-row-connections = verbinding
table-rows-connections = verbindingen
table-row-strips = klem
table-rows-strips = klemmen
table-row-cables = ader
table-rows-cables = aders
table-row-plc = kanaal
table-rows-plc = kanalen
table-row-bus = poort
table-rows-bus = poorten
table-row-tubes = slang
table-rows-tubes = slangen
table-row-media = medium
table-rows-media = media
table-row-air = rij
table-rows-air = rijen
table-row-actuators = actuator
table-rows-actuators = actuatoren
table-row-potentials = potentiaal
table-rows-potentials = potentialen
table-row-ips = onderbrekingspunt
table-rows-ips = onderbrekingspunten
table-row-structure = structuurknooppunt
table-rows-structure = structuurknooppunten
table-row-parts = artikel
table-rows-parts = artikelen
table-row-blocks = rapportblok
table-rows-blocks = rapportblokken
table-row-unplaced = ongeplaatst apparaat
table-rows-unplaced = ongeplaatste apparaten
table-row-macros = macro
table-rows-macros = macro's
table-row-libraries = bibliotheekitem
table-rows-libraries = bibliotheekitems
table-row-messages = bevinding
table-rows-messages = bevindingen
hint-address-profibus = PROFIBUS DP: het stationsadres, 0 tot en met 126, zoals 3. Gebruik TBD als het nog niet bekend is.
hint-address-profinet = PROFINET: de apparaatnaam, een spatie en het IP-adres, zoals plc1 192.168.0.1. Gebruik TBD als het nog niet bekend is.
hint-address-ethercat = EtherCAT: pos en de positie na de koppelaar, of alias en de alias, zoals pos 2. Gebruik TBD als het nog niet bekend is.
hint-address-io-link = IO-Link: port en de poort van de master, zoals port 3. Gebruik TBD als het nog niet bekend is.
hint-address-other = Het adres in de notatie van de bus. Gebruik TBD als het nog niet bekend is, en laat leeg voor geen adres.
badge-source-missing = Alleen in dit project
badge-deprecated = Verouderd
badge-local-fork = Lokale afsplitsing
reason-part-edit-target = Selecteer een apparaat met een artikel, of een artikel in de navigator Bibliotheken
reason-part-no-manufacturer = Een artikel heeft een fabrikant nodig
reason-part-no-number = Een artikel heeft een artikelnummer nodig
reason-part-unit = Kies de eenheid: piece, m of set
reason-part-unchanged = Het artikel heeft geen wijzigingen om op te slaan
error-part-tech-key = “{ $p0 }” is geen naam voor een technische waarde
error-part-tech-unit = “{ $p0 }” is geen waarde in { $p1 }. Geef de waarde op in { $p1 }, zoals 7,5 of 7,5 k{ $p1 }.
error-part-tech-twice = { $p0 } is twee keer opgegeven
replace-moves = { $p0 } schuiven tot { $p1 } op langs de rail om plaats te maken.
replace-leaves-rail = { $p0 } wordt van de rail gehaald en komt bij de ongeplaatste apparaten. De rest blijft staan.
replace-keeps-face = { $p0 } blijft op zijn plaats op { $p1 }.
replace-leaves-face = { $p0 } wordt van { $p1 } gehaald en komt bij de ongeplaatste apparaten.
replace-block-leaves-rail = { $p0 } van { $p1 } wordt met het toegevoegde artikel van de rail gehaald. { $p1 } blijft staan.
replace-block-leaves-face = { $p0 } van { $p1 } wordt met het toegevoegde artikel van { $p2 } gehaald. { $p1 } blijft staan.
replace-block-leaves-rail-too = { $p0 } van { $p1 } wordt samen met { $p1 } van de rail gehaald.
replace-block-leaves-face-too = { $p0 } van { $p1 } wordt samen met { $p1 } van { $p2 } gehaald.
replace-layout-same = Op de layout verschuift niets.
replace-size = { $p0 }: { $p1 } → { $p2 }
replace-pins-elsewhere = Op de rail verschuift niets. De aansluitingen van { $p0 } zitten op een andere plaats.
replace-overlaps = { $p0 } overlapt { $p1 }.
replace-bracket-overlaps = Een eindsteun van { $p0 } overlapt { $p1 }.
replace-past-end = { $p0 } komt voorbij het einde van { $p1 } te staan.
replace-check-reports = De controle meldt dan { $p0 }.
part-cabinet-keeps = { $p0 } behoudt de maten waarmee de kast is ingesteld. Gebruik Kast wijzigen… om de huidige maten van het artikel over te nemen.
enclosure-part-door-kept = { $count ->
        [one] { $door } behoudt maat en plaats. De nieuwe kast heeft 1 deur.
       *[many] { $door } behoudt maat en plaats. De nieuwe kast heeft { $n } deuren.
    }
cabinet-size-not-known = Niet bekend
enclosure-part-plate-keeps = Voor { $p0 } is geen montageplaat opgegeven. De montageplaat behoudt maat ({ $p1 } × { $p2 } mm) en plaats.
# Een plaat of een deur buiten de omtrek van de nieuwe kast: het vlak, dan zijn zijden zoals hieronder ("10 mm voorbij de
# rechterkant en 20 mm voorbij de bovenkant").
enclosure-part-stands-out = { $p0 } komt dan { $p1 } van de nieuwe kast.
enclosure-part-past-left = { $p0 } mm voorbij de linkerkant
enclosure-part-past-right = { $p0 } mm voorbij de rechterkant
enclosure-part-past-top = { $p0 } mm voorbij de bovenkant
enclosure-part-past-bottom = { $p0 } mm voorbij de onderkant
enclosure-part-past-and = {" en "}
cabinet-part-differs = Het artikel heeft nu andere maten. Gebruik Kast wijzigen… om die over te nemen.
# De link van de rij Kast, genoemd naar de opdracht die hij uitvoert; onder de maten waar hij ze ernaast zou afkappen.
cabinet-change = Kast wijzigen…
replace-ways-stale = { $count ->
        [one] De route van 1 draad klopt niet meer waar iets verschuift. Gebruik Routeren om een nieuwe te maken.
       *[many] De routes van { $n } draden kloppen niet meer waar iets verschuift. Gebruik Routeren om nieuwe te maken.
    }
replace-lengths-approximate = De draadlengtes in de lijsten zijn bij benadering tot Routeren opnieuw is uitgevoerd.
replace-added-stays = { $p0 } blijft op { $p1 }.
replace-added-off = { $p0 } wordt verwijderd.
replace-added-off-one = { $p0 } wordt verwijderd, samen met { $p1 }, dat niet getekend is.
replace-added-off-many = { $p0 } wordt verwijderd, samen met { $p1 }, die niet getekend zijn.
replace-added-function = { $p0 } { $p1 }
replace-added-many-stays = { $p0 } op { $p1 } apparaten: blijft.
replace-added-many-off = { $p0 } op { $p1 } apparaten: wordt verwijderd.
replace-added-many-some = { $p0 } op { $p1 } apparaten: { $p2 } van de { $p1 } verwijderd.
replace-added-all-stays = { $p0 } op { $p1 }, { $p2 } in totaal: ze blijven.
replace-added-all-off = { $p0 } op { $p1 }, { $p2 } in totaal: worden verwijderd.
replace-added-all-some = { $p0 } op { $p1 }, { $p2 } in totaal: { $p3 } van de { $p2 } verwijderd.
replace-added-devices = { $count ->
        [one] 1 apparaat
       *[many] { $n } apparaten
    }
replace-added-named = Het staat bij { $p0 } onder Verwante artikelen.
replace-added-unnamed = Het is handmatig toegevoegd en staat ook niet bij { $p0 }. Controleer of het past.
replace-added-came-with = Het staat bij { $p0 } onder Verwante artikelen, maar niet bij { $p1 }.
replace-added-came-with-check = Het staat bij { $p0 } onder Verwante artikelen, maar niet bij { $p1 }. Controleer of het past.
replace-added-held-drawn = Op { $p2 } staat { $p1 } van { $p0 }. Verwijder eerst dat symbool.
replace-added-held-wired = Op { $p1 } van { $p0 } zit { $p2 }. Verwijder dat eerst.
replace-added-held-more = { $count ->
        [one] Het blijft op nog 1 apparaat, waar een functie ervan getekend of bedraad is.
       *[many] Het blijft op nog { $n } apparaten, waar een functie ervan getekend of bedraad is.
    }
replace-lead-values = { $count ->
        [one] 1 waarde van het artikel verandert
       *[many] { $n } waarden van het artikel veranderen
    }
replace-lead-drawn-anew = Het wordt op de pagina's opnieuw getekend
replace-lead-drawn-kept = Het blijft op de pagina's getekend zoals het was
replace-lead-stays = { $count ->
        [one] 1 toegevoegd artikel blijft
       *[many] { $n } toegevoegde artikelen blijven
    }
replace-lead-levels = { $count ->
        [one] 1 klem krijgt andere etages
       *[many] { $n } klemmen krijgen andere etages
    }
replace-lead-pins = { $count ->
        [one] De aansluitingen van 1 apparaat zitten op een andere plaats
       *[many] De aansluitingen van { $n } apparaten zitten op een andere plaats
    }
replace-lead-sizes = { $count ->
        [one] 1 maat van de kast verandert
       *[many] { $n } maten van de kast veranderen
    }
replace-lead-faults = { $count ->
        [one] 1 item past niet op de layout
       *[many] { $n } items passen niet op de layout
    }
replace-lead-notes = { $count ->
        [one] 1 ander punt bij de draden om na te kijken
       *[many] { $n } andere punten bij de draden om na te kijken
    }
replace-lead-lengths = De draadlengtes in de lijsten zijn bij benadering tot Routeren is uitgevoerd
replace-lead-gives-one = { $p0 } krijgt { $p1 }
replace-lead-gives = { $count ->
        [one] 1 apparaat krijgt { $part }
       *[many] { $n } apparaten krijgen { $part }
    }
replace-lead-takes-off = { $count ->
        [one] 1 toegevoegd artikel wordt verwijderd
       *[many] { $n } toegevoegde artikelen worden verwijderd
    }
replace-lead-wires = { $count ->
        [one] 1 draad krijgt een andere doorsnede of kleur
       *[many] { $n } draden krijgen een andere doorsnede of kleur
    }
replace-lead-ways = { $count ->
        [one] 1 draad heeft geen route tot Routeren is uitgevoerd
       *[many] { $n } draden hebben geen route tot Routeren is uitgevoerd
    }
replace-lead-moves = { $count ->
        [one] 1 item verschuift op de layout
       *[many] { $n } items verschuiven op de layout
    }
replace-lead-leaves = { $count ->
        [one] 1 item wordt van zijn plaats op de layout gehaald
       *[many] { $n } items worden van hun plaats op de layout gehaald
    }
replace-lead-rows = { $count ->
        [one] 1 regel van de stuklijst verandert
       *[many] { $n } regels van de stuklijst veranderen
    }
part-added-kept = { $count ->
        [one] Toegevoegde artikelen die al op apparaten zitten, worden niet gewijzigd. 1 apparaat heeft { $block }, dat niet meer bij { $part } staat. Gebruik Artikel vervangen… op een apparaat om het te verwijderen.
       *[many] Toegevoegde artikelen die al op apparaten zitten, worden niet gewijzigd. { $n } apparaten hebben { $block }, dat niet meer bij { $part } staat. Gebruik Artikel vervangen… op een apparaat om het te verwijderen.
    }
part-bom-cell = { $p0 } { $p1 }
part-bom-between = {" · "}
part-bom-change = { $p0 }: { $p1 } → { $p2 }
part-bom-changes-between = {"; "}
part-choose-lacks = Geen { $p0 } opgegeven, dus { $p1 } kan het niet gebruiken.
error-part-pin-cell = “{ $p0 }” bevat meer dan één aansluiting. Typ één aansluitingsnaam in een cel, zonder spaties of komma's (1/L1, 13).
error-part-piece-half-named = Deel { $p0 } heeft { $p1 } van de { $p2 } aansluitingen benoemd. Benoem ze allemaal, of geen.
error-part-manufacturer = Er is geen fabrikant “{ $p0 }”. Kies er een uit de lijst.
error-part-kind = “{ $p0 }” is geen artikelsoort
error-part-accessory-kind-word = “{ $p0 }” is geen soort toebehoren. Kies end_plate, partition, cover of marker, of laat het leeg.
error-part-category = Een categorie moet drie niveaus hebben: categorie/groep/definitie
error-part-internal = Het artikel is door een interne fout niet gewijzigd
error-part-bus-symbol = Het symbool “{ $p0 }” staat in geen enkele bibliotheek
error-part-bus-symbol-library = De bibliotheek van het symbool “{ $p0 }” is niet te lezen
error-part-cable-marking = “{ $p0 }” is geen manier om aders te merken
error-part-levels = “{ $p0 }” is geen geldig aantal etages. Typ een getal van 1 tot en met { $p1 }.
error-part-level-clamp = De aansluitingen van een etage heten altijd a en b. Dit kan niet worden gewijzigd.
error-part-piece-what = “{ $p0 }” is geen van de soorten deel
error-part-piece-symbol = “{ $p0 }” is geen van de symbolen van deze soort deel
error-part-terminal-kind = “{ $p0 }” is geen busknooppunt en geen multipol
error-part-terminal-solenoids = “{ $p0 }” is geen aantal magneetspoelen per positie. Kies één of twee.
error-part-terminal-plug = Met { $p0 } posities heeft magneetspoel { $p1 } stekkerpen { $p2 } nodig. Een stekker heeft hoogstens { $p3 } pennen.
error-part-field = Het blad van een artikel heeft geen veld { $p0 }
macro-pages-copy = De pagina’s van de macro konden door een interne fout niet worden gekopieerd
macro-pages-none = Een paginamacro heeft minstens één pagina nodig
macro-pages-not-drawn = Een pagina van de macro is geen getekende pagina van dit project
macro-pages-twice = Een pagina staat er twee keer
macro-pages-grid = De pagina’s van een paginamacro moeten hetzelfde verbindingsraster hebben
macro-spec-origin = Het ankerpunt ligt buiten het tekenbare bereik
macro-spec-variable-twice = De variabele “{ $p0 }” is twee keer gedefinieerd
macro-spec-binding-record = Een variabele is gebonden aan een item dat niet in de macro staat
macro-spec-binding-field = Een variabele is gebonden aan een veld dat zijn item niet heeft
macro-spec-group-member = Een groep bevat een item dat niet in de macro staat
macro-spec-group-include = “{ $p0 }” is geen ja-of-nee-variabele
macro-spec-set-twice = De waardenset “{ $p0 }” is twee keer gedefinieerd
macro-spec-set-variable = Er is geen variabele “{ $p0 }”
macro-spec-version = De versie { $p0 } van de macro kan niet verder worden opgehoogd
# een nieuw artikel en zijn businterfaces, gemaakt in de artikeleditor (Bewerken ▸ Nieuw artikel…).
error-part-bus-interface = Een interface heeft een naam nodig, zoals X1 of DP
error-part-bus-system = “{ $p0 }” is geen bussysteem. Kies er een uit de lijst.
error-part-bus-role = “{ $p0 }” is geen poortrol. Kies er een uit de lijst.
error-part-bus-ports = “{ $p0 }” is geen aantal poorten. Typ een geheel getal van 1 tot en met { $p1 }, zoals 8.
error-part-bus-termination = “{ $p0 }” is geen stand van een afsluitschakelaar. Kies aan, uit of geen.
error-part-bus-twice = Interface { $p0 } staat er twee keer. Geef elke rij een eigen interface of poortlabel.
error-part-new-id = Het nieuwe artikel kon niet worden gemaakt. Probeer het opnieuw.
error-part-exists = { $p1 } { $p0 } staat al in Mijn artikelen of in dit project. Open het in de lijst, of geef het nieuwe artikel een ander artikelnummer.
error-part-library = { $p0 } kon niet worden geschreven: { $p1 }
error-part-library-gone = Een bibliotheek waarin het artikel wordt opgeslagen, staat niet meer bij uw bibliotheken. Voeg die opnieuw toe in de navigator Bibliotheken en sla daarna opnieuw op.
error-part-no-my-parts = Het artikel kan niet worden opgeslagen, omdat er geen project open is en Mijn artikelen hier niet kan worden gemaakt. Open een project om het artikel daarin op te slaan.
error-part-document-title = Geef dit document een titel.
error-part-document-address = Typ het webadres van dit document, of verwijder het.
error-part-document-scheme = Een webadres begint met http:// of https://.
error-part-document-user = Een webadres bevat hier geen gebruikersnaam of wachtwoord.
error-part-document-no-my-parts = Mijn artikelen kan hier niet worden gemaakt, dus de bestanden van dit artikel kunnen niet worden bewaard. Verwijder ze om het artikel in dit project op te slaan.
error-part-keep-no-my-parts = Mijn artikelen kan hier niet worden gemaakt, omdat dit venster er geen map voor heeft. Het artikel blijft in dit project.
error-part-other-version-held = Dit project bevat versie { $p1 } van { $p0 }, en de bibliotheek heeft { $p2 }. Werk het eerst bij vanuit de navigator Bibliotheken en sla daarna opnieuw op.
error-part-keep-not-made = Mijn artikelen kan niet worden gemaakt in { $p0 } ({ $p1 }). Het artikel blijft in dit project. Controleer of de map bereikbaar en beschrijfbaar is en bewaar het artikel daarna opnieuw.
error-part-names-unknown = Het verwijst naar een artikel dat niet in dit project en niet in uw bibliotheken staat. Kies dat artikel opnieuw in het veld.
error-part-take-back-failed = Deze opslag kon niet ongedaan worden gemaakt in { $p0 }. Daar staan nu: { $p1 }. Open of verwijder ze daar.
reason-part-symbol-unsaved = Sla het symbool eerst op in een bibliotheek
reason-part-not-own = Dit artikel staat niet in uw artikelbibliotheek. Alleen eigen artikelen kunnen eruit worden verwijderd.
# de PLC-sectie van een nieuw artikel.
error-part-plc-role = “{ $p0 }” is geen PLC-rol. Kies station of module.
error-part-plc-kind = “{ $p0 }” is geen kanaalsoort. Kies er een uit de lijst.
error-part-plc-kind-missing = Kies de soort van de kanalen
error-part-plc-count = “{ $p0 }” is geen aantal kanalen. Typ een geheel getal van 1 tot en met { $p1 }, zoals 8.
error-part-plc-count-missing = Typ hoeveel kanalen het artikel heeft, zoals 8
error-part-plc-supply = Een voeding heeft een L+-aansluiting en een M-aansluiting. Vul beide in, of geen van beide.
error-part-plc-supply-pairs = Er zijn { $p0 } L+-aansluitingen en { $p1 } M-aansluitingen. Vul één M-aansluiting in, of één voor elke L+-aansluiting.
error-part-plc-pin = “{ $p0 }” bevat geen aansluiting voor kanaal { $p1 }. Schrijf de aansluiting van kanaal n met accolades, zoals {"{"}n+1{"}"} of X2:{"{"}n+1{"}"}.
error-part-plc-pin-twice = { $p0 } zou de aansluiting van twee kanalen zijn. Elk kanaal heeft een eigen aansluiting nodig.
error-part-plc-slots = “{ $p0 }” is geen lijst van slots. Typ getallen en reeksen, zoals 1-8, 10.
error-part-plc-max = “{ $p0 }” is geen aantal modules. Typ een geheel getal, zoals 32.
error-part-plc-kind2-way = De tweede soort moet een andere zijn dan de eerste. Kies DI, DO, AI, AO of teller.
# An image over the pixel limit that an earlier build took in is kept at open, not drawn, and named.
banner-image-not-drawn = De afbeelding op folio { $p0 } is { $p1 } × { $p2 } pixels. Dat is te groot om te tekenen. Verklein de afbeelding en voeg die opnieuw toe.
banner-image-not-drawn-folios = De afbeelding op folio's { $p0 } is { $p1 } × { $p2 } pixels. Dat is te groot om te tekenen. Verklein de afbeelding en voeg die opnieuw toe.
banner-logo-not-drawn = Het bedrijfslogo is { $p0 } × { $p1 } pixels. Dat is te groot om te tekenen. Verklein het en voeg het opnieuw toe.
saveerr-external-collisions = de wijziging op schijf conflicteert met uw bewerkingen. Kies eerst uw versie of die op schijf.
saveerr-external-unreadable = het project op schijf is gewijzigd en kan niet worden gelezen. Uw bewerkingen blijven bewaard.
reason-cores-no-wires = Selecteer de draden die de aders van de kabel worden
reason-cores-no-cable = Het project heeft nog geen kabel. Maak er eerst een.
error-cores-too-few = { $p0 } heeft { $p1 } vrije aders voor { $p2 } draden. Selecteer minder draden, of kies een andere kabel.
error-cable-type = “{ $p0 }” is geen kabeltype. Schrijf het als 3G1.5 of 4x0.75, of vul het artikelnummer van een kabel in.
error-cable-core-unknown = De kabel heeft geen ader { $p0 }. De aders zijn { $p1 }.
error-cable-core-twice = Ader { $p0 } is aan twee draden toegewezen. Wijs aan elke draad een eigen ader toe.
error-cable-core-not-in-type = Ader { $p0 } heeft nog een draad, maar { $p1 } heeft die ader niet. Wijs aan de draad een ader van het type toe ({ $p2 }) of geen.
symbol-items-limit = Het symbool heeft meer dan { $p0 } tekenelementen of aansluitpunten. Dat is het maximum voor een symbool.
symbol-input-version = Dit formaat voor symboolontwerp wordt niet ondersteund.
symbol-invalid-key = Gebruik een sleutel met letters, cijfers, punten, koppeltekens of onderstrepingstekens: { $p0 }.
symbol-key-required = Geef het symbool een sleutel.
symbol-unknown-member = Het symbool bevat een veld dat in deze versie niet wordt ondersteund: { $p0 }. Verwijder of hernoem het voordat u opslaat.
symbol-export-exists = Er bestaat al een bestand met deze naam. Kies een andere naam.
symbol-invalid-version = Voer een versie in als hoofdversie.subversie.patch: { $p0 }.
symbol-name-required = Geef het symbool een naam: { $p0 }.
symbol-provenance-required = Voeg een licentie en bron toe voor { $p0 }.
symbol-grid-unsupported = Kies het standaardraster van 4 mm of het raster van 2,65 mm voor { $p0 }.
symbol-cp-off-grid = Aansluitpunt { $p0 } ligt buiten het verbindingsraster. Verplaats het naar het raster voordat u opslaat.
symbol-cp-mapping = Aansluitpunt { $p0 } vereist een uniek, passend functieaansluitpunt.
symbol-cp-direction = Kies een uitgaande richting voor aansluitpunt { $p0 }.
symbol-slot-pin = De aanduidingstekst verwijst naar een ontbrekend aansluitpunt: { $p0 }.
symbol-anchor-slot = Het anker verwijst naar een ontbrekend tekstvak in { $p0 }.
symbol-graphic-invalid = Grafisch element { $p0 } is leeg of gebruikt een niet-ondersteund tekentype.
symbol-geometry-limit = De symboolgeometrie overschrijdt de toegestane coördinaten of complexiteit.
symbol-slot-arrangement = Tekstindeling { $p0 } verwijst naar een ontbrekend tekstvak.
symbol-function-changed = De instelling Functie is in de bibliotheek van het symbool gewijzigd. Kies de functie opnieuw voordat u opslaat.
symbol-function-required = Kies eerst een functie, zoals een contact, een spoel of een apparaatkader.
symbol-input-object = Het symbooldocument is ongeldig.
symbol-import-review = Controleer de geïmporteerde geometrie, verbindingen en bronvoorwaarden voordat u opslaat.
symbol-graphics-required = Teken ten minste één grafisch element voordat u opslaat.
symbol-link-duplicate = Koppelingspunt { $p0 } moet een unieke naam hebben.
symbol-extra-variants = Opgeslagen alternatieve tekeningen moeten afzonderlijk worden gecontroleerd. Maak eerst een kopie van de gewenste tekening.
symbol-qet-review = De QElectroTech-lezer heeft beperkingen bij de conversie gemeld. Vergelijk het concept vóór gebruik met de bron.
eplan-archive-invalid = Het EPLAN-archief is beschadigd, versleuteld of niet ondersteund.
eplan-archive-method = Deze compressiemethode wordt niet ondersteund.
eplan-binary-unsupported = Deze binaire EPLAN-bibliotheek of macro wordt niet ondersteund. Exporteer een PXF XML-macro of artikel-XML vanuit EPLAN.
eplan-xml-invalid = De EPLAN-XML is ongeldig of bevat niet-toegestane declaraties.
eplan-geometry-invalid = De EPLAN-tekening bevat ongeldige coördinaten.
eplan-pxf-version = Deze EPLAN PXF-versie wordt niet ondersteund. De ondersteunde revisie is 1.23.
eplan-no-symbols = Er is geen ondersteunde symbooltekening of verbindingssjabloon gevonden.
eplan-format-unsupported = Dit EPLAN-documenttype wordt niet ondersteund.
symbol-function-connections = De functie bevat een ongeldige interne verbinding. Controleer de aansluitingsindexen en het verbindingstype.
symbol-function-semantics = Niet-ondersteunde elektrische functiegegevens: { $p0 }. Kies een ondersteunde functie of corrigeer de verbindingsgegevens voor het opslaan.

eplan-slk-invalid = De database van de symboolbibliotheek is beschadigd of heeft een niet-ondersteunde recordlayout.
eplan-slk-version = Deze versie van de EPLAN-symboolbibliotheekdatabase wordt niet ondersteund.
eplan-slk-encoding = Dit oudere SLK-bestand heeft een niet-ondersteunde tekstcodering. UTF-16- en UTF-8-bestanden worden ondersteund.
eplan-slk-companion = Bewaar het SLK-bestand naast de volledige .sdb-map en open het opnieuw. Een vereiste tekentabel ontbreekt.
eplan-slk-record-unsupported = De database van de symboolbibliotheek bevat een niet-ondersteunde recordcodering.
eplan-slk-folder-name = Het SLK-bestand verwijst niet naar een eigen databasemap. Dat moet een map naast het SLK-bestand zijn, met een naam die op .sdb eindigt.
eplan-slk-link = “{ $p0 }” is een koppeling. De database van een SLK-bestand kan niet via een koppeling worden gelezen.
dxf-no-unit = De tekening heeft geen eenheid. Kies de eenheid waarin de tekening is gemaakt.
dxf-no-blocks = de tekening heeft geen blok met een naam om een symbool van te maken
dxf-no-page = Het project heeft geen getekende pagina { $p0 }.
dxf-outline-empty = { $p0 } bevat geen lijnen om een contour van te maken.

# A date typed in the project's date format.
refusal-input-date = “{ $p0 }” is geen datum. Typ de datum als { $p1 }.

# The Libraries pane's states and its Update button in words.
library-state-current = Actueel
library-state-update = Update beschikbaar ({ $p0 })
error-part-pin-gives-return = { $p0 } voert { $p1 }, een retour van 0 V. Typ 0 V, of zet Potentiaal op de juiste geleider.
error-part-pin-gives-current = { $p0 } voert { $p1 }, en dat is { $p2 }, maar er is { $p3 } getypt. Typ de spanning als { $p2 }, of zet Potentiaal op de juiste geleider.
error-part-pin-unknown = Het artikel heeft geen aansluiting { $p0 }
error-part-pin-name = Vul de naam van de aansluiting in zoals die op het apparaat staat, bijvoorbeeld 13 of L+
error-part-pin-role = { $p0 } is geen potentiaal die een aansluiting kan voeren
rack-channel-no-device = Op dit kanaal is nog geen apparaat aangesloten, dus er is nog geen functietekst. Tot die tijd wordt de symboolnaam van het kanaal op de kaart afgedrukt. Vul er een in.
error-cable-section-cores = “{ $p0 }” is geen aantal aders. Typ een geheel getal van 1 tot en met { $p1 }, zoals 3.
error-cable-section-pe = Een kabel met één ader kan niet ook een beschermingsleiding hebben. Vul twee aders of meer in, of zet de beschermingsleiding uit.
error-cable-section-no-csa = De aders hebben geen doorsnede. Typ die in mm², zoals 1,5, of typ een maat zoals AWG20 of 250 kcmil.
error-cable-row-no-size = { $p0 } aders hebben een doorsnede nodig. Vul die in de kolom voor { $p1 } in, of vul bij Gebaseerd op een kabel in die er een heeft.
error-datasheet-not-web = een webadres begint met http:// of https:// en heeft geen spaties
error-cable-section-csa = “{ $p0 }” is geen doorsnede. Typ die in mm², zoals 1,5, of typ een maat zoals AWG20 of 250 kcmil.
error-cable-section-core = Ader { $p0 } heeft een eigen naam nodig (“{ $p1 }”), zoals 1 of BN
error-cable-section-colour = Ader { $p0 }: “{ $p1 }” is geen kleurcode. Typ er een zoals BK, BN of GNYE, of laat het leeg.
part-use-glands = { $count ->
        [one] 1 kabelwartel
       *[many] { $n } kabelwartels
    }
part-use-stock = de werkplaatsvoorraad
part-use-carriers = { $count ->
        [one] 1 rail of kabelgoot
       *[many] { $n } rails en kabelgoten
    }
part-use-connections = { $count ->
        [one] 1 draad of slang
       *[many] { $n } draden en slangen
    }
part-use-places = { $count ->
        [one] 1 andere plek
       *[many] { $n } andere plekken
    }
part-misfit-own-twice = { $p0 } heeft het al als eigen artikel. Een apparaat kan een artikel maar één keer als eigen artikel hebben.
part-misfit-plug = Het is een blindstop voor { $p0 }, maar dit is { $p1 }.
part-misfit-plug-no-size = Er is geen schroefdraad of steekmaat voor opgegeven.

# The navigators' group rows (output::navigators): the bus navigator's nets and ports, the PLC navigator's modules without a station and racks, the sections, the fluid groups.
nav-bus-logical = Logische netten
nav-bus-physical = Fysieke netten
nav-bus-no-net = Poorten zonder net
nav-bus-undrawn = Poorten nog niet getekend
# De cel Staat in van de bustabel: onder welk net de rij van een poort staat.
nav-bus-listed-logical = logisch net
nav-bus-listed-physical = fysiek net
nav-bus-listed-none = geen net
nav-bus-segment = Segment { $p0 }
nav-plc-no-cpu = Modules zonder station
nav-bridges = Bruggen
nav-none = (geen)
nav-unplaced-glands = Wartels
nav-unplaced-gland-mount = wartel { $p0 }
# Een rij van Ongeplaatste apparaten voor een artikelgebruik naast het hoofdartikel: het apparaat, dan het artikel ("-101F1 · EW-GEN-MCB-4 (toegevoegd artikel 2)").
nav-unplaced-part-use = { $p0 } · { $p1 }
nav-front-matter = Voorwerk
nav-section = Sectie { $p0 } - { $p1 }
nav-structure-aspect-function = Functies (=)
nav-structure-aspect-location = Locaties (+)
nav-structure-aspect-functional-assignment = Functietoewijzingen (==)
nav-structure-aspect-installation-site = Installatielocaties (++)
nav-structure-aspect-document-kind = Documentsoorten (&)
nav-structure-aspect-user-defined = Gebruikergedefinieerd (#)
nav-structure-aspect-type = Typen (%)
nav-structure-aspect-unknown = Onbekend aspect
nav-structure-unassigned = Niet toegewezen ({ $p0 })
nav-structure-empty = Leeg
nav-structure-layout-row = Paneellayout — { $p0 }
nav-structure-no-layout-page = Nog geen layoutpagina
nav-structure-meta-layout = Layout
nav-structure-meta-sections-one = 1 sectie
nav-structure-meta-sections = { $p0 } secties
nav-structure-meta-pages-one = 1 pagina
nav-structure-meta-pages = { $p0 } pagina's
nav-structure-meta-devices-one = 1 apparaat
nav-structure-meta-devices = { $p0 } apparaten
nav-structure-meta-join-2 = { $p0 } · { $p1 }
nav-structure-meta-join-3 = { $p0 } · { $p1 } · { $p2 }
nav-structure-meta-join-4 = { $p0 } · { $p1 } · { $p2 } · { $p3 }
nav-rack = Rek { $p0 }
nav-module-slot = slot { $p0 }
nav-module-slot-addresses = slot { $p0 } · { $p1 }
nav-module-drawn-part = { $p0 } van { $p1 } getekend
nav-fluid-terminals = Ventieleilanden
nav-fluid-devices = Fluïdapparaten
nav-fluid-media = Media
# An interruption point's direction (output::navigators::ips; the context menu's choice too).
choice-source = Bron
choice-target = Doel
choice-undirected = Ongericht
ip-direction-unknown = Onbekend
# The Messages pane's severity groups (output::navigators::messages).
messages-group-error = Fouten
messages-group-warning = Waarschuwingen
messages-group-info = Info
# A channel's state in the PLC navigator (output::navigators::plc; the field's choice too).
choice-used = Gebruikt
choice-spare = Reserve
choice-reserved = Gereserveerd
choice-deactivated = Gedeactiveerd
choice-not-fitted = Niet geplaatst
# The words of a choice that a navigator's column also heads by (output::navigators).
choice-bridge-part = Brugartikel
choice-bus = Bus
choice-channel = Kanaal
choice-designation = Aanduiding
choice-device = Apparaat
choice-devices = Apparaten
choice-folio = Folio
choice-function-text = Functietekst
choice-library = Bibliotheek
choice-module = Module
choice-name = Naam
choice-pages = Pagina's
choice-potential = Potentiaal
choice-section = Sectie
choice-shield = Afscherming
choice-station = Station
choice-type = Type

# A library's index, tier and access in the Libraries navigator (output::navigators::libraries; the status bar's Read-only too).
lib-index-fresh = Index actueel
lib-index-rebuilt = Index opnieuw opgebouwd
lib-notes-between = { "; " }
lib-index-failed = Index mislukt: { $p0 }
lib-tier-system = Systeem
lib-tier-community = Gemeenschap
lib-tier-company = Bedrijf
lib-tier-user = Gebruiker
lib-macro-window = Venster
lib-macro-page = Pagina
lib-macro-symbol = Symbool
lib-macro-other = Overig
lib-in-project = In dit project
lib-my-parts = Mijn artikelen
choice-note-company-code = bedrijfscode op { $p0 }
lib-access-writable = Beschrijfbaar
status-bar-read-only = Alleen-lezen

# The names of function kinds by their FnDef category (output::navigators::function_kind), and the spelt-out last entry of a changeover's category.
kind-words-decoration = Decoratie
kind-words-overview = Overzicht
kind-words-black-box = Black box
kind-words-interruption-point = Onderbrekingspunt
kind-words-external-reference = Externe verwijzing
kind-words-earth-connection = Aardverbinding
kind-words-functional-earth-connection = Functionele aardverbinding
kind-words-profibus-connector = PROFIBUS-connector
kind-words-profibus-port = PROFIBUS-poort
kind-words-plug-pin = Stekkerpen
kind-words-terminal-strip-segment = Klemmenstrooksegment
kind-words-feed-through-terminal = Doorgangsklem
kind-words-pe-terminal = PE-klem
kind-words-1p-mcb = 1P-installatieautomaat
kind-words-1p-n-mcb = 1P+N-installatieautomaat
kind-words-1p-manual-switch = 1P-handschakelaar
kind-words-2p-manual-switch = 2P-handschakelaar
kind-words-3p-manual-switch = 3P-handschakelaar
kind-words-no-position-switch = NO-positieschakelaar
kind-words-no-selector-switch = NO-keuzeschakelaar
kind-words-enclosure-heater = Kastverwarming
kind-words-double-acting-cylinder = Dubbelwerkende cilinder
kind-words-magnetic-double-acting-cylinder = Magnetische dubbelwerkende cilinder
kind-words-cushioned-double-acting-cylinder = Gedempte dubbelwerkende cilinder
kind-words-cushioned-magnetic-double-acting-cylinder = Gedempte magnetische dubbelwerkende cilinder
kind-words-single-acting-cylinder = Enkelwerkende cilinder
kind-words-cylinder-sensor-mark = Cilindersensormarkering
kind-words-two-way-process-valve = Tweewegprocesklep
kind-words-5-2-valve = 5/2-ventiel
kind-segment-changeover = wissel
# A function's kind by the generic rule (output::navigators::function_kind): its two category segments joined
# by kind-generic, each by its kind-segment-<segment> text (a Dutch segment carries its own joint).
kind-generic = { $p0 }{ $p1 }
kind-segment-no = NO-
kind-segment-nc = NC-
kind-segment-1p = 1P-
kind-segment-3p = 3P-
kind-segment-cabinet = kast
kind-segment-fixed = vaste{ " " }
kind-segment-contact = contact
kind-segment-coil = spoel
kind-segment-fuse = zekering
kind-segment-lamp = lamp
kind-segment-motor = motor
kind-segment-pushbutton = drukknop
kind-segment-resistor = weerstand
kind-segment-thermostat = thermostaat
kind-segment-transformer = transformator
kind-segment-2p = 2P-
kind-segment-a1a2 = A1A2-
kind-segment-acdc = AC/DC-
kind-segment-adjustable = instelbaar{ " " }
kind-segment-and = AND-
kind-segment-autodrain = automatisch aftappend{ " " }
kind-segment-automatic = automatische{ " " }
kind-segment-closedcentre = midden gesloten{ " " }
kind-segment-cushioned = gedempte{ " " }
kind-segment-cylinder = { "" }
kind-segment-doubleacting = dubbelwerkende{ " " }
kind-segment-exhaustedcentre = midden ontlucht{ " " }
kind-segment-fluid = pneumatisch{ " " }
kind-segment-frl = FRL-
kind-segment-frldetailed = uitgebreide FRL-
kind-segment-generic = algemene{ " " }
kind-segment-lever = hendel
kind-segment-leverdetent = Hendel/vergrendeling-
kind-segment-leverspring = Hendel/veer-
kind-segment-magnetic = magnetische{ " " }
kind-segment-manifold = spruitstuk
kind-segment-manualdrain = handmatig aftappend{ " " }
kind-segment-open = open{ " " }
kind-segment-or = OR-
kind-segment-pnp = PNP-
kind-segment-parallel = parallel
kind-segment-pilotspring = Stuurlucht/veer-
kind-segment-pressure = { "" }
kind-segment-pressurisedcentre = midden belucht{ " " }
kind-segment-profinet = PROFINET-
kind-segment-pushbuttonspring = Drukknop/veer-
kind-segment-quick = snel
kind-segment-relieving = ontluchtende{ " " }
kind-segment-rollerspring = Rol/veer-
kind-segment-sensing = { "" }
kind-segment-solenoidsolenoid = Magneetspoel/magneetspoel-
kind-segment-solenoidspring = Magneetspoel/veer-
kind-segment-solenoidspringno = Magneetspoel/veer-NO-
kind-segment-standard = { "" }
kind-segment-supply = lucht
kind-segment-bulkhead = schotdoorvoer
kind-segment-busport = buspoort
kind-segment-check = terugslagklep
kind-segment-coupling = koppeling
kind-segment-distributor = verdeler
kind-segment-drain = condensaataftap
kind-segment-ejector = ejector
kind-segment-emergencystop = noodstop
kind-segment-exhaust = ontluchting
kind-segment-filter = filter
kind-segment-gauge = manometer
kind-segment-gripper = grijper
kind-segment-ip = onderbrekingspunt
kind-segment-lubricator = olievernevelaar
kind-segment-manualswitch = handschakelaar
kind-segment-mcb = installatieautomaat
kind-segment-oneway = eenrichtingssmoorventiel
kind-segment-onoffvalve = afsluiter
kind-segment-plug = blindstop
kind-segment-powersupply = voeding
kind-segment-pressureswitch = drukschakelaar
kind-segment-proximitysensor = naderingsschakelaar
kind-segment-quickexhaust = snelontluchtingsventiel
kind-segment-rcd = aardlekschakelaar
kind-segment-regulator = drukregelaar
kind-segment-reservoir = drukvat
kind-segment-rodless = stangloze cilinder
kind-segment-semirotary = zwenkaandrijving
kind-segment-serviceunit = verzorgingseenheid
kind-segment-shuttle = wisselventiel
kind-segment-silencer = geluiddemper
kind-segment-singleacting = enkelwerkende cilinder
kind-segment-softstart = softstartventiel
kind-segment-source = bron
kind-segment-suctioncup = zuignap
kind-segment-supplyplate = aansluitplaat
kind-segment-switch = schakelaar
kind-segment-throttle = smoorventiel
kind-segment-twopressure = tweedrukventiel
kind-segment-valve22 = 2/2-ventiel
kind-segment-valve2x32 = 2×3/2-ventiel
kind-segment-valve32 = 3/2-ventiel
kind-segment-valve52 = 5/2-ventiel
kind-segment-valve53 = 5/3-ventiel

# The stamp a print scaled to its paper carries, in the project's language (output::print).
print-stamp-scaled = geschaald op { $p0 } %

# The bus navigator's column labels (output::navigators::bus).
column-interface = Interface
column-address = Adres
column-termination = Afsluiting
column-listed-in = Staat in
column-role = Rol
column-logical-net = Logisch net
column-physical-net = Fysiek net
column-rating = Kenwaarden
column-title = Titel
column-frame = Kader
column-generated = Gegenereerd
column-changed-in = Gewijzigd in
column-kind = Soort
column-part = Artikel
column-sensor-part = Sensorartikel
column-colour = Aderkleur
column-strip = Klemmenstrook
column-pos = Pos
strips-with = met { $p0 }
strips-left-off = weggelaten op deze klemmenstrook
strips-chosen-for = gekozen voor { $p0 }
strips-from-stock = uit de werkplaatsvoorraad
strips-bracket-none = geen artikel gekozen
strips-accessory = Toebehoren
table-derived-accessory = het hoort bij het artikel van de klemmen. Kies een ander artikel in de cel Artikel, of druk op Verwijderen om het op deze klemmenstrook weg te laten.
column-state = Status
column-pair = Paar
column-target = Doel
column-symbol = Symbool
column-process-tag = Proceskenmerk
column-placed-on = Geplaatst op
column-slot = Slot
column-rack = Rek
column-data-type = Gegevenstype
column-signal-range = Signaalbereik
column-safety = Veiligheid
column-comment = Opmerking
column-page-cell = Paginavak
column-direction = Richting
column-partner = Partner
column-external = Extern
column-usage = Gebruik
column-part-number = Artikelnummer
column-first-folio = Eerste pagina
column-size = B × H (mm)
column-mount = Montage
column-version = Versie
column-variables = Variabelen
column-tier = Niveau
column-licence = Licentie
column-access = Toegang
column-used-by = Gebruikt door
column-severity = Ernst
column-rule = Regel
column-message = Melding
column-object = Object
column-fix = Oplossing
misfit-of = Past niet bij { $p0 } van { $p1 }, zoals { $p2 }: { $p3 }
misfit-function = Een artikel van een andere soort. De functie is anders dan die van het apparaat.
misfit-function-kinds = Een artikel van een andere soort: { $p0 }, geen { $p1 }
misfit-pin = Het heeft geen aansluiting { $p0 }, maar { $p1 }:{ $p0 } is bedraad
misfit-contact = Het heeft geen vrij contact van dezelfde soort voor { $p0 }:{ $p1 }, dat bedraad is.
misfit-contacts = Het heeft geen vrije contacten van dezelfde soort voor { $p0 }:{ $p1 }, die bedraad zijn.
misfit-pins = Het heeft geen aansluitingen { $p1 }, die bij { $p0 } bedraad zijn.
misfit-many = Het kan niet overnemen wat bedraad is op { $p0 }:{ $p1 }.
misfit-item-contact = { $p0 } (geen vrij contact van dezelfde soort)
misfit-item-other-contact = { $p0 } (aansluiting { $p1 } zit op { $p2 })
misfit-item-pin = { $p0 } (geen aansluiting { $p0 })
misfit-pin-other-contact = Aansluiting { $p0 } zit bij dit artikel op { $p1 }, en { $p2 }:{ $p3 } is { $p4 }. Haal dat contact eerst van de pagina, of kies een artikel met { $p4 } { $p3 }.
misfit-kind-no = een maakcontact
misfit-kind-nc = een verbreekcontact
misfit-kind-co = een wisselcontact
misfit-clamp = Klem { $p0 } is geschikt voor { DECIMAL($p1) } tot { DECIMAL($p2) } mm², maar draad { $p3 } is { DECIMAL($p4) }
misfit-clamp-unnumbered = Klem { $p0 } is geschikt voor { DECIMAL($p1) } tot { DECIMAL($p2) } mm², maar een draad erop is { DECIMAL($p3) }

## Hoe de wartel van een kabel en zijn gat afgeleid zijn (doc 12 §3.9): de woorden van een herkomstlabel
via-gland-proposed = voorgesteld
via-gland-proposed-for = voorgesteld voor { $p0 } mm
via-gland-no-diameter = voor de kabel is geen buitendiameter ingevuld
via-gland-none-seals = geen wartel op voorraad voor { $p0 } mm
via-gland-pre-assembled = voorgemonteerd, geen wartel nodig
via-gland-hole-on-page = op pagina { $p0 }
via-gland-hole-placed = geplaatst
via-gland-hole-not-placed = niet geplaatst
via-cabinet-set = zoals ingesteld
gland-why-no-diameter = { $p0 } heeft geen wartel, omdat het kabelartikel geen buitendiameter heeft. Vul die in bij Artikelen (Artikel bewerken…).
duct-cut-length = Op { $p0 } mm gezaagd waar kabelgoten samenkomen
gland-why-misfit = { $p0 } heeft een diameter van { $p1 } mm, maar de gekozen wartel klemt { $p2 } tot { $p3 } mm. Kies een andere wartel, of maak de rij leeg om er een uit de werkplaatsvoorraad te gebruiken.
gland-why-none-seals = { $p0 } heeft geen wartel. De werkplaatsvoorraad heeft geen wartel voor een buitendiameter van { $p1 } mm. Kies er een in de rij Wartel, of voeg een wartel aan de voorraad toe.
gland-why-pre-assembled = { $p0 } is voorgemonteerd en heeft normaal geen wartel nodig. Is er toch een nodig, kies die dan in de rij Wartel.
gland-why-inside = { $p0 } blijft binnen { $p1 } en heeft geen wartel nodig.
gland-why-unfinished = { $p0 } heeft nog geen wartel, omdat een einde open is of op een apparaat zonder locatie zit. Er wordt een wartel gekozen zodra de kabel { $p1 } verlaat.
gland-why-no-cabinet = { $p0 } heeft geen einde in een kast en heeft geen wartel nodig.

## Wat een gat van een vlak maakte, zijn rij Gemaakt (doc 12 §10.6), en de koppeling van de rij
hole-made-by-hand = Handmatig
hole-made-for-cable = Voor de wartel van { $p0 }
hole-made-for-gone-cable = Voor de wartel van een kabel die niet meer bestaat
# A thing on a face in Properties (doc 12-3d §12.6): its title, the line under it and where its place counts from.
thing-title-gland = Kabelwartel van { $p0 }
thing-title-hole = Gat H{ $p0 }
thing-on-face = op { $p0 } van { $p1 } · pagina { $p2 }
thing-gland-line = gat H{ $p0 } · { $p1 }
place-measured = Gemeten vanaf de hoek { $p0 } van { $p1 }, { $p2 }, zoals in de gatentabel.
place-measured-many = Gemeten vanaf de hoek { $p0 } van { $p1 }, { $p2 }, zoals in de gatentabel. Een maat die u hier invoert, geldt voor alle { $p3 }.
place-along-rail = Gemeten langs { $p0 } vanaf het { $p1 } tot het punt waar het apparaat vastklikt. De montagelijst toont de randen van het apparaat: { $p2 } tot { $p3 } mm.
place-along-rail-brackets = Gemeten langs { $p0 } vanaf het { $p1 } tot de klemmen van de klemmenstrook. In de montagelijst zijn de eindsteunen meegerekend: { $p2 } tot { $p3 } mm.
place-not-free-rail = Midden X en Midden Y zijn alleen voor items die vrij op een vlak zijn geplaatst. Van deze { $p0 } zit { $p1 } op { $p2 }. Stel daarvoor de Positie langs de rail in.
place-not-free-carrier = Midden X en Midden Y zijn alleen voor items die vrij op een vlak zijn geplaatst. Van deze { $p0 } wordt { $p1 } met eigen rijen geplaatst.
place-select-free = { $count ->
        [one] Selecteer het vrij geplaatste item
       *[other] Selecteer de { $n } vrij geplaatste items
    }
# What a column of a list holds, under List columns…'s table (doc 13 §3.7).
list-column-part-field = Het { $p0 } van het artikel, ingevuld in Artikelen onder { $p1 }. { $p2 } van de { $p3 } rijen in deze lijst hebben er geen.
list-column-counted = Toont waaruit het aantal van elke rij is geteld.
list-column-category = Het kopje boven elke rij. De pagina toont de kopjes. Het bestand van de lijst heeft deze kolom altijd, om op te sorteren en te filteren.
hole-cable-select = Selecteer de kabel

## De loop van een draad zoals een voorbeeld hem noemt (de kaart van Routeren, de geschiedenis)
preview-channel-takes = { $p0 } krijgt { $p1 }
preview-channel-free = { $p0 } heeft geen sensor meer
preview-point-unused = { $p0 } wordt als niet gebruikt gemarkeerd
preview-route-way = { $p0 }: een route door { $p1 }, { $p2 }
preview-route-way-plain = { $p0 }: een route van { $p1 }
preview-route-way-was = { $p0 }: een route door { $p1 }, { $p2 } (was { $p3 })
preview-route-way-plain-was = { $p0 }: een route van { $p1 } (was { $p2 })
preview-route-unfinished = { $p0 }: de route vervalt en de draad is niet af
preview-route-entered = { $p0 }: de route vervalt en de draad houdt de ingevoerde lengte
preview-route-replaced = { $p0 }: de oude route wordt vervangen door de nieuwe

## How a value beside its derived row is had (doc 16 §2.2): the provenance chip's words
via-joined = { $p0 } · { $p1 }
via-connectivity = verbindingen
via-potential-definition-at = potentiaaldefinitie bij { $p0 }
via-pin-role = de rol van aansluiting { $p0 }
via-pin-name = genoemd naar aansluiting { $p0 }
via-plc-channel = het adres van zijn PLC-kanaal
via-source-output = de uitgangsspanning van { $p0 }
via-output-pin = uitgang { $p0 } van { $p1 }
via-fed-through = gevoed via { $p0 }
via-interruption-point = onderbrekingspunt
via-unfed = deze potentiaal heeft geen voeding
fed-from-nothing = niets
gives-not-given = niet ingevuld bij { $p0 }
fed-from-no-wire = nog niets, op deze aansluiting zit geen draad
fed-from-mark = een voedingspunt
fed-from-output = { $p0 }, uitgang { $p1 }
fed-from-output-unknown = { $p0 }, uitgang
fed-from-through = { $p0 } via { $p1 }
via-override = overschrijving
via-override-cdp = overschrijving (CDP)
via-override-on = overschrijving op { $p0 }
via-override-on-another = overschrijving op een andere verbinding
via-no-supply = geen voeding
via-colour-untyped = geen type
via-colour-no-row = ingebouwde standaard, het kleurprofiel heeft geen rij voor dit potentiaaltype
protected-by-supply = { $p0 }, { $p1 } A
protected-by-unrated = { $p0 }, geen nominale stroom
via-no-protection = geen beveiligingsapparaat vóór de draad bepaalt de doorsnede
via-unrated-protection = { $p0 } heeft geen nominale stroom
via-frozen = vastgezet
via-frozen-sign-hidden = vastgezet (teken verborgen)
via-wire-numbering = draadnummering
note-wire-number-hidden = Niet op de pagina's getoond.
note-text-once-in-row = In deze rij wordt de tekst één keer afgedrukt, bij een ander symbool.
note-text-at-main = Staat bij het hoofdsymbool van het apparaat, op pagina { $p0 }.
note-text-hidden = Bij dit symbool verborgen.
text-show-here = Hier tonen
note-action-show-wire-numbers = Draadnummers tonen
# Under the size and the colour of a wire no supply reaches (doc 08 §14.7, S2 to S4), with the link to the supply form.
note-no-supply-device = { $p0 } heeft geen voeding, dus de nominale stroom ervan wordt niet gebruikt om de doorsnede van deze draad te bepalen.
note-no-supply = Deze draad heeft geen voeding, dus de doorsnede wordt niet door een beveiligingsapparaat bepaald.
# Under Type in Properties of several wires or potentials that cannot be changed together.
note-potentials-apart = Een van deze potentialen heeft nog geen definitie. Selecteer alleen de draad ervan om naam, type of spanning in te stellen.
note-colour-untyped = De potentiaal heeft geen type, dus dit is de standaardkleur.
note-action-supply-in = Binnenkomende voeding markeren…
note-wire-number-stays = Het nummer blijft bij deze draad. Gebruik Draden hernummeren… om een pagina weer in tekenvolgorde te nummeren.
note-tube-number-own = Handmatig ingevoerd en blijft ongewijzigd. Maak het veld leeg om de nummering uit Instellingen fluïdtechniek… weer te gebruiken.
note-medium-also-at = Geldt ook voor { $p0 }. De druk wijzigt daar ook.
note-medium-at-each = Geldt voor { $p0 }. De druk wijzigt bij elk daarvan.
row-link-medium-own = Nieuw medium
note-wire-number-own = Handmatig ingevoerd en blijft ongewijzigd, ook bij Draden hernummeren. Maak het veld leeg om de draad het volgende vrije nummer van de pagina te geven.
via-numbering = nummering
via-numbering-scheme = nummeringsschema “{ $p0 }”
via-child-of = onderliggend aan { $p0 }
via-terminal-of-strip = klem van klemmenstrook { $p0 }
via-earth-connection = een aardsymbool is geen apparaat en heeft geen kenmerk
via-main-representation = hoofdweergave
via-strip-groups = klemmenstrookgroepen
via-strip-bridges = de bruggen van de klemmenstrook
props-bridge-none = Niet gebrugd. Gebruik Klemmen bruggen in het menu van deze rij om de geselecteerde klemmen te verbinden.
props-bridge-joins = Verbindt { $p0 } en { $p1 }.
props-bridge-joins-passes = Verbindt { $p0 } en { $p1 }, loopt over { $p2 }.
via-function-definition = functiedefinitie
via-shared-stretch = meerdere draden delen dit stuk. Stel de waarden van één draad in de tabel Verbindingen in.
via-set-by-hand = handmatig ingesteld
via-workshop-marking = de merkertekst van het project
via-workshop-stock = werkplaatsvoorraad
via-made-outside = buiten het project gemaakt
via-not-made = niet gemaakt: { $p0 } is niet geplaatst
via-made-by-maker = door de fabrikant van de kabel gemaakt
via-rule-unverified = regel (niet bevestigd)
via-rule-assumed-class = regel (niet bevestigd): fijndradige draad
via-rule-assumed-clamp = regel (niet bevestigd): klemsoort onbekend
via-rule-assumed-both = regel (niet bevestigd): fijndradige draad, klemsoort onbekend
via-rule-verified = regel
via-rule-verified-assumed-class = regel: fijndradige draad
via-rule-verified-assumed-clamp = regel: klemsoort onbekend
via-rule-verified-assumed-both = regel: fijndradige draad, klemsoort onbekend
via-project-default = projectstandaard
via-project-description = projectomschrijving
via-project-description-is = projectomschrijving is “{ $p0 }”
via-section-structure = sectie { $p0 }
via-cross-reference-format = kruisverwijzingsformaat
via-text-not-printed = staat hier niet
via-page = pagina { $p0 }
via-structure-box-on-page = structuurkader op pagina { $p0 }
via-no-terminal = niet op een ventieleiland
via-valve-positions = zijn ventielposities
via-with = met { $p0 }
via-plc-station = zijn PLC-station
via-plc-address-auto = automatisch, uit de positie van de module in het station
via-plc-output = PLC-uitgang { $p0 }
via-no-plc-output = nog geen PLC-uitgang
via-signal = het signaalpad vanaf de kaart
via-plug = zijn stekker
via-driven-by = de ventielen die dit als gevolgd doel hebben
via-sensor-mount = zijn sensorkoppeling
via-sensor-input = de ingang waarvan de sensor het doel is
via-valve-part = het artikel van het ventiel
via-medium-definition-at = medium bepaald op { $p0 }
via-through-valves = via de ventielen doorgegeven
via-media-mixed = meerdere media: { $p0 }
via-no-medium = geen medium bepaald
via-no-medium-yet = nog geen medium. Kies er hier een.
via-port-no-medium = geen medium. Kies er een in de rij Medium van de persluchtvoeding.
via-project-default-tube = de standaardslang van het project
via-medium = medium { $p0 }
via-tube-part = slangartikel { $p0 }
via-no-tube-spec = geen standaardslang, mediumslang of slangartikel
via-tube-estimate = { $p0 } → { $p1 }, Instellingen fluïdtechniek…
via-primary-part = primair artikel
via-part = artikel
bus-symbol-derived-note = Getekend op basis van de netwerkpoorten van { $p0 }. Het wordt bijgewerkt als de poorten van het artikel veranderen.
bus-symbol-own-note = { $p0 } wordt nooit automatisch opnieuw getekend. Een ontbrekende aansluiting staat op het blad van het artikel en in de controle.
bus-symbol-program = standaard
bus-symbol-own = eigen
bus-symbol-make-own = Mijn eigen ervan maken…
bus-symbol-open = Het bussymbool openen
via-layout-label = layoutlabel
via-rail-length = raillengte min plaatsingen en eindsteunen
via-path = pad
via-stored-ways = opgeslagen routes
via-hole-table = gatentabel
via-hole = H{ $p0 } · { $p1 }
via-hole-tap = { $p0 } · draad M{ $p1 }
via-hole-moved = verplaatst · { $p0 }
via-hole-left-out = weggelaten

## Bewaren in Mijn artikelen (doc 07 §5.8)
reason-part-keep = Alleen een artikel dat uitsluitend in dit project staat, kan in Mijn artikelen worden bewaard.
reason-part-section-held = Het artikel is al aanwezig, dus deze waarde wordt hier niet gewijzigd.
reason-part-edit-not-yours = Dit artikel kan niet worden gewijzigd. Maak er een eigen artikel van (Mijn eigen maken in Artikelen).
reason-part-edit-mine = Dit artikel staat in Mijn artikelen. Wijzig het in Artikelen, waar Opslaan een nieuwe versie maakt.

## De eerste vraag van Nieuw artikel…, Wat is het? (doc 07 §5.5): de groepen, en per begin de kaart met de regel van
## wat erna gevraagd wordt
part-starts-devices = Apparaten
part-starts-wiring = Klemmen, kabels en bedrading
part-starts-cabinet = Kastopbouw
part-starts-fluid = Pneumatiek
part-start-device = Apparaat met symbolen
part-start-device-line = Een magneetschakelaar, automaat, relais, schakelaar of lamp, getekend met losse symbolen.
part-start-box = Apparaat getekend als apparaatkader
part-start-box-line = Een voeding, aandrijving of busapparaat, getekend als apparaatkader met aansluitingen en poorten.
part-port-screws-in = Poort { $p0 } wordt rechtstreeks in de poort van een ander onderdeel geschroefd. Er komt geen slang of koppeling voor in de lijsten.
part-port-pushes-in = Poort { $p0 } wordt rechtstreeks in de poort van een ander onderdeel gestoken. Er komt geen slang of koppeling voor in de lijsten.
part-start-module = PLC-kaart of station
part-start-module-line = Kanalen met adressen, op een rek of een bus.
part-start-door = Drukknop of lamp in een deur
part-start-door-line = Getekend met een symbool, gemonteerd in een uitsparing.
part-start-terminal = Klem
part-start-terminal-line = Etages, klemmen en breedte.
part-start-cable = Kabel
part-start-cable-line = Aders en buitendiameter.
part-start-wire = Draad
part-start-wire-line = Een doorsnede en een kleur, voor de voorraad.
part-start-ferrule = Adereindhuls of kabelschoen
part-start-ferrule-line = Geschikte doorsneden.
part-start-marker = Merker
part-start-marker-line = Wat het merkt en hoeveel tekst erop past.
part-start-gland = Kabelwartel
part-start-gland-line = Schroefdraad en klembereik.
part-start-enclosure = Kast
part-start-enclosure-line = Maten, montageplaat en deuren.
part-start-plate = Montageplaat
part-start-plate-line = Maten.
part-start-rail = Rail
part-start-rail-line = Profiel.
part-start-duct = Kabelgoot
part-start-duct-line = Buiten- en binnenmaat.
part-start-accessory = Eindsteun of toebehoren
part-start-accessory-line = Een eindplaat, deksel of brug, geteld bij het artikel waar het bij hoort.
part-start-valve = Ventiel
part-start-valve-alone = Een los ventiel: functie, spoel en poorten.
part-start-terminal-valve = Ventiel voor een ventieleiland
part-start-terminal-valve-line = Op een ventieleiland: functie en debiet.
part-start-valve-terminal = Ventieleiland
part-start-valve-terminal-line = Posities, busknooppunt of stekker, en poorten.
part-start-cylinder = Cilinder
part-start-cylinder-line = Zuiger en slag, gelezen uit het type.
part-start-gripper = Grijper of aandrijving
part-start-gripper-line = Een grijper of zwenkaandrijving: werking.
part-start-sensor = Sensor
part-start-sensor-line = Op een cilinder of in een leiding: uitgang en aansluitingen.
part-start-air = Luchtbehandeling
part-start-air-line = Een filter, regelaar of verzorgingseenheid: debiet.
part-start-flow = Smoor- of terugslagventiel
part-start-flow-line = Een eenrichtingssmoorventiel of terugslagventiel: poorten.
part-start-tube = Slang
part-start-tube-line = Diameters en druk.
part-start-fitting = Koppeling
part-start-fitting-line = Schroefdraad, slangmaat en vorm.
part-start-fluid = Ander pneumatisch apparaat
part-start-other-line = Een geluiddemper, ejector of zuignap, getekend met een symbool.
# A cylinder's piston and stroke read from its type (doc 07 §5.14.3): the marks of the sizes.
part-type-read = Zijn type { $p0 } leest hetzelfde.
part-type-reads = Het type { $p0 } wordt gelezen als { $p1 }.
part-type-reads-nothing = Het type bevat geen zuiger en slag. Die worden gelezen uit een type in de vorm serie-zuiger-slag, zoals CY-32-100. Vul ze hier in.
# The label file's export profile in a line (doc 13-package §7.3): its form, then its headings.
label-file-summary = { $p0 } · { $p1 }
label-file-xlsx = Excel
label-file-csv-comma = CSV met komma's
label-file-csv-semicolon = CSV met puntkomma's
label-file-csv-other = CSV met { $p0 }
label-file-change = Wijzigen…
# The name a label file of a change ends with (doc 13 §5.4), and why a label belongs to the change, as Labels… groups them.
label-file-changed-since = gewijzigd sinds { $p0 }
label-why-new = Nieuw ingebouwd
label-why-replaced = Vervangen: opnieuw gelegd of gemonteerd in plaats van het oude

label-misfit = { $set } op { $part }, { $lines ->
        [0] een regel
        [one] 1 regel
       *[other] { $lines } regels
    }{ $chars ->
        [0] {""}
        [one] {" "}van 1 teken
       *[other] {" "}van { $chars } tekens
    }: { $text } heeft { $n } { $form ->
        [chars] { $count ->
            [one] teken
           *[many] tekens
        }
       *[lines] { $count ->
            [one] regel
           *[many] regels
        }
    } nodig
label-why-text = Tekst gewijzigd
label-why-moved = Verplaatst: het label ernaast gaat niet mee

## The package for the workshop (doc 13-package §8). A `$count` is `one` or `many`, `$n` its number; `$count2` and `$m`
## a second count.
package-member-contents = Inhoud
package-member-pages = Tekeningen
package-member-labels = Labelbestanden
package-member-drilling = Boortekeningen
package-member-rework = Wijzigingslijst
package-form-text = Tekst
package-form-pdf = PDF
package-form-drilling = PDF, DXF
package-form-rework = Excel, labelbestanden van de wijziging
package-folder-lists = Lijsten
package-folder-labels = Labels
drilling-folder = Boortekeningen
pdf-no-pages = er is geen pagina om te schrijven
pdf-page-size = de maat van pagina { $p0 } van het bestand is niet geldig voor een PDF
pdf-date = de datum van het bestand is ongeldig
pdf-duplicate-destination = pagina { $p0 } van het bestand heeft hetzelfde koppelingsdoel als een eerdere pagina
pdf-writer = de PDF kon niet worden geschreven: { $p0 }
output-empty-item = “{ $p0 }” heeft een leeg item: folio's en bereiken worden door komma's gescheiden
output-empty-section = “{ $p0 }” heeft een leeg item: sectienummers worden door komma's gescheiden
output-no-section = er is geen sectie { $p0 }. De secties zijn { $p1 }.
output-no-sections = er is geen sectie { $p0 }, want het project heeft geen secties
output-backwards = het bereik “{ $p0 }” staat in omgekeerde paginavolgorde
output-no-rows = { $p0 } wordt niet afgedrukt, omdat het rapport nog geen rijen heeft
output-divider-place = { $p0 } wordt niet afgedrukt, omdat sectie { $p1 } nog geen pagina's heeft die worden afgedrukt
output-not-a-folio = “{ $p0 }” is geen folio en geen bereik van twee folio's
output-ambiguous = het bereik “{ $p0 }” kan als meer dan één paar folio's worden gelezen
output-unknown-folio = geen pagina heeft het folio “{ $p0 }”
output-same-file = de folio's “{ $p0 }” en “{ $p1 }” zouden allebei naar het bestand “{ $p2 }” worden geschreven
output-cancelled = de export is geannuleerd
output-raster = de pagina kon niet als afbeelding worden getekend
job-cause-in-use = het bestand is in gebruik
job-cause-no-folder = de map bestaat niet
job-cause-no-file = het bestand bestaat niet
job-cause-denied = toegang tot de map of het bestand is geweigerd
job-cause-full = de schijf is vol
job-cause-file-name = een bestandsnaam, samengesteld uit de codes van het project, bevat een teken dat niet is toegestaan, zoals / of \
job-cause-not-folder = in het pad staat een bestand waar een map wordt verwacht
job-cause-other = het systeem meldt een fout
rework-no-release = Dit project heeft nog geen vrijgegeven revisie om de wijzigingslijst mee te vergelijken. Geef het vrij op het tabblad Controle, of kies een archiefbestand.
rework-no-archive = { $p0 } is vrijgegeven, maar het archief { $p1 } staat niet in de map naast het project. Kies het met Archiefbestand…
rework-archive-name = { $p0 } is vrijgegeven, maar de vrijgave verwijst naar het archief met een pad in plaats van een bestandsnaam, dus het kan niet worden gelezen. Het archief van een vrijgave is { $p1 } in de map naast het project. Kies het met Archiefbestand…
rework-archive-too-large = Het archiefbestand is groter dan het maximum van 2 GiB en kan niet worden gelezen. Kies het archiefbestand met Archiefbestand…
rework-other-archive = { $p0 } is niet het archief van { $p1 }. Het is een ander bestand met dezelfde naam. Kies het archiefbestand.
rework-not-opened = Het archief kan niet worden geopend: { $p0 }
rework-not-an-archive = Het bestand is geen archief van ElektraWatt, of het is beschadigd. Kies het archief van een vrijgave (.ewarchive) of een projectarchief (.ewz) met Archiefbestand…
svg-page-size = de maat van pagina { $p0 } is niet geldig voor een SVG
svg-duplicate-file = pagina { $p0 } zou naar “{ $p1 }” worden geschreven, hetzelfde bestand als een eerdere pagina
zip-entry-twice = twee van de bestanden erin zouden “{ $p0 }” heten
zip-too-large = het zou te groot worden voor een ZIP-bestand
zip-not-written = het archief kon niet worden geschreven
rows-no-block = het project heeft nog geen lijst “{ $p0 }”
rows-unknown-block = er is geen lijst “{ $p0 }”. Geef het folio van een van de pagina's van de lijst op.
rows-ambiguous-block = meer dan één lijst begint op folio { $p0 }
rows-wrong-kind = de lijst bij “{ $p0 }” is een “{ $p1 }”, geen “{ $p2 }”
rows-not-derived-unsupported = de lijst “{ $p0 }” is niet beschikbaar in deze versie
rows-not-derived-cycle = de lijst “{ $p0 }” hangt af van de eigen pagina's, dus de rijen kunnen niet worden gemaakt
rows-no-kind-rows = de lijst “{ $p0 }” heeft geen rijen voor het hele project
rows-unknown-strip = er is geen klemmenstrook “{ $p0 }” in de klemmenschema's
rows-unknown-strip-listed = er is geen klemmenstrook “{ $p0 }” in de klemmenschema's. Die bevatten { $p1 }.
rows-ambiguous-strip = meer dan één klemmenstrook heeft het kenmerk “{ $p0 }”: { $p1 }
rows-no-pages = de lijst “{ $p0 }” heeft geen eigen pagina's
rows-kind-and-block = geef een lijst op met het blok of met de soort, niet met beide
rows-kind-pages = een soort lijst heeft alleen pagina's als het project er een rapportblok voor heeft
rows-unknown-kind = er is geen soort lijst “{ $p0 }”
rows-kind-one-strip = de klemmenschema's tonen één strook tegelijk
xlsx-too-many-rows = het blad “{ $p0 }” zou { $p1 } rijen hebben, maar het maximum is { $p2 }. Exporteer minder rijen, of exporteer als CSV.
xlsx-too-many-columns = het blad “{ $p0 }” zou { $p1 } kolommen hebben, maar het maximum is { $p2 }. Exporteer minder kolommen, of exporteer als CSV.
xlsx-zip = de werkmap kan niet worden geschreven: { $p0 }. Exporteer minder rijen, of exporteer als CSV.
xlsx-no-base-digest = de tabel “{ $p0 }” heeft bewerkbare kolommen maar geen controlesom van de geëxporteerde cellen. Dit is een fout in het programma. Meld de fout en exporteer voorlopig als CSV.
package-refused = { $count ->
        [one] 1 fout houdt een vrijgavepakket tegen
       *[many] { $n } fouten houden een vrijgavepakket tegen
    }
package-file-name = { $p0 } { $p1 } pakket.zip
package-file-name-draft = { $p0 } { $p1 } conceptpakket.zip
package-holds-pages = elke pagina in paginavolgorde, zoals bij PDF exporteren
package-no-holes = Nog geen vlak van dit project heeft gaten
package-no-rows = Nog niets te vermelden
package-no-labels = Het project heeft nog geen labels
package-no-rework = Het archief van de vrijgave waarop dit project is gebaseerd staat niet in de map naast het project, dus de wijzigingslijst ontbreekt. Zie Uitvoer ▸ Werkplaats ▸ Wijzigingslijst… voor de reden.
package-rework-nothing = De wijzigingslijst sinds { $p0 } is leeg
package-rework-failed = het archief van de vrijgave waarop dit project is gebaseerd kan niet worden gelezen, dus de wijzigingslijst ontbreekt. Zie Uitvoer ▸ Werkplaats ▸ Wijzigingslijst… voor de reden.
package-holds-rework = het werk sinds { $since }: { $count ->
        [one] 1 rij
       *[many] { $n } rijen
    } in de volgorde van het werk, { $count2 ->
        [one] 1 label
       *[many] { $m } labels
    } van de wijziging
package-rework-file = { $p0 } Wijzigingslijst sinds { $p1 }
package-about-rework = Het werk in de gebouwde kast sinds { $since }, in de volgorde waarin een monteur het doet: { $count ->
        [one] 1 rij.
       *[many] { $n } rijen.
    }
package-about-rework-labels = { $count ->
        [one] 1 label
       *[many] { $n } labels
    } van alleen de wijziging sinds { $since }. Druk deze af voor de gebouwde kast.
package-contents-rework = Als de kast is gebouwd als { $p0 }, staat het werk sinds { $p0 } in de wijzigingslijst, { $p1 }, met de labels van de wijziging. De andere documenten beschrijven de hele kast na de wijziging.
package-lacks-marker = { $p0 }: de voorraad heeft geen merkerartikel voor { $p1 }. Kies de merker in het labelprogramma.
package-lacks-part = { $p0 }: { $p1 }
package-holds-labels = { $count ->
        [one] 1 bestand
       *[many] { $n } bestanden
    }, { $count2 ->
        [one] 1 label
       *[many] { $m } labels
    }
package-holds-drilling = { $count ->
        [one] 1 vlak · 1 boormal op A4 en 1 DXF
       *[many] { $n } vlakken · { $n } boormallen op A4 en { $n } DXF
    }
package-holds-wire-list = { $count ->
        [one] 1 draad
       *[many] { $n } draden
    }, { $count2 ->
        [one] 1 brug
       *[many] { $m } bruggen
    }
package-holds-assembly-list = { $count ->
        [one] 1 klemmenstrook
       *[many] { $n } klemmenstroken
    }
package-holds-assembly-rails = waar elk apparaat komt: { $count ->
        [one] 1 rail
       *[many] { $n } rails
    }, { $count2 ->
        [one] 1 klemmenstrook
       *[many] { $m } klemmenstroken
    }
package-holds-hole-table = { $count ->
        [one] 1 vlak
       *[many] { $n } vlakken
    }, { $count2 ->
        [one] 1 gat
       *[many] { $m } gaten
    }
package-holds-cut-list = rails, kabelgoten, kabels, draden en slangen
package-holds-consumables = draad, adereindhulzen en merkers om te bestellen
package-holds-rows = { $count ->
        [one] 1 rij
       *[many] { $n } rijen
    }
package-marks-wires = draadeinden
package-marks-terminals = klemmen
package-marks-strips = klemmenstroken
package-marks-cables = kabels
package-marks-devices = apparaten
package-marks-tubes = slangen
package-marks-plates = de frontplaatjes van de apparaten in de deur
package-draft-mark = Concept { $p0 }: niet vrijgegeven
package-draft-mark-none = Concept: geen revisie
package-drawings-file = { $p0 } tekeningen.pdf
package-drawings-page = { $p0 } pagina { $p1 }.pdf
package-drawings-pages = { $p0 } pagina's { $p1 }.pdf
package-drawings-some = { $p0 } { $p1 } pagina's van { $p2 } tot { $p3 }.pdf
package-about-pages = Alle pagina's van de tekeningen in paginavolgorde, inclusief de lijstpagina's.
package-about-labels = { $count ->
        [one] 1 label.
       *[many] { $n } labels.
    }
package-about-labels-on = { $count ->
        [one] 1 label
       *[many] { $n } labels
    } op { $part }, { $what }.
package-about-labels-on-bare = { $count ->
        [one] 1 label
       *[many] { $n } labels
    } op { $part }.
package-marker-size = { $count ->
        [one] 1 regel
       *[many] { $n } regels
    } van { $chars ->
        [one] 1 teken
       *[many] { $c } tekens
    }
package-about-label-file = { $p0 } { $p1 }
package-about-label-file-misfits = { $p0 } { $p1 } { $p2 }
package-about-label-misfits = { $count ->
        [one] 1 van de teksten past niet op het merkerartikel.
       *[many] { $n } van de teksten passen niet op het merkerartikel.
    }
package-contents-builds = Dit pakket is bedoeld om { $p0 } te bouwen.
package-contents-elsewhere-in = de apparaten van { $p0 } ({ $p1 })
package-contents-on-machine = op de machine ({ $p0 })
package-contents-builds-elsewhere = Dit pakket is bedoeld om { $cabinets } te bouwen. Niet { $count ->
        [one] erin
       *[many] daarin
    } gemonteerd, maar wel opgenomen in de stuklijst en de labelbestanden: { $elsewhere }.
package-about-labels-no-part = { $count ->
        [one] 1 label
       *[many] { $n } labels
    } zonder merkerartikel. Kies de merker in het labelprogramma.
package-about-dxf = { $count ->
        [one] 1 gat
       *[many] { $n } gaten
    }, voor een machine. 0,0 is de hoek van het vlak van waaruit de gaten zijn gemeten.
package-about-template = { $count ->
        [one] 1 gat
       *[many] { $n } gaten
    } op { $count2 ->
        [one] 1 vel
       *[many] { $m } vellen
    } A4, af te drukken op 100 %.
package-contents-file = Inhoud.txt
package-contents-released-on = Pakket voor de werkplaats, revisie { $p0 }, vrijgegeven op { $p1 }
package-contents-released-undated = Pakket voor de werkplaats, revisie { $p0 }, vrijgegeven, vrijgavedatum onbekend
package-contents-made-on = Pakket voor de werkplaats, revisie { $p0 }, gemaakt op { $p1 }
package-contents-made-on-none = Pakket voor de werkplaats, gemaakt op { $p0 }
package-contents-undated = Pakket voor de werkplaats, revisie { $p0 }, geen projectdatum
package-contents-undated-none = Pakket voor de werkplaats, geen projectdatum
package-contents-draft = CONCEPT: revisie { $p0 } is open, niet vrijgegeven. Op elke pagina van de tekeningen staat “{ $p1 }”.
package-contents-draft-none = CONCEPT: het project heeft geen revisie. Op elke pagina van de tekeningen staat “{ $p0 }”.
package-contents-release = Dit is het pakket van de vrijgave. De pagina's hebben geen conceptmarkering.
package-contents-ready = Het project is gecontroleerd voordat het naar de werkplaats ging. De controle voor de vrijgave vond geen fout, geen waarschuwing en geen melding.
package-contents-stood = Het project is gecontroleerd voordat het naar de werkplaats ging. { $count ->
        [one] 1 punt stond open
       *[many] { $n } punten stonden open
    }. Een fout houdt een vrijgave tegen. Een waarschuwing of een melding niet.
package-no-length-site = { $count ->
        [one] 1 draad heeft geen lengte, omdat één einde ter plaatse wordt gemaakt
       *[many] { $n } draden hebben geen lengte, omdat van elk één einde ter plaatse wordt gemaakt
    }
package-no-length-not-laid-in = { $count ->
        [one] 1 draad van { $cabinet } heeft nog geen lengte. Gebruik Routeren, of vul de lengte in
       *[many] { $n } draden van { $cabinet } hebben nog geen lengte. Gebruik Routeren, of vul de lengtes in
    }.
package-no-length-not-laid = { $count ->
        [one] 1 draad heeft nog geen lengte. Vul de lengte in
       *[many] { $n } draden hebben nog geen lengte. Vul de lengtes in
    }.
package-no-length-no-layout = { $count ->
        [one] 1 draad heeft geen lengte, omdat dit project geen paneellayout heeft. Vul de lengte in, of maak de paneellayout en gebruik Routeren
       *[many] { $n } draden hebben geen lengte, omdat dit project geen paneellayout heeft. Vul de lengtes in, of maak de paneellayout en gebruik Routeren
    }.
package-no-length-no-location = { $count ->
        [one] 1 draad van { $cabinet } heeft geen lengte, omdat een apparaat aan een van de einden geen locatie heeft. Stel de locatie van het apparaat in en gebruik Routeren
       *[many] { $n } draden van { $cabinet } hebben geen lengte, omdat een apparaat aan een van de einden geen locatie heeft. Stel de locaties van de apparaten in en gebruik Routeren
    }.
package-no-length-stale = { $count ->
        [one] 1 draad heeft een lengte langs een route die niet meer klopt, afgedrukt na "≈". Gebruik Routeren om de lengte bij te werken
       *[many] { $n } draden hebben een lengte langs een route die niet meer klopt, afgedrukt na "≈". Gebruik Routeren om de lengtes bij te werken
    }.
package-no-length-measure-in = { $count ->
        [one] 1 draad van { $cabinet } heeft nog geen lengte en moet door de monteur worden gemeten
       *[many] { $n } draden van { $cabinet } hebben nog geen lengte en moeten door de monteur worden gemeten
    }
package-no-length-measure = { $count ->
        [one] 1 draad heeft nog geen lengte en moet door de monteur worden gemeten
       *[many] { $n } draden hebben nog geen lengte en moeten door de monteur worden gemeten
    }
package-no-length-measure-no-location = { $count ->
        [one] 1 draad van { $cabinet } heeft geen lengte, omdat een apparaat aan een van de einden geen locatie heeft. De monteur moet de lengte meten
       *[many] { $n } draden van { $cabinet } hebben geen lengte, omdat een apparaat aan een van de einden geen locatie heeft. De monteur moet de lengtes meten
    }.
package-no-length-elsewhere = { $count ->
        [one] 1 draad heeft geen lengte, omdat de einden niet allebei in een kast van dit pakket zitten
       *[many] { $n } draden hebben geen lengte, omdat de einden niet allebei in een kast van dit pakket zitten
    }
package-no-length-stale-check = { $count ->
        [one] 1 draad heeft een lengte langs een route die sindsdien is gewijzigd, afgedrukt na "≈". Controleer de lengte
       *[many] { $n } draden hebben een lengte langs een route die sindsdien is gewijzigd, afgedrukt na "≈". Controleer de lengtes
    }.
package-contents-no-length = { $p0 } ({ $p1 }).
package-no-length-line = { $p0 }.
package-contents-every-length = De draadlijst toont de lengte van elke draad. Een kabelader heeft de lengte van de kabel.
package-contents-other-lengths = De draadlijst toont de lengte van elke andere draad. Een kabelader heeft de lengte van de kabel.
package-contents-lacks = Voor de werkplaatsvoorraad wordt alleen gecontroleerd of er voor elke draad een artikel is. Voorraad- en artikelgegevens die in de bestanden ontbreken:
package-contents-what = Inhoud
package-about-label-columns = De kolommen hebben de namen die het labelprogramma verwacht: { $p0 }.
package-label-column = { $p0 } ({ $p1 })
label-column-holds-set = de soort label
label-column-holds-for = waar het hoort
label-column-holds-line = regel { $p0 } van het label
label-column-holds-copies = hoeveel u er afdrukt
label-column-holds-marker = het merkerartikel
label-column-holds-note = of het past
package-about-labels-folder = Eén bestand per soort label en merker, voor het labelprogramma: { $count ->
        [one] 1 label.
       *[many] { $n } labels.
    }
package-about-labels-folder-change = Eén bestand per soort label en merker, voor het labelprogramma: { $count ->
        [one] 1 label
       *[many] { $n } labels
    } voor de hele kast, en in de bestanden met “gewijzigd sinds { $since }” in de naam { $count2 ->
        [one] 1 label
       *[many] { $m } labels
    } van alleen de wijziging.
package-about-drilling-folder = Per vlak met gaten: een boormal om op 100 % af te drukken en erop te leggen, en een DXF voor een machine.
package-about-lists-folder = De werkplaatslijsten, elk als de Excel-export van de lijst.
package-about-manifest = Dezelfde lijst voor een programma, met een SHA-256 van elk bestand.
package-contents-made-by = Gemaakt door ElektraWatt { $p0 }.
# De kaart van Routeren en `ew route`: de opgeslagen lopen die Routeren verwijdert (doc 12-3d §8.5); `$count` is
# `one` of `many`, `$n` het aantal.
route-ways-removed = { $count ->
        [one] 1 route wordt verwijderd omdat de draad niet meer in { $cabinet } ligt: { $wires }
       *[many] { $n } routes worden verwijderd omdat de draden niet meer in { $cabinet } liggen: { $wires }
    }
# De kaart en `ew route`: een draad met een ingevoerde lengte waarvoor Routeren geen route vindt, verliest de route
# die niet meer geldig is.
route-old-ways-removed = { $count ->
        [one] 1 route die niet meer geldig is, wordt verwijderd: { $wires }
       *[many] { $n } routes die niet meer geldig zijn, worden verwijderd: { $wires }
    }
# De melding en `ew route`: ingevoerde draden zonder route, in plaats van "alle draden zijn gerouteerd".
route-typed-no-way = { $count ->
        [one] 1 draad van { $cabinet } houdt de ingevoerde lengte en heeft geen route.
       *[many] { $n } draden van { $cabinet } houden hun ingevoerde lengte en hebben geen route.
    }
# Voorbeeld van Bibliotheek bijwerken: wat in een kopie verandert, één regel elk (`CopyUpdate::summary`).
library-diff-cp-added = Aansluiting { $p0 } komt erbij
library-diff-cp-removed = Aansluiting { $p0 } vervalt
library-diff-cp-designation = Aansluiting { $p0 } heet nu { $p1 }
library-diff-pin-field = Aansluiting { $p0 }, { $p1 }: { $p2 } → { $p3 }
library-diff-pin-unnamed = { $p0 } (zonder naam)
library-diff-joined-alike = De twee aansluitingen { $p0 } zijn in het apparaat doorverbonden en tellen als één punt
library-diff-parted-alike = De twee aansluitingen { $p0 } zijn in het apparaat niet meer doorverbonden en tellen als twee punten
library-diff-joined = Aansluitingen { $p0 } en { $p1 } zijn in het apparaat doorverbonden en tellen als één punt
library-diff-parted = Aansluitingen { $p0 } en { $p1 } zijn in het apparaat niet meer doorverbonden en tellen als twee punten
library-diff-field = { $p0 }: { $p1 } → { $p2 }
library-diff-row-field = { $p0 }, rij { $p1 }: { $p2 } → { $p3 }
library-diff-other = { $count ->
        [one] Nog 1 andere waarde verandert
       *[many] Nog { $n } andere waarden veranderen
    }
library-diff-piece-other = een deel uit een andere bibliotheek
part-piece-function-missing = een deel waarvan de functie hier ontbreekt
part-piece-with-pins = { $p0 } ({ $p1 })
library-diff-piece-symbol = { $p0 } met het symbool { $p1 }
library-diff-piece-own-symbol = { $p0 } met een zelfgekozen symbool
library-diff-value-none = niet opgegeven
library-diff-value-yes = ja
library-diff-value-no = nee
via-cp-override = overschreven · standaard is { $p0 }
props-cp-duplicate = Ook gebruikt op een ander symbool van { $p0 } ({ $p1 })
# The workshop stock's row of Project properties: its number of parts and the link to where it is edited.
action-edit-stock-link = Openen in Artikelen
props-stock-parts = { $count ->
        [one] 1 artikel
       *[other] { $n } artikelen
    }
# A strip's Accessories row of Properties: what it carries, by kind, a link to the Terminal strips table.
props-strip-end-brackets = { $count ->
        [one] 1 eindsteun
       *[other] { $n } eindsteunen
    }
props-strip-end-plates = { $count ->
        [one] 1 eindplaat
       *[other] { $n } eindplaten
    }
props-strip-partitions = { $count ->
        [one] 1 scheidingsplaat
       *[other] { $n } scheidingsplaten
    }
props-strip-covers = { $count ->
        [one] 1 afdekking
       *[other] { $n } afdekkingen
    }
props-strip-markers = { $count ->
        [one] 1 markeringsdrager
       *[other] { $n } markeringsdragers
    }
props-strip-others = { $count ->
        [one] 1 toebehoren
       *[other] { $n } toebehoren
    }
props-strip-no-accessories = geen toebehoren
# The text styles' row of Project properties: the link to the dialog that edits them.
action-text-styles-link = Tekststijlen…
# The revision label row of Project properties: the link to Title block fields…, where the open revision's label is edited.
action-title-block-link = Titelblokvelden…
# The link in a junction's Wiring and Sequence rows: the dialog that edits them.
action-junction-link = Volgorde van aftakking…
refusal-cp-missing = Dat aansluitpunt bestaat niet meer.
# Where a person changes a row another command owns, as Properties names it ("This row is changed with …").
where-edited-canvas = het tekenvlak
where-edited-junction = Volgorde van aftakking… (Tekenen ▸ Verbinden)
where-edited-company-standard = Nieuwe bedrijfsstandaard… (Project)
where-edited-check-level = Controleniveau… (Project ▸ Inrichting)
where-edited-text-styles = Tekststijlen… (Project ▸ Inrichting)
where-edited-route = Routeren (Tekenen ▸ Verbinden)
where-edited-supply-in = Binnenkomende voeding markeren… op het punt
where-edited-stock = Werkplaatsvoorraad in Artikelen (Project ▸ Voorraad bewerken…)
where-edited-label-file = Labelbestand… (Uitvoer)
# Why Properties shows a row read-only that a command could set (the narrowing table), and where a human-only
# command's confirmed step is when nothing names it.
narrowed-sign-off = ingesteld bij de aftekening volgens de vier-ogenregel, met Controle ▸ Revisie ▸ Auteur instellen en Goedkeuren
narrowed-item-kind = de soort van een pagina-item kan niet worden gewijzigd, dus verwijder het item en plaats een ander
narrowed-marker-wires = om de draden van een markering te wijzigen, verwijdert u de markering en plaatst u een andere
narrowed-panel-view = wijzig het aanzicht van een paneelpagina in de Eigenschappen van de pagina, onder Plaataanzicht
narrowed-own-page = het kan niet naar een andere pagina worden verplaatst, dus verwijder het en plaats het op de andere pagina
narrowed-mounted-sensor = een gemonteerde sensor heeft dezelfde plaats als de actuator, dus stel dit in op de actuator
narrowed-released = vrijgegeven in { $p0 }, dus wijzigingen komen in de open revisie
narrowed-potentials = een van deze potentialen heeft nog geen definitie, dus selecteer alleen die potentiaal om naam, type of spanning in te vullen
narrowed-revision-label = dit is de notatie van de revisielabels, die niet in het venster wordt ingesteld. Het label van de open revisie bewerkt u in Titelblokvelden… (Pagina)
human-only-step = een aparte stap die u bevestigt
clearance-none = geen
clearance-sides = links { $p0 }, rechts { $p1 }, boven { $p2 }, onder { $p3 }, vóór { $p4 } mm
footprint-unknown = onbekend
refusal-input-pin-form = “{ $p0 }” is geen aansluitpunt. Vul het kenmerk van het apparaat en de aanduiding van het punt in, zoals -104A1:A.
refusal-input-pin-none = { $p0 } heeft geen aansluitpunt { $p1 }. De aansluitpunten zijn { $p2 }.
refusal-input-pin-many = { $p0 } heeft meer dan één aansluitpunt { $p1 }. Geef het punt van één apparaat op.
refusal-input-form-elsewhere = Dit kan hier niet worden gemaakt. Gebruik { $p0 }.
refusal-input-form-needs = De waarde komt na het woord. Typ het woord, een spatie en de waarde.
where-edited-cable-cores = Aders verbinden… (Tekenen ▸ Verbinden)
where-edited-bridge = Klemmen bruggen (Tekenen ▸ Verbinden)
refusal-input-range-words = “{ $p0 }” is geen bereik. Vul twee hele getallen in, zoals 100–199.
refusal-input-grid-words = “{ $p0 }” is geen beschikbaar raster. Kies een raster uit de lijst, zoals 4 mm.
where-edited-renumber-pages = Pagina's hernummeren… (Pagina ▸ Volgorde)
where-edited-crossings = Kruisingen als sprongen tonen (Tekenen ▸ Verbinden)
where-edited-rack = het rek van het station, door de kaart of het ventiel naar de juiste positie te slepen
where-edited-bind-channel = het slepen van de rij van het kanaal naar zijn aansluiting op het tekenvlak
where-edited-anchor-policy = het scriptcommando Ankerbeleid instellen. In het venster kan dit nog niet.
where-edited-set-property = het scriptcommando Eigenschap instellen. In het venster kan dit nog niet.
where-edited-set-project-settings = het scriptcommando Projectinstellingen instellen. In het venster kan dit nog niet.
where-edited-bus-plugs = de rij Stekkers, die het kabelformulier van de busleiding opent
where-edited-safety-data = Veiligheidsgegevens…, op de rij van de module in de PLC-navigator
where-edited-plc-import = Uit PLC-software importeren… (PLC)
where-edited-new-station = Nieuw station… (PLC)
where-edited-title-block = Titelblokvelden… (Pagina)
where-edited-own-fields = de rijen van de eigen velden, en Nieuw eigen veld…
where-edited-tech-data = de rijen van de technische gegevens van het apparaat
where-edited-strip-editor = Klemmenstrookeditor (Bewerken)
where-edited-cp-rows = de rijen van de aansluitpunten in de Eigenschappen van het apparaat
where-edited-text-slots = Tekst verbergen en Tekstpositie herstellen, op de tekst van een symbool op het tekenvlak
where-edited-list-columns = Lijstkolommen… (Uitvoer)
where-edited-own-rows = Eigen rijen… (Uitvoer)

# De labels van de rijen die het programma zelf in het eigenschappenraster maakt (een afgeleide rij, een indelingsrij): een
# sleutel per rij, in de taal van het venster geschreven waar de rij getekend wordt.
row-numbered = { $p0 } { $p1 }
field-word-cable-core = Kabelader
field-device-derived-plug = Stekker
field-representation-derived-solenoid-of = Ventiel
field-representation-derived-bus-symbol = Getekend met
field-function-derived-sockets = Aansluitingen
field-device-derived-main-location = Hoofdlocatie
field-device-derived-position = Ventielpositie
field-device-derived-valve-positions = Ventielposities
field-device-derived-bridge = Brug
field-connection-derived-from-end = Afwerking van
field-connection-derived-from-marker = Merker van
field-connection-derived-from-part = Artikel van
field-connection-derived-number = Draadnummer
field-connection-tube-number = Slangnummer
field-connection-derived-way = Route
field-connection-derived-bus-cable = Kabel
field-connection-derived-bus-plugs = Stekkers
field-connection-derived-to-end = Afwerking naar
field-connection-derived-to-marker = Merker naar
field-connection-derived-to-part = Artikel naar
field-device-derived-structure-function = Effectieve functie
field-device-derived-structure-location = Effectieve locatie
field-representation-derived-xref = Kruisverwijzing
field-representation-derived-quiet-text = Tekst die hier niet staat
field-word-carrier = Drager
field-word-centre-x = Midden X
field-word-centre-y = Midden Y
field-word-description = Omschrijving
field-word-fill = Vulling
field-word-group = Groep
field-word-height = Hoogte
field-word-insulation = Isolatie
field-word-label = Label
field-word-label-mode = Labelmodus
field-word-length = Lengte
field-word-locked = Vergrendeld
field-word-medium = Medium
field-word-pe-bond = PE-potentiaalverbinding
field-word-position = Positie
field-word-cp-item = Aansluitpunt
field-word-profile = Profiel
field-word-shielded = Afgeschermd
field-word-start-x = Begin X
field-word-start-y = Begin Y
field-word-end-x = Eind X
field-word-end-y = Eind Y
field-word-surface = Vlak
field-word-twisted = Getwist
field-word-user-defined = Door de gebruiker gedefinieerd
field-word-value-sets = Waardensets
field-word-width = Breedte
field-word-wire-part = Draadartikel
field-project-derived-company-name = Bedrijfsnaam
field-project-settings-workshop-label-profile = Labelbestand
field-word-labels = Labels
field-device-derived-plc = PLC
field-device-derived-variant = Variant
field-device-derived-gland = Wartel
field-device-derived-gland-hole = Wartelgat
field-device-derived-cabinet = Kast
field-function-derived-supply-place = Komt van
field-function-derived-supply-device = Apparaat of klemmenstrook daar
field-placement-derived-holes-item = Gat
field-placement-derived-holes-item-omit = Weglaten
field-placement-derived-inside-depth = Diepte naar binnen
field-carrier-derived-holes-item = Gat
field-carrier-derived-holes-item-omit = Weglaten
field-mounting-surface-derived-holes = Gaten
field-surface-feature-derived-kind = Soort
field-surface-feature-derived-size = Grootte
field-surface-feature-derived-purpose = Voor
field-surface-feature-derived-made = Gemaakt
field-surface-feature-derived-gland = Wartel
field-word-datum = Gemeten vanaf
field-word-measured-from = Gemeten vanaf
field-word-edge-margin = Randstrook
field-word-hinge = Scharnier
field-word-colour = Kleur
field-word-csa = Doorsnede
field-word-device = Apparaat
field-word-document-kind = Documentsoort
field-word-function = Functie
field-word-functional-assignment = Functietoewijzing
field-word-installation-site = Installatieplaats
field-word-kind = Soort
field-word-location = Locatie
field-word-name = Naam
field-word-part = Artikel
field-word-terminal = Klem
field-word-tube = Slang
field-word-type = Type
field-word-wire = Draad
field-word-potential = Potentiaal
field-word-voltage = Spanning
field-word-fed-from = Gevoed uit
field-word-gives = Uitgangsspanning
field-word-protected-by = Beveiligd door
field-word-channel = Kanaal
field-word-tag = Kenmerk
field-word-free-length = Vrije lengte
field-word-inner-area = Binnenoppervlak
field-word-wires = Draden
field-word-behind-door = Achter de deur
field-word-clearance = Vrije ruimte
field-word-footprint = Grondvlak
field-word-front = Voorzijde
field-word-reaches = Reikwijdte
field-word-realised-part = Uitgevoerd artikel
field-word-rotation = Draaiing
field-word-ways = Routes
props-cp-pin = Aansluitpunt { $p0 }
props-cp-pin-of = { $p0 } · aansluitpunt { $p1 }
props-solenoid = Magneetspoel { $p0 }
# A cylinder's sensors and a sensor's mount and input (doc 11 §3.4).
field-device-derived-driven-by = Aangestuurd door
field-device-derived-mounted-on = Gemonteerd op
field-device-derived-sensor-draw = Elektrisch symbool
field-device-derived-sensor-input = Ingang
field-device-derived-sensor = Sensoren
sensor-row-add = — toevoegen…
sensor-link-add = Sensoren toevoegen…
sensor-link-draw = Op een elektrische pagina tekenen…
sensor-link-plug = In een ingang steken…
sensor-link-plug-instead = In plaats daarvan insteken…
sensor-draw-not-drawn = niet getekend
sensor-draw-none = het artikel heeft er geen
sensor-link-go = Ga naar { $p0 }
sensor-input-row-wired = { $p0 }, bedraad
sensor-position-unknown = stand
sensor-position-unread = de stand moet ingetrokken, uitgeschoven of tussenstand n zijn
sensor-part-unresolved = de definities van het artikel ontbreken in alle bibliotheken: { $p0 }
drive-misfit-thread = De schroefdraad { $p0 } van { $p1 } past niet in poort { $p2 } van { $p3 } ({ $p4 }).
drive-misfit-stem = De steeknippel van { $p0 } mm van { $p1 } past niet in poort { $p2 } van { $p3 } ({ $p4 } mm).
drive-misfit-kind = { $p0 } en { $p1 }. Ze passen niet in elkaar.
drive-end-external = { $p0 } heeft een buitendraad
drive-end-stem = { $p0 } heeft een steeknippel
drive-port-internal = poort { $p0 } van { $p1 } heeft een binnendraad
drive-port-push-in = poort { $p0 } van { $p1 } is een insteek voor een slang
drive-port-barb = poort { $p0 } van { $p1 } is een slangpilaar
sensor-none-waiting = geen van deze sensoren heeft een ingang nodig. Ze zijn allemaal ingestoken of bedraad.
sensor-inputs-short = { $p0 } heeft { $p1 } vrije ingangen voor { $p2 } sensoren. Kies minder sensoren of een ander station.
sensor-terminal-inputs-short = { $p0 } heeft te weinig vrije ingangen (vrij: { $p1 }, in te steken sensoren: { $p2 }, zonder ingang: { $p3 }). Voeg een ingangsmodule toe aan { $p0 }, of steek de sensoren een voor een in.
# An actuator's air and force (doc 11 §5.7): its Duty group's rows, its cells in the tables and why one reads —.
field-device-derived-air = Lucht en kracht
field-device-derived-air-why = Lucht en kracht
field-device-derived-air-pressure = Druk
field-device-derived-air-force-adv = Kracht bij uitschuiven
field-device-derived-air-force-retr = Kracht bij intrekken
field-device-derived-air-load-share = Belastingsgraad
field-device-derived-air-cycle = Lucht per cyclus
field-device-derived-air-minute = Lucht per minuut
field-device-derived-air-flow = Benodigd debiet
via-air-rows = uit de maten van het artikel, de druk aan de poorten en de bedrijfsgegevens
via-air-above = boven { DECIMAL($p0) } %
air-row-none = —
air-row-pressure = { DECIMAL($p0) } bar · { $p1 }
air-row-pressure-range = { DECIMAL($p0) }–{ DECIMAL($p1) } bar · { $p2 }
air-row-force = { DECIMAL($p0) } N
air-row-share = { $p0 } %
air-row-cycle = { DECIMAL($p0) } Nl · slangen { DECIMAL($p1) }
air-row-cycle-approx = ≈ { DECIMAL($p0) } Nl · slangen ≈ { DECIMAL($p1) }
air-row-minute = { DECIMAL($p0) } Nl/min
air-row-minute-approx = ≈ { DECIMAL($p0) } Nl/min
air-row-flow = { DECIMAL($p0) } Nl/min · ventiel { DECIMAL($p1) } l/min
air-row-flow-no-valve = { DECIMAL($p0) } Nl/min
air-why-no-medium = De poorten van { $p0 } hebben geen medium. Stel het medium in bij de Eigenschappen van de persluchtvoeding, onder Medium. Is er geen persluchtvoeding, teken er dan een op een fluïdpagina.
air-why-no-pressure = Het medium van { $p0 } is geen perslucht boven 0 bar, dus kracht en lucht worden niet berekend
air-why-no-part = { $p0 } heeft geen artikel, dus kracht en lucht worden niet berekend
air-why-not-sized = { $p0 } heeft geen { $p1 }, dus kracht en lucht worden niet berekend
air-link-edit-part = Artikel bewerken…
air-link-choose-part = Artikel kiezen…
air-edit-part = — Artikel bewerken…
air-choose-part = — Artikel kiezen…
air-edit-part-note = { $p0 } · Artikel bewerken…
table-reason-air-no-medium = de poorten hebben geen medium
table-reason-air-no-pressure = het medium is geen perslucht boven 0 bar
table-reason-air-no-part = er is geen artikel gekozen
table-reason-air-not-sized = bij het artikel zijn geen maten ingevuld
table-reason-air-no-cycles = er zijn geen cycli per minuut ingevuld
props-port = Poort { $p0 }
props-port-plug = dicht met blindstop { $p0 }
props-port-plug-no-part = dicht met een blindstop, geen artikel
props-port-silencer = dicht met geluiddemper { $p0 }
props-port-silencer-no-part = dicht met een geluiddemper, geen artikel
props-port-behind = erachter { $p0 }
# The line to a fitting screwed into a port, which is no tube: the head of its Properties, the line under it, its Tube number.
line-screwed-in = Ingeschroefd
line-screwed-in-where = { $p0 } in poort { $p1 } van { $p2 }
line-pushed-in = Ingestoken
line-joint-port-where = { $p0 } poort { $p1 } in poort { $p2 } van { $p3 }
line-screwed-in-no-number = geen, omdat het apparaat rechtstreeks in de poort zit. Vul een slangartikel of een lengte in om er een slang van te maken.
props-signal = Signaal { $p0 }
props-address-profinet = Apparaatnaam en IP
props-address-profibus = Stationsadres
field-word-product = Product
field-word-place = Plaats
field-word-notice = Mededeling
field-device-derived-printed-label = Gedrukt label
choice-page-based = Per pagina
block-untitled = zonder titel

# De leden van een record die het programma zelf op naam schrijft of leest en die zijn schema niet kent: die van een importeur, elk bij
# zijn bron genoemd (`qet.*`, `eplan.*`), het bedrijfslogo, de standaard van het project voor draden.
member-qet-label = QET-label
member-qet-structure = QET-structuur
member-qet-info = QET-info
member-qet-folio = QET-folio
member-qet-properties = QET-eigenschappen
member-qet-project-properties = QET-projecteigenschappen
member-qet-designation = QET-aanduiding
member-qet-num = QET-nummer
member-qet-titleblock = QET-titelblok
member-qet-function = QET-functie
member-qet-tension-protocol = QET-spanning en protocol
member-qet-color = QET-aderkleur
member-qet-section = QET-doorsnede
member-eplan-part = EPLAN-artikel
member-eplan-structure = EPLAN-structuur
field-word-logo = Bedrijfslogo
field-word-params = Parameters

## A PLC exchange the project or the file does not allow

plc-no-config = Het project heeft geen PLC-configuratieproject, dus er is niets uit te wisselen.
plc-config-several = Het project heeft meerdere PLC-configuratieprojecten ({ $p0 }). Geef er een op.
plc-config-named = Het project heeft geen PLC-configuratieproject “{ $p0 }”. De beschikbare projecten zijn { $p1 }.
plc-config-named-none = PLC-configuratieproject “{ $p0 }” is niet gevonden. Het project heeft geen PLC-configuratieprojecten.
plc-no-station = Het configuratieproject heeft geen station met het kenmerk “{ $p0 }”.
plc-invalid-symbols = De export wordt geblokkeerd door EW-PLC-005: { $p0 }
plc-tag-table-columns = het blad is geen PLC-tagtabel. De kolom “{ $p0 }” of de kolom “{ $p1 }” ontbreekt.
plc-instrument-columns = de tabel is geen instrumentenlijst. De kolom “{ $p0 }” of de kolom “{ $p1 }” ontbreekt.
plc-instrument-signal = rij { $p0 }: het signaaltype van { $p1 } is “{ $p2 }”. Dit moet DI, DO, AI of AO zijn.
plc-instrument-twice = rij { $p0 }: het kenmerk { $p1 } staat twee keer in de lijst
plc-unwritable-rows = De PLC-tagtabel zou { $p0 } rijen hebben, maar het maximum is { $p1 }. Exporteer minder stations.
plc-unwritable = De PLC-tagtabel kan niet als werkmap worden geschreven.

## An import that is not applied, a re-import of a file that is no earlier import, a parts import that needs a bump

import-apply-too-large = { $p0 } is te groot voor één import (maximaal { $p1 } records). Er is niets geïmporteerd.
import-apply-no-lineage = De importherkomst ontbreekt. Er is niets geïmporteerd.
import-not-a-reimport = { $p0 } is geen eerdere import van dit project. Importeer het in een nieuw project.
dxf-cache = Het bestand van de ondergrond kon niet in de ondergrondcache worden opgeslagen. Sluit het in plaats daarvan in.
catalog-needs-bump-row = regel { $p0 }: { $p1 } ({ $p2 })
catalog-needs-bump = { $count ->
        [one] 1 artikel is gewijzigd sinds de versie is gepubliceerd. Voer de import uit met `--bump` om het als de volgende patchversie op te slaan. Gewijzigd: { $rows }
       *[many] { $n } artikelen zijn gewijzigd sinds de versies zijn gepubliceerd. Voer de import uit met `--bump` om ze als de volgende patchversie op te slaan. Gewijzigd: { $rows }
    }

# Een eigen tabel die een import leest, geweigerd: symbol-map.csv naast een QElectroTech-bestand, fndef-map.toml met de
# EPLAN-functiedefinities. $p0 het bestand; de plaats erin; wat er mis is.
map-file-unreadable = { $p0 } kan niet worden gelezen
map-file-too-large = { $p0 } is groter dan { $p1 }, het maximum voor zo'n tabel
map-file-at = { $p0 }, regel { $p1 }: { $p2 }
map-file-at-column = { $p0 }, regel { $p1 }, kolom “{ $p2 }”: { $p3 }
map-file-at-place = { $p0 }, regel { $p1 }, teken { $p2 }: { $p3 }
symbol-map-unknown-column = de kolom “{ $p0 }” is niet geldig in een symbooltabel. De geldige kolommen zijn { $p1 }.
symbol-map-missing-column = de kolom “{ $p0 }” ontbreekt
symbol-map-no-element = de rij heeft geen elementdefinitie
symbol-map-mapped-already = “{ $p0 }” is al gekoppeld op regel { $p1 }
symbol-map-no-function = de rij heeft geen functiedefinitie
symbol-map-unknown-function = de starterbibliotheek heeft geen functiedefinitie met de sleutel “{ $p0 }”
symbol-map-not-bound = “{ $p0 }” is geen spoel, contact, klem of onderbrekingspunt. Een symbooltabel kan alleen voor deze functies worden gebruikt.
symbol-map-no-cp = “{ $p0 }” heeft geen aansluitpunt “{ $p1 }”. De aansluitpunten zijn { $p2 }.
symbol-map-cp-twice = het aansluitpunt “{ $p0 }” staat er twee keer in
symbol-map-no-text = “{ $p0 }” is geen bekende tekst. Vul “label”, “user”, “-” of de naam van een elementinformatie in.
symbol-map-not-taken-coil = deze kolom moet leeg zijn bij een spoel
symbol-map-not-taken-contact = deze kolom moet leeg zijn bij een contact
symbol-map-not-taken-terminal = deze kolom moet leeg zijn bij een klem
symbol-map-not-taken-ip = deze kolom moet leeg zijn bij een onderbrekingspunt
fndef-map-not-toml = dit is geen TOML
fndef-map-not-rows = dit is geen tabel van rijen. Elke rij “[[map]]” heeft een category, group, id, fndef en zo nodig kind nodig, elk als tekst tussen aanhalingstekens.
fndef-map-row-incomplete = de rij heeft een category, een group en een fndef nodig, en de id mag niet leeg zijn
fndef-map-unknown-fndef = “{ $p0 }” is geen functiedefinitie van de starterbibliotheek
ewz-unreadable = het kan niet worden gelezen
ewz-too-large = het is groter dan het maximum van { $p0 } voor een .ewz
ewz-entry-name = { $p0 }: “{ $p1 }”
ewz-entry-twice = het bevat het bestand “{ $p0 }” twee keer
ewz-limit = het bevat meer dan in een .ewz is toegestaan
ewz-entry-damaged = het bestand “{ $p0 }” in het archief is beschadigd
ewz-form = het is geen geldige .ewz
ewz-not-project-file = het bevat “{ $p0 }”, en dat is geen projectbestand
ewz-pending = het manifest heeft nog geen hash voor “{ $p0 }”, omdat het project is samengevoegd
ewz-hash = de inhoud van “{ $p0 }” komt niet overeen met het manifest
ewz-missing = “{ $p0 }” staat in het manifest maar ontbreekt in het archief
ewz-extract-exists = de map “{ $p0 }” bestaat al op die plaats. Een .ewz kan alleen in een nieuwe map worden uitgepakt.
ewz-extract-staging = de map “{ $p0 }” van een andere of onderbroken uitpakactie staat er nog naast. Verwijder de map en probeer het opnieuw.
ewz-extract-unwritable = “{ $p0 }” kon niet worden geschreven
ewz-extract-verify = “{ $p0 }” is niet correct geschreven
ewz-extract-not-durable = de map “{ $p0 }” is volledig uitgepakt, maar de schijf heeft het schrijven niet bevestigd. Bij een stroomstoring kan de map verloren gaan.
ewz-pack-unsaved = het project is nog niet opgeslagen. Sla het eerst op.
ewz-pack-incomplete = het project wordt nog opgeslagen. Wacht tot dit klaar is en exporteer dan opnieuw.
ewz-pack-changed = “{ $p0 }” is door een ander programma op de schijf gewijzigd sinds het project is opgeslagen
ewz-pack-changed-since-open = “{ $p0 }” is op de schijf gewijzigd sinds het project is geopend. Open het project opnieuw.
ewz-pack-merged = het project is samengevoegd en sindsdien niet opgeslagen. Sla het eerst op.
ewz-pack-unreadable = een bestand van het project kan niet worden gelezen: { $p0 }
ewz-pack-too-many = het project heeft { $p0 } bestanden, maar het maximum voor een .ewz is { $p1 }. Deel in plaats daarvan de projectmap.
ewz-pack-not-git = “{ $p0 }” is geen git-bestand dat in een .ewz kan worden opgenomen
texts-stepped-aside = De teksten van { $p0 } zijn verplaatst, omdat er nu iets anders op hun plaats staat.
texts-stepped-aside-one-more = De teksten van { $p0 } en nog 1 symbool zijn verplaatst, omdat er nu iets anders op hun plaats staat.
texts-stepped-aside-more = De teksten van { $p0 } en nog { $p1 } symbolen zijn verplaatst, omdat er nu iets anders op hun plaats staat.
pins-on-one-point = { $p0 } staat op { $p1 }, maar op de pagina is er geen draad tussen.
pins-on-one-point-tube = { $p0 } staat op { $p1 }, maar op de pagina is er geen slang tussen.
texts-of-ip = onderbrekingspunt { $p0 }
texts-of-sensor-mark = de markering van sensor { $p0 }
notice-titleblock-notice-cut = De mededeling past niet op haar plaats in het titelblok. Kort haar in of kies een kleinere teksthoogte.

# Het soort van een pagina, zoals de paginalijst, de paginatabel, Eigenschappen en Nieuwe pagina het noemen.
choice-title-page = Voorblad
    .was = Titelpagina
choice-table-of-contents = Inhoudsopgave
choice-section-divider = Sectiescheiding
choice-graphic = Afbeelding
choice-single-line = Eenlijnschema
choice-multi-line = Meerlijnschema
choice-overview = Overzicht
choice-bus-topology = Bustopologie
choice-fluid = Fluïdtechniek
    .was = Fluïdum
choice-assembly-overview = Samenbouwoverzicht
choice-panel-layout = Paneellayout
choice-model-view = Modelaanzicht
choice-external-document = Extern document
choice-report = Rapport
