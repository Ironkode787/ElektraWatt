# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of `ew-api` in nl-NL: what the session refuses or names: the edits of a table, the part editor, the find
# pane's fields, the symbol importers, the libraries' states. Every key of the en-GB file of the same name, with the
# same arguments; a message missing here falls back to en-GB. Product and file names, rule IDs, command names, key
# caps, identifiers and units are not translated.

ports-plugged-with = { $p0 } dicht gezet met { $p1 }.
ports-plugged-none-fits = { $p0 } dicht gezet. Geen blindstop past in { $p1 }: maak er een in Artikelen, daarna geeft Koppelingen voorstellen… hem aan deze poorten.
ports-plugged-no-size = { $p0 } dicht gezet. Het artikel van het ventiel noemt geen schroefdraad of steekmaat voor deze poorten: geef ze er een in Artikelen.
ports-first = Poorten { $p0 } van { $p1 }
ports-first-one = Poort { $p0 } van { $p1 }
ports-next = poorten { $p0 } van { $p1 }
ports-next-one = poort { $p0 } van { $p1 }
ports-and = {" en "}
error-part-length = “{ $p0 }” is geen lengte: geef millimeters, zoals 45 of 22,5.
error-part-lengths-comma = “{ $p0 }” is als één maat of als twee te lezen: zet een spatie tussen twee maten en een punt in een maat zoals 6.35.
error-part-above-zero = Geef bij { $p0 } een lengte groter dan 0 mm, zoals 32.
error-part-hole-incomplete = Gat { $p0 } heeft { $p1 } nodig.
part-hole-cell-x = zijn X
part-hole-cell-y = zijn Y
part-hole-cell-kind = zijn soort
part-hole-cell-size = zijn maat
part-hole-and = {" en "}
error-part-cell-needed = Rij { $p0 } heeft hier een waarde nodig: alleen een waarde die leeg mag blijven kan worden weggelaten.
error-part-value-needed = Geef ook { $p0 } op: het artikel kan niet met de andere waarden en zonder deze worden opgeslagen.
error-part-row-twice = Rij { $p0 } geeft { $p1 } { $p2 }, net als een eerdere rij: geef elke rij een eigen.
error-part-row = Rij { $p0 }, { $p1 }: { $p2 }.
error-parts-written-partly = { $p0 } opgeslagen; { $p1 } niet opgeslagen, omdat hun bibliotheek niet geschreven kon worden: { $p2 }
error-part-gland-incomplete = Een wartel heeft zijn schroefdraad nodig en de kleinste en grootste kabel die hij afdicht.
error-part-gland-range = De grootste kabel die een wartel afdicht kan niet kleiner zijn dan de kleinste.
error-part-range-end = Een bereik van posities vraagt zowel de minste als de meeste posities: vul beide in, of maak beide leeg voor een ventieleiland van één maat.
error-order-code-names-part = Bestelcode { $p0 } bestelt { $p1 } in de stuklijst: verwijder hem bij Bestelcodes in Eigenschappen.
error-order-code-text = { $p0 } kan geen bestelcode zijn: een bestelcode is één regel tekst.
label-order-code = Bestelcode { $p0 }
error-part-hole-off = Gat { $p0 } op { $p1 }, { $p2 } mm ligt buiten de voorkant, die { $p3 } × { $p4 } mm is: het midden wordt gemeten vanaf de linkeronderhoek van de voorkant.
error-part-front-round = Een ronde voorkant heeft dezelfde breedte en hoogte nodig: geef beide bij Afmetingen en montage, of kies Rechthoek.
error-part-outline-locked = Een artikel uit een bibliotheek houdt zijn vooraanzicht: Contour importeren… wijzigt een eigen artikel van het project of een nieuw artikel.
error-part-outline-unreadable = { $p0 } is niet te lezen: { $p1 }
error-part-accessory = Geen artikel heeft nummer { $p0 }
# A number typed for a part: $p0 the number, $p1 the makers that have it, $p2 the first of them before the number.
error-part-several-makers = Meer fabrikanten hebben het nummer { $p0 }: { $p1 }. Schrijf de fabrikant voor het nummer: { $p2 }.
error-stock-kind = { $p0 } is geen draad, adereindhuls, merker of kabelwartel: de voorraad houdt alleen die
error-stock-gone = Het artikel staat niet meer in zijn bibliotheek: het kan niet in de voorraad
stock-follows-gland = De wartel is nu { $p0 } voor { $p1 }.
stock-follows-no-gland = Geen wartel uit de voorraad dicht { $p0 } nu af.
stock-follows-hole = Het gat past niet meer bij de wartel voor { $p0 }: Controleren vindt het, en de oplossing maakt het zo groot als de wartel.
stock-follows-taken = { $p0 } nu gebruikt: { $p1 }.
stock-follows-dropped = { $p0 } niet meer gebruikt: { $p1 }.
stock-follows-nothing = Niets in het project veranderde mee.
error-part-accessory-kind = { $p0 } is geen toebehoren: een draad, adereindhuls of merker wordt van de draden geteld. Voeg het in plaats daarvan toe aan de werkplaatsvoorraad, op zijn blad in Artikelen.
reason-no-terminal-def = Het project heeft geen klemdefinitie om in te voegen
reason-no-accessory-part = Het project heeft geen artikel voor dit toebehoren; sluit er eerst een in
refusal-accessory-none-end-plate = Er staat nog geen eindplaat in Artikelen. Maak er een in Artikelen (soort Toebehoren, soort toebehoren Eindplaat), of kies een artikel.
refusal-accessory-none-partition = Er staat nog geen scheidingsplaat in Artikelen. Maak er een in Artikelen (soort Toebehoren, soort toebehoren Scheidingsplaat), of kies een artikel.
refusal-accessory-none-cover = Er staat nog geen afdekking in Artikelen. Maak er een in Artikelen (soort Toebehoren, soort toebehoren Afdekking), of kies een artikel.
refusal-accessory-none-marker = Er staat nog geen markeringsdrager in Artikelen. Maak er een in Artikelen (soort Toebehoren, soort toebehoren Markeringsdrager), of kies een artikel.
refusal-accessory-unsaid-end-plate = Geen artikel in Artikelen zegt dat het een eindplaat is. Noem een artikel, of stel de Soort toebehoren van een artikel in bij Artikelen.
refusal-accessory-unsaid-partition = Geen artikel in Artikelen zegt dat het een scheidingsplaat is. Noem een artikel, of stel de Soort toebehoren van een artikel in bij Artikelen.
refusal-accessory-unsaid-cover = Geen artikel in Artikelen zegt dat het een afdekking is. Noem een artikel, of stel de Soort toebehoren van een artikel in bij Artikelen.
refusal-accessory-unsaid-marker = Geen artikel in Artikelen zegt dat het een markeringsdrager is. Noem een artikel, of stel de Soort toebehoren van een artikel in bij Artikelen.
note-accessory-unsaid-end-plate = Geen artikel in Artikelen zegt dat het een eindplaat is. Kies er een onder Soort niet opgegeven, of stel zijn Soort toebehoren in bij Artikelen.
note-accessory-unsaid-partition = Geen artikel in Artikelen zegt dat het een scheidingsplaat is. Kies er een onder Soort niet opgegeven, of stel zijn Soort toebehoren in bij Artikelen.
note-accessory-unsaid-cover = Geen artikel in Artikelen zegt dat het een afdekking is. Kies er een onder Soort niet opgegeven, of stel zijn Soort toebehoren in bij Artikelen.
note-accessory-unsaid-marker = Geen artikel in Artikelen zegt dat het een markeringsdrager is. Kies er een onder Soort niet opgegeven, of stel zijn Soort toebehoren in bij Artikelen.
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
refusal-strip-end-bracket = De eindsteunen van { $p0 } volgen uit de rail, één aan elk eind. Kies hun artikel op een rij Eindsteun.
refusal-strip-no-bracket = { $p0 } heeft geen artikel voor zijn eindsteunen om weg te laten.
refusal-strip-gesture-alone = invoegen of verplaatsen is een handeling op zich
refusal-strip-no-part = het project heeft geen artikel “{ $p0 }” van soort { $p1 }
refusal-strip-no-part-either = het project heeft geen artikel “{ $p0 }” van soort { $p1 } of { $p2 }
refusal-strip-not-strip = het apparaat is geen klemmenstrook
refusal-strip-not-terminal = de rij is geen klem
refusal-strip-terminal-strip = de klemmenstrook van de klem is geen klemmenstrook
refusal-strip-insert-count = voeg ten minste één klem in
refusal-strip-designation-one = een aanduiding benoemt één klem
refusal-strip-unknown = het project heeft geen klemmenstrook { $p0 }; kies er een uit de lijst, of Nieuwe strook
table-accessory-row = rij met toebehoren
table-pos-move = rijen verplaatsen met Alt+Up en Alt+Down
table-no-bridge = de klem heeft geen brug
table-bridge-how = markeer de rijen van twee of meer klemmen van de strook en druk op F2 in deze kolom, of kies Klemmen bruggen in het menu van een klem op de pagina
reason-swap-two-cores = Markeer twee aders van één kabel
reason-swap-cores-unwired = Geen van beide aders heeft een verbinding
# A damaged copy written from its library, with the version written.
refusal-words-copy-at-version = { $p0 } in versie { $p1 }
refusal-words-part-kind = { $p0 }
refusal-words-cp-other-page = een aansluitpunt van een andere pagina
# The property grid's own parse errors: a typed value that is not one of its field's type.
refusal-input-scale = “{ $p0 }” is geen schaal; typ 1:n met n een geheel getal van 1 tot en met 4294967295
refusal-input-decimal = “{ $p0 }” is geen decimaal getal
refusal-input-out-of-range = “{ $p0 }” ligt buiten het bereik
refusal-input-awg = “{ $p0 }” is geen AWG-maat
refusal-input-mm = “{ $p0 }” is geen lengte: typ millimeters (ten hoogste 6 decimalen), of de lengte met haar eenheid, zoals 2 m of 35 cm
refusal-input-rect = “{ $p0 }” is geen rechthoek: typ de plaats en de grootte in millimeters, zoals 20; 15 mm · 60 × 40 mm
refusal-input-point = “{ $p0 }” is geen punt: typ de twee coördinaten in millimeters, zoals 20; 15,5 mm
refusal-input-colour-alias = “{ $p0 }” is geen kleurcode; bedoelt u { $p1 } { $p2 }? Toegestaan: { $p3 }
refusal-input-colour = “{ $p0 }” is geen kleur die het programma kent; typ een code ({ $p1 }) of een naam zoals blauw
refusal-input-colour-none = geef één of twee kleurcodes
refusal-input-colour-count = een kleur heeft één of twee codes
refusal-input-text-control = een tekst heeft geen regeleinden of stuurtekens
refusal-input-yes-no = “{ $p0 }” is geen ja of nee
refusal-input-whole = “{ $p0 }” is geen geheel getal
refusal-input-bus-address = “{ $p0 }” is geen busadres: typ een stationsnummer, een PROFINET-naam met IP-adres, pos en alias (EtherCAT), port en nummer (IO-Link), of TBD
refusal-input-range = { $p0 } ligt buiten het bereik: een waarde moet tussen { $p1 } en { $p2 } liggen
refusal-input-below = { $p0 } is lager dan { $p1 }
refusal-input-above = { $p0 } is hoger dan { $p1 }
refusal-input-no-unit = “{ $p0 }” heeft geen eenheid; eenheden: { $p1 }
refusal-input-ac-dc = “{ $p0 }”: typ alleen het getal en de eenheid, zoals 24 V; DC of AC is het type van een potentiaal, in te stellen bij haar definitie
# Een getypte functie of locatie die niet te lezen is ($p0 het aspect, een zelfstandig naamwoord met een hoofdletter; $p1 zoals getypt).
typed-node-missing = { $p0 } “{ $p1 }” staat niet in het project. Maak die eerst in Projectstructuur; wat onder een andere staat, schrijf je erachter, zoals { $p2 }A1{ $p2 }B2.
typed-node-several = { $p0 } “{ $p1 }” komt meer dan eens voor in het project: schrijf een van { $p2 } voluit.
typed-node-other-aspect = “{ $p0 }” begint met { $p1 }, het teken van { $p2 }; { $p3 } begint met { $p4 }.
refusal-input-form = geen formulier van het project heet “{ $p0 }”; zijn formulieren: { $p1 }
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
refusal-input-shown = dit veld wordt getoond, niet bewerkt
refusal-tech-value = { $p0 } is geen technische waarde ({ $p1 }): typ een getal met zijn eenheid, zoals 16 A, of een woord, zoals C
refusal-tech-value-device = het apparaat staat niet in het project
refusal-input-no-part-copy = het project heeft geen artikelkopie “{ $p0 }”
refusal-input-part-other-kind = { $p0 } is een artikel van een andere soort: kies er een uit de lijst
error-no-part = Het project heeft geen artikel met het artikelnummer { $p0 }: kies een van de artikelen van het project uit de lijst
error-not-one-of = “{ $p0 }” is geen van de keuzes: { $p1 }.
refusal-input-not-a-value = “{ $p0 }” is geen van de waarden voor dit veld: { $p1 }
refusal-input-not-a-column-value = “{ $p0 }” is geen van de waarden: { $p1 }
refusal-input-ambiguous = “{ $p0 }” is op meer dan één manier te lezen: schrijf het zo dat het maar op één manier te lezen is
refusal-input-two-readings = “{ $p0 }” kan { $p1 } of { $p2 } betekenen. Typ wat u bedoelt.
refusal-input-quantity = “{ $p0 }” is geen hoeveelheid groter dan 0
refusal-input-not-a-field = “{ $p0 }” is geen veld van { $p1 }
refusal-input-plc-address = geef een adres (bijvoorbeeld Q0.1), auto, excluded of tbd
refusal-input-plc-target = “{ $p0 }” noemt geen apparaat met een functie als doel
refusal-ref-not-uuid = “{ $p0 }”: geen UUID
refusal-ref-no-record = “{ $p0 }”: het project heeft zo'n record niet
refusal-ref-section-number = “{ $p0 }”: een sectienummer is een geheel getal
refusal-ref-no-section = Het project heeft nog geen sectie { $p1 }: maak die met Nieuwe sectie… (de mapknop boven de paginalijst, of Pagina ▸ Nieuwe sectie…) en kies hem dan hier.
refusal-ref-no-folio = “{ $p0 }”: geen getekende pagina heeft dit folio
refusal-ref-folio-many = “{ $p0 }”: { $p1 } treffers (meer dan één getekende pagina heeft dit folio); gebruik `id:<uuid>`
refusal-ref-no-tag = “{ $p0 }”: geen apparaat drukt dit kenmerk af
refusal-ref-no-tag-forms = “{ $p0 }”: geen apparaat drukt dit kenmerk af; een verwijzing is een kenmerk (`-101Q1`, een klem als `-X1031:5`), `tag:<tag>`, `section:<number>`, `folio:<label>` of `id:<uuid>`
refusal-ref-ambiguous = “{ $p0 }” is dubbelzinnig: { $p1 } apparaten drukken dit kenmerk af ({ $p2 }); noem er één bij zijn volledige aanduiding of zijn `id:<uuid>`
refusal-ref-candidate = { $p0 } als “id:{ $p1 }”
refusal-ref-not-text = `ref` is een tekst `<kind>:<value>`
plc-export-unconfirmed = Nog geen import heeft de startadressen van de modules gezet, dus de adressen zijn die van dit project: controleer ze in de PLC-software, of importeer het bestand ervan met Import uit PLC
refusal-input-plc-slot = “{ $p0 }” is geen slot; geef een slotnummer (3), een rek en een slot (1.3) of auto
refusal-input-metres = “{ $p0 }” is geen lengte in meters (bijvoorbeeld 12,5 m)
# A clipboard fragment that does not read: its kind of failure and each line's reason.
refusal-fragment-not = het klembord bevat geen ElektraWatt-fragment
refusal-fragment-newer = gekopieerd uit een nieuwere ElektraWatt, die een nieuwer formaat schrijft ({ $p0 })
refusal-fragment-too-large = het fragment is te groot: { $p0 }
refusal-fragment-line = fragmentregel { $p0 }: { $p1 }
refusal-fragment-bytes = groter dan { $p0 }
refusal-fragment-line-bytes = regel { $p0 } is langer dan { $p1 }
refusal-fragment-line-depth = regel { $p0 } is dieper genest dan { $p1 }
refusal-fragment-records = meer dan { $p0 } elementen
refusal-fragment-object = een regel van een fragment is een JSON-object
refusal-fragment-header-line = regel 2 is de kop `$fragment`
refusal-fragment-older = gekopieerd uit een ouder ElektraWatt-formaat; open dat project eerst met deze versie en sla het op
refusal-fragment-kind = een element van de soort { $p0 } wordt niet geplakt (alleen apparaten, functies, symbolen, verbindingen, aftakkingen, potentiaaldefinities, mediumdefinities, media, pagina-elementen en structuurkaders)
refusal-fragment-id-twice = de identiteit van het element staat er twee keer
refusal-fragment-unknown-line = een onbekende `$`-regel
refusal-fragment-no-kind = een regel zonder `$k` is geen element
refusal-fragment-no-header = de kop `$fragment` ontbreekt
refusal-fragment-header-object = de kop `$fragment` is een object
refusal-fragment-header-member = de kop heeft geen “{ $p0 }”
refusal-fragment-format-text = `format` is een tekst
refusal-fragment-format-version = `format` { $p0 } is geen versie
refusal-fragment-project = `project` is een UUID
refusal-fragment-grid = `grid` is [num, den] van positieve gehele getallen
refusal-fragment-page-kind = `page_kind` is een tekst
refusal-fragment-anchor = `anchor` is [x, y] in nm
refusal-fragment-ghost = `ghost` is een lijst van [x0, y0, x1, y1]
refusal-fragment-free = `free` is een lijst van nummers van rechthoeken van `ghost`
refusal-fragment-node-object = `$node` is een object
refusal-fragment-node-members = `$node` heeft de leden id, aspect, path en aliases
refusal-fragment-node-needs = `$node` vraagt een identiteit, een aspect en een pad
refusal-fragment-name-needs = `$name` heeft de leden id en name, een identiteit en een tekst
refusal-fragment-node-aliases = `aliases` is een lijst van teksten
refusal-page-copy-page-twice = de pagina staat er twee keer
refusal-page-copy-grids = de gekopieerde pagina's hebben verschillende verbindingsrasters; kopieer de pagina's van elk raster apart
refusal-page-copy-code = { $p0 } is geen structuurcode
refusal-page-copy-ip-join = de onderbrekingspunten { $p0 } van de kopie zouden samengaan met de punten waarvan ze gekopieerd zijn; geef ze andere namen bij Hernoemen (bijvoorbeeld { $p1 } = { $p1 }.2)
refusal-macro-value-set-none = geen waardenset “{ $p0 }”: de macro heeft er geen
refusal-macro-value-set-unknown = geen waardenset “{ $p0 }”: de macro heeft { $p1 }
# revision.approve, revision.release and project.assets.purge: the refusals of ew-api's own.
refusal-revision-approve-direct = de goedkeuring wordt alleen vastgelegd door Revisie goedkeuren… op het opgeslagen project, dat eerst de vrijgavepoort laat draaien
refusal-revision-release-direct = de vrijgave wordt alleen geschreven door Revisie vrijgeven…, na de vrijgavepoort, het as-built-archief en de git-tag
refusal-purge-read-only = het project is alleen-lezen geopend; opruimen vraagt een project dat open is om te bewerken
refusal-purge-quarantined = het project heeft regels in quarantaine in { $p0 }; herstel ze vóór het opruimen
refusal-purge-unsaved = het project heeft niet-opgeslagen wijzigingen; sla op vóór het opruimen
refusal-purge-recovery = een onverwacht beëindigde sessie liet niet-opgeslagen wijzigingen in haar journaal; herstel of verwerp ze vóór het opruimen
refusal-purge-incomplete = de laatste opslag is onvolledig; die wordt eerst voltooid
refusal-purge-external = het project is op schijf gewijzigd; voeg de wijziging eerst samen
refusal-purge-stale = { $p0 } van de vermelde afbeeldingen kunnen niet meer worden opgeruimd; bekijk het voorbeeld opnieuw; er is niets verwijderd
# The form for one image.
refusal-purge-stale-one = 1 van de vermelde afbeeldingen kan niet meer worden opgeruimd; bekijk het voorbeeld opnieuw; er is niets verwijderd
refusal-purge-unreadable = een bestand van het project kon niet worden gelezen; er is niets verwijderd
refusal-purge-save = de opslag die de afbeeldingen verwijdert is mislukt: { $p0 }
refusal-purge-human-only = opruimen is alleen voor mensen: bevestig het in ElektraWatt of met ew project assets purge op de opdrachtregel; er is niets verwijderd
# Update from library of the damaged library copies: the refusals of ew-api's own.
refusal-update-copies-no-library = geen bibliotheek op deze computer heeft een leesbare versie van { $p0 }; er is niets geschreven
refusal-update-copies-misfit = de versies van de beschadigde kopieën in de bibliotheken passen niet bij het project, dat dan niet zou openen; er is niets geschreven
refusal-update-copies-locked = een andere sessie heeft het project open; er is niets geschreven
refusal-update-copies-read-only = het project kan alleen als alleen-lezen worden geopend, om een andere reden dan zijn beschadigde bibliotheekkopieën; er is niets geschreven
refusal-update-copies-findings = het project heeft andere integriteitsbevindingen, die het alleen-lezen houden; er is niets geschreven
refusal-update-copies-save = het bijwerken kon niet worden weggeschreven: { $p0 }
saveerr-read-only = het project is alleen-lezen
saveerr-lock-lost = het project is ergens anders geopend om te bewerken
saveerr-external = het project is op schijf gewijzigd
saveerr-failed = een bestand kon niet worden geschreven; op schijf is niets gewijzigd
saveerr-incomplete = het opslaan is onvolledig en wordt bij het volgende openen voltooid
saveerr-pending = een eerdere opslag is nog onvolledig
saveerr-generation-limit = dit project is zo vaak opgeslagen als zijn formaat toestaat; sla het op in een nieuwe map (Opslaan als…), waarmee de telling opnieuw begint
saveerr-other = het project kon niet worden geschreven
props-position-number = Typ een ventielpositie, zoals 2.
props-position-no-terminal = Het ventiel zit op geen ventieleiland: plaats het in het kader van het eiland, of gebruik Ventiel toevoegen in het menu van het eiland.
props-supply-no-mark = Het punt heeft geen voedingsmarkering: klik er met rechts op en kies eerst Voeding komt hier binnen…
refusal-layout-length = Typ een lengte in millimeters, zoals 158.5.
refusal-variant-no-part = Het apparaat heeft geen artikel met varianten.
refusal-variant-unknown = { $p0 } heeft geen variant { $p1 }; kies er een uit de lijst.
refusal-length-no-holder = Er is geen lengte ingesteld: een brug, een ader van een kabel en een stuk dat meer draden delen hebben geen eigen lengte. Selecteer alleen draden.
refusal-end-no-holder = Deze draad heeft geen eigen verbinding voor zijn einde: elke verbinding ervan deelt hij met een andere draad.
refusal-end-treatment-unknown = { $p0 } is geen afwerking; kies adereindhuls, twin-adereindhuls, ringkabelschoen of kaal.
refusal-end-part-unknown = Het project bevat geen artikel van een adereindhuls of ringkabelschoen { $p0 }; kies er een uit de lijst.
refusal-gland-part-unknown = Het project bevat geen wartelartikel { $p0 }: kies een wartel met Artikel kiezen….
fill-not-no-part = nog geen artikel: geef er een met Artikel kiezen…
fill-not-stated = artikel { $p0 } zegt niet waarop het gemonteerd wordt: vul Montage op in bij Artikelen
fill-not-otherwise = { $p0 }, niet op een rail
refusal-layout-length-comma = Typ een lengte in millimeters, zoals 158,5.
refusal-layout-lengths-two = Typ twee lengtes in millimeters, zoals 40, 740.
refusal-layout-hole-row = Die rij noemt geen gat van het patroon.
refusal-layout-lengths-two-comma = Typ twee lengtes in millimeters, zoals 40; 740.
refusal-layout-lengths-three = Typ drie lengtes in millimeters, zoals 10, 20, 0.
refusal-layout-lengths-three-comma = Typ drie lengtes in millimeters, zoals 10; 20; 0.
refusal-layout-length-above-zero = Typ een lengte groter dan 0 mm.
refusal-layout-tube-no-port = De slang eindigt niet op een poort waaraan het medium kan worden gedefinieerd.
refusal-layout-device-no-fluid-port = Het apparaat heeft geen fluïdumpoort waaraan het medium kan worden gedefinieerd.
refusal-input-pressure = “{ $p0 }” is geen druk: typ een aantal bar, zoals 6; een vacuüm ligt onder nul, zoals -0,9
refusal-layout-medium-not-here = Hier is geen medium bepaald: wat hier staat, komt door de ventielen. Haal het weg bij de persluchtaansluiting waar het vandaan komt.
refusal-layout-medium-choose = Kies een van de media van het project.
refusal-layout-placement-gone = De plaatsing staat niet meer in het project.
refusal-layout-carrier-gone = De drager staat niet meer in het project.
refusal-layout-page-gone = De pagina staat niet meer in het project.
refusal-layout-choose-flip = Kies Normal of Flipped.
refusal-layout-choose-angle = Kies 0°, 90°, 180° of 270°.
refusal-layout-choose-yes-no = Kies ja of nee.
refusal-layout-choose-hinge = Kies Links of Rechts.
refusal-layout-choose-corner = Kies de hoek waarvandaan de gaten gemeten worden, of die van het project.
surface-alike = { $p0 } ({ $p1 })
surface-datum-project = Die van het project: { $p0 }
refusal-layout-choose-labels = Kies Kenmerken, Positienummers, Beide of Kenmerken of nummers.
refusal-layout-choose-label-mode = Kies Afgekort of Volledig.
refusal-layout-row-not-here = Deze rij kan hier niet worden gewijzigd.
refusal-layout-placement-no-part = { $p0 } gebruikt geen artikel { $p1 }: deze rij kiest welk van zijn artikelen hier staat. Artikel vervangen… in het menu van deze plaatsing geeft het een ander artikel.
refusal-layout-no-rail-part = Het project heeft geen railartikel { $p0 }.
refusal-layout-no-duct-part = Het project heeft geen kabelgootartikel { $p0 }.
refusal-layout-surface-gone = Dat montagevlak bestaat niet meer; kies er een uit de lijst.
refusal-layout-no-surface = Het project heeft geen montagevlak { $p0 }; kies er een uit de lijst.
refusal-layout-surface-many = Meer dan één montagevlak heet { $p0 }; kies er een uit de lijst.
refusal-layout-surface-first = Kies eerst het montagevlak.
find-field-function-text = Functietekst
find-field-tag = Kenmerk
find-field-property = Eigenschap
find-field-title = Titel
find-field-description = Beschrijving
find-field-process-tag = Proceskenmerk
find-field-part-number = Artikelnummer
# Why a search cannot run, in words, never the parser's own text.
find-error-regex = De reguliere expressie is niet bruikbaar: controleer haar haakjes, herhalingen en escapetekens, of maak haar eenvoudiger
find-error-too-long = De reguliere expressie is langer dan { $p0 } tekens
# Find's page, Go to page and every other place a folio names no page.
error-no-folio = Geen pagina heeft het folio “{ $p0 }”.
find-fixed-frozen-tail = het getoonde kenmerk eindigt niet op zijn vastgezette tekst
find-fixed-derived = het kenmerk is berekend: wijzig de nummering of zet het kenmerk vast
find-fixed-quantity = een grootheid: bewerk deze in Eigenschappen
find-fixed-library-copy = een kopie van een bibliotheekartikel: werk deze bij vanuit de bibliotheek
find-fixed-prefix = de treffer reikt tot in het structuurvoorvoegsel of het achtervoegsel :cp: wijzig de structuur
find-fixed-key = de treffer reikt tot in de sleutel van de eigenschap: bewerk deze in Eigenschappen
find-fixed-merge = de vervanging zou samensmelten met de tekst naast wat is opgeslagen: bewerk deze in Eigenschappen
table-no-record = geen record van deze soort
table-define-alone = een potentiaal zonder definitie wordt alleen op een eigen rij gedefinieerd
refusal-potential-unnamed = Geef deze potentiaal eerst een naam of een type, zoals 24V of L+.
refusal-potential-voltage = “{ $p0 }” is geen spanning. Typ een getal en V, zoals 24 V DC.
table-reason-derived = berekend
table-reason-generated = gegenereerd
table-reason-no-command = niet te wijzigen in deze tabel
table-reason-end-outside = buiten het project gemaakt
table-reason-end-shared = deelt elke verbinding met een andere draad: geen eigen verbinding voor zijn einde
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
hint-address-profibus = PROFIBUS DP: het stationsadres, 0 tot en met 126, zoals 3; TBD zolang het open is
hint-address-profinet = PROFINET: de apparaatnaam, een spatie en het IP-adres, zoals plc1 192.168.0.1; TBD zolang het open is
hint-address-ethercat = EtherCAT: pos en de positie na de koppelaar, of alias en de alias, zoals pos 2; TBD zolang het open is
hint-address-io-link = IO-Link: port en de poort van de master, zoals port 3; TBD zolang het open is
hint-address-other = Het adres zoals zijn bus het schrijft; TBD zolang het open is, leeg voor geen
badge-source-missing = Alleen in dit project
badge-deprecated = Verouderd
badge-local-fork = Lokale afsplitsing
reason-part-edit-target = Selecteer een apparaat met een artikel, of een artikel in de navigator Bibliotheken
reason-part-no-manufacturer = Een artikel heeft een fabrikant nodig
reason-part-no-number = Een artikel heeft een artikelnummer nodig
reason-part-unit = Kies de eenheid: piece, m of set
reason-part-unchanged = Niets op te slaan: het artikel is ongewijzigd
error-part-tech-key = “{ $p0 }” is geen naam voor een technische waarde
error-part-tech-unit = “{ $p0 }” is geen waarde in { $p1 }: geef het in { $p1 }, zoals 7,5 of 7,5 k{ $p1 }.
error-part-tech-twice = { $p0 } is twee keer opgegeven
replace-moves = { $p0 } schuiven tot { $p1 } op over hun rail, om plaats te maken.
replace-leaves-rail = { $p0 } verlaat zijn rail: het wacht bij de ongeplaatste apparaten, de rest blijft staan.
replace-keeps-face = { $p0 } blijft op zijn plaats op { $p1 }.
replace-leaves-face = { $p0 } verlaat { $p1 }: het wacht bij de ongeplaatste apparaten.
replace-block-leaves-rail = { $p0 } van { $p1 } gaat met het artikel van zijn rail; { $p1 } blijft staan.
replace-block-leaves-face = { $p0 } van { $p1 } gaat met het artikel van { $p2 }; { $p1 } blijft staan.
replace-block-leaves-rail-too = { $p0 } van { $p1 } gaat samen met { $p1 } van zijn rail.
replace-block-leaves-face-too = { $p0 } van { $p1 } gaat samen met { $p1 } van { $p2 }.
replace-layout-same = Op de layout verschuift niets.
replace-size = { $p0 }: { $p1 } → { $p2 }
replace-pins-elsewhere = Op de rail verschuift niets; de aansluitingen van { $p0 } staan elders, zoals het artikel ze plaatst.
replace-overlaps = { $p0 } overlapt { $p1 }.
replace-bracket-overlaps = Een eindsteun van { $p0 } overlapt { $p1 }.
replace-past-end = { $p0 } komt voorbij het einde van { $p1 } te staan.
replace-check-reports = De controle meldt dan { $p0 }.
part-cabinet-keeps = { $p0 } blijft zoals hij is: een kast houdt de maten waarmee hij is ingesteld. Kast wijzigen… geeft hem wat zijn artikel nu geeft.
enclosure-part-door-kept = { $count ->
        [one] { $door } houdt zijn maat en plaats: de nieuwe kast heeft 1 deur.
       *[many] { $door } houdt zijn maat en plaats: de nieuwe kast heeft { $n } deuren.
    }
cabinet-size-not-known = Niet bekend
enclosure-part-plate-keeps = { $p0 } noemt geen montageplaat: de montageplaat houdt haar maat ({ $p1 } × { $p2 } mm) en haar plaats.
# Een plaat of een deur buiten de omtrek van de nieuwe kast: het vlak, dan zijn zijden zoals hieronder ("10 mm voorbij de
# rechterkant en 20 mm voorbij de bovenkant").
enclosure-part-stands-out = { $p0 } staat dan { $p1 } van de nieuwe kast.
enclosure-part-past-left = { $p0 } mm voorbij de linkerkant
enclosure-part-past-right = { $p0 } mm voorbij de rechterkant
enclosure-part-past-top = { $p0 } mm voorbij de bovenkant
enclosure-part-past-bottom = { $p0 } mm voorbij de onderkant
enclosure-part-past-and = {" en "}
cabinet-part-differs = Zijn artikel geeft nu andere maten: Kast wijzigen… geeft hem die.
# De link van de rij Kast, genoemd naar de opdracht die hij uitvoert; onder de maten waar hij ze ernaast zou afkappen.
cabinet-change = Kast wijzigen…
replace-ways-stale = { $count ->
        [one] De loop van 1 draad klopt niet meer waar iets verschuift: Routeren geeft een nieuwe.
       *[many] De lopen van { $n } draden kloppen niet meer waar iets verschuift: Routeren geeft nieuwe.
    }
replace-lengths-approximate = De draadmeters van de lijsten zijn bij benadering tot Routeren de lopen opnieuw legt.
replace-added-stays = { $p0 } blijft op { $p1 }.
replace-added-off = { $p0 } gaat eraf.
replace-added-off-one = { $p0 } gaat eraf met zijn { $p1 }, dat niet getekend is.
replace-added-off-many = { $p0 } gaat eraf met zijn { $p1 }, die niet getekend zijn.
replace-added-function = { $p0 } { $p1 }
replace-added-many-stays = { $p0 } op { $p1 } apparaten: blijft.
replace-added-many-off = { $p0 } op { $p1 } apparaten: gaat eraf.
replace-added-many-some = { $p0 } op { $p1 } apparaten: van { $p2 } van de { $p1 } gaat het eraf.
replace-added-all-stays = { $p0 } op { $p1 }, { $p2 } in totaal: ze blijven.
replace-added-all-off = { $p0 } op { $p1 }, { $p2 } in totaal: ze gaan eraf.
replace-added-all-some = { $p0 } op { $p1 }, { $p2 } in totaal: { $p3 } van de { $p2 } gaan eraf.
replace-added-devices = { $count ->
        [one] 1 apparaat
       *[many] { $n } apparaten
    }
replace-added-named = { $p0 } noemt het onder Hoort erbij.
replace-added-unnamed = Het is met de hand toegevoegd, en ook { $p0 } noemt het niet: kijk of het past.
replace-added-came-with = { $p0 } noemt het onder Hoort erbij, { $p1 } niet.
replace-added-came-with-check = { $p0 } noemt het onder Hoort erbij, { $p1 } niet: kijk of het past.
replace-added-held-drawn = Op { $p2 } staat { $p1 } van { $p0 }. Verwijder eerst dat symbool.
replace-added-held-wired = Op { $p1 } van { $p0 } zit { $p2 }. Haal dat er eerst af.
replace-added-held-more = { $count ->
        [one] Nog 1 apparaat houdt het, omdat een functie ervan daar getekend of bedraad is.
       *[many] Nog { $n } apparaten houden het, omdat een functie ervan daar getekend of bedraad is.
    }
replace-lead-values = { $count ->
        [one] 1 waarde van het artikel verandert
       *[many] { $n } waarden van het artikel veranderen
    }
replace-lead-drawn-anew = De pagina's tekenen het opnieuw
replace-lead-drawn-kept = De pagina's tekenen het nog als voorheen
replace-lead-stays = { $count ->
        [one] 1 toegevoegd artikel blijft
       *[many] { $n } toegevoegde artikelen blijven
    }
replace-lead-levels = { $count ->
        [one] 1 klem krijgt andere etages
       *[many] { $n } klemmen krijgen andere etages
    }
replace-lead-pins = { $count ->
        [one] 1 apparaat heeft zijn aansluitingen elders
       *[many] { $n } apparaten hebben hun aansluitingen elders
    }
replace-lead-sizes = { $count ->
        [one] 1 maat van de kast verandert
       *[many] { $n } maten van de kast veranderen
    }
replace-lead-faults = { $count ->
        [one] 1 ding past niet op de layout
       *[many] { $n } dingen passen niet op de layout
    }
replace-lead-notes = { $count ->
        [one] 1 ander punt bij de draden om na te kijken
       *[many] { $n } andere punten bij de draden om na te kijken
    }
replace-lead-lengths = De draadmeters van de lijsten zijn bij benadering tot Routeren
replace-lead-gives-one = { $p0 } krijgt { $p1 }
replace-lead-gives = { $count ->
        [one] 1 apparaat krijgt { $part }
       *[many] { $n } apparaten krijgen { $part }
    }
replace-lead-takes-off = { $count ->
        [one] 1 toegevoegd artikel gaat eraf
       *[many] { $n } toegevoegde artikelen gaan eraf
    }
replace-lead-wires = { $count ->
        [one] 1 draad krijgt een andere doorsnede of kleur
       *[many] { $n } draden krijgen een andere doorsnede of kleur
    }
replace-lead-ways = { $count ->
        [one] 1 draad verliest zijn loop tot Routeren
       *[many] { $n } draden verliezen hun loop tot Routeren
    }
replace-lead-moves = { $count ->
        [one] 1 ding verschuift op de layout
       *[many] { $n } dingen verschuiven op de layout
    }
replace-lead-leaves = { $count ->
        [one] 1 ding verlaat zijn plaats op de layout
       *[many] { $n } dingen verlaten hun plaats op de layout
    }
replace-lead-rows = { $count ->
        [one] 1 regel van de stuklijst verandert
       *[many] { $n } regels van de stuklijst veranderen
    }
part-added-kept = { $count ->
        [one] Toegevoegde artikelen die al op apparaten staan, blijven zoals ze zijn: 1 apparaat heeft { $block }, dat { $part } niet meer noemt. Artikel vervangen… op een apparaat haalt het eraf.
       *[many] Toegevoegde artikelen die al op apparaten staan, blijven zoals ze zijn: { $n } apparaten hebben { $block }, dat { $part } niet meer noemt. Artikel vervangen… op een apparaat haalt het eraf.
    }
part-bom-cell = { $p0 } { $p1 }
part-bom-between = {" · "}
part-bom-change = { $p0 }: { $p1 } → { $p2 }
part-bom-changes-between = {"; "}
part-choose-lacks = Geen { $p0 } opgegeven, dus { $p1 } kan het niet gebruiken.
error-part-pin-cell = “{ $p0 }” noemt meer dan één aansluiting: een cel bevat de naam van één aansluiting, zonder spatie en zonder komma (1/L1, 13)
error-part-piece-half-named = Deel { $p0 } heeft { $p1 } van zijn { $p2 } aansluitingen benoemd: benoem ze allemaal, of geen
error-part-manufacturer = Geen fabrikant heet “{ $p0 }”; kies er een uit de lijst
error-part-kind = “{ $p0 }” is geen artikelsoort
error-part-accessory-kind-word = “{ $p0 }” is geen soort toebehoren: kies end_plate, partition, cover of marker, of niets
error-part-category = Een categorie heeft drie niveaus: categorie/groep/definitie
error-part-internal = Een interne fout stopte de wijziging van het artikel; er is niets gewijzigd
error-part-bus-symbol = Geen bibliotheek bevat het symbool “{ $p0 }”
error-part-bus-symbol-library = De bibliotheek van het symbool “{ $p0 }” is niet te lezen
error-part-cable-marking = “{ $p0 }” is geen van de manieren waarop de aders van een kabel gemerkt zijn
error-part-levels = “{ $p0 }” is geen aantal etages van 1 tot { $p1 }
error-part-level-clamp = De aansluitingen van een etage heten a en b naar hun zijde; er is niets in te vullen.
error-part-piece-what = “{ $p0 }” is geen van de soorten deel
error-part-piece-symbol = “{ $p0 }” is geen van de symbolen van deze soort deel
error-part-terminal-kind = “{ $p0 }” is geen busknooppunt en geen multipol
error-part-terminal-solenoids = “{ $p0 }” is geen aantal spoelen per positie: één of twee
error-part-terminal-plug = Met { $p0 } posities vraagt spoel { $p1 } stekkerpen { $p2 }: een stekker heeft hoogstens { $p3 } pennen
error-part-field = Het blad van een artikel heeft geen veld { $p0 }
macro-pages-copy = Een interne fout stopte de macro: de pagina’s konden niet worden gekopieerd
macro-pages-none = Een paginamacro heeft minstens één pagina nodig
macro-pages-not-drawn = Een pagina van de macro is geen getekende pagina van dit project
macro-pages-twice = Een pagina is twee keer genoemd
macro-pages-grid = De pagina’s van een paginamacro delen één verbindingsraster
macro-spec-origin = Het ankerpunt ligt buiten het tekenbare bereik
macro-spec-variable-twice = De variabele “{ $p0 }” is twee keer genoemd
macro-spec-binding-record = Een variabele is gebonden aan een element dat niet in de macro staat
macro-spec-binding-field = Een variabele is gebonden aan een veld dat zijn element niet heeft
macro-spec-group-member = Een groep bevat een element dat niet in de macro staat
macro-spec-group-include = “{ $p0 }” is geen ja-of-nee-variabele
macro-spec-set-twice = De waardenset “{ $p0 }” is twee keer genoemd
macro-spec-set-variable = Er is geen variabele “{ $p0 }”
macro-spec-version = De versie { $p0 } van de macro kan niet verder worden opgehoogd
# een nieuw artikel en zijn businterfaces, gemaakt in de artikeleditor (Bewerken ▸ Nieuw artikel…).
error-part-bus-interface = Een interface heeft een naam nodig, zoals X1 of DP
error-part-bus-system = “{ $p0 }” is geen bussysteem; kies er een uit de lijst
error-part-bus-role = “{ $p0 }” is geen poortrol; kies er een uit de lijst
error-part-bus-ports = “{ $p0 }” is geen aantal poorten: typ een geheel getal van 1 tot { $p1 }, zoals 8
error-part-bus-termination = “{ $p0 }” is geen stand van een afsluitschakelaar: kies aan, uit of geen
error-part-bus-twice = Interface { $p0 } staat er twee keer; geef elke rij een eigen interface of poortlabel
error-part-new-id = Er kon geen nieuw artikel worden gemaakt: het systeem gaf geen willekeurig getal; probeer het opnieuw
error-part-exists = { $p1 } { $p0 } staat al in Mijn artikelen of in dit project: open het in de lijst, of geef het nieuwe artikel een eigen artikelnummer
error-part-library = { $p0 } kon niet worden geschreven: { $p1 }
error-part-library-gone = Een bibliotheek waarin deze opslag schrijft, staat niet meer bij je bibliotheken: voeg haar opnieuw toe in de navigator Bibliotheken en sla daarna opnieuw op
error-part-no-my-parts = Zonder open project wordt een nieuw artikel in Mijn artikelen bewaard, en Mijn artikelen kan hier niet worden gemaakt: open een project om het artikel daarin te bewaren
error-part-keep-no-my-parts = Mijn artikelen kan hier niet worden gemaakt, want dit venster heeft er geen eigen map voor: het artikel blijft in dit project
error-part-other-version-held = Dit project bevat { $p0 } in versie { $p1 }, en de bibliotheek heeft { $p2 }: werk het eerst bij vanuit de navigator Bibliotheken en sla daarna opnieuw op
error-part-keep-not-made = Mijn artikelen kan niet worden gemaakt in { $p0 } ({ $p1 }): het artikel blijft in dit project. Maak die map bereikbaar en beschrijfbaar en bewaar het daarna opnieuw
error-part-names-unknown = Het noemt een artikel dat geen bibliotheek van u heeft en dit project ook niet: kies dat artikel opnieuw in zijn veld
error-part-take-back-failed = { $p0 } kon niet terugnemen wat deze opslag schreef, dus deze staan er nu in: { $p1 }. Open ze daar, of verwijder ze daar.
reason-part-symbol-unsaved = Sla het symbool eerst op in een bibliotheek; het artikel noemt het dan
reason-part-not-own = Dit artikel staat niet in uw artikelbibliotheek: alleen een eigen artikel wordt eruit verwijderd
# de PLC-sectie van een nieuw artikel.
error-part-plc-role = “{ $p0 }” is geen PLC-rol; kies station of module
error-part-plc-kind = “{ $p0 }” is geen kanaalsoort; kies er een uit de lijst
error-part-plc-kind-missing = Kies de soort van de kanalen
error-part-plc-count = “{ $p0 }” is geen aantal kanalen: typ een geheel getal van 1 tot { $p1 }, zoals 8
error-part-plc-count-missing = Typ hoeveel kanalen het artikel heeft, zoals 8
error-part-plc-supply = Een voeding heeft een L+-pen en een M-pen; geef beide, of geen van beide
error-part-plc-supply-pairs = { $p0 } L+-pennen, { $p1 } M-pennen: geef één M-pen, of één bij elke L+-pen
error-part-plc-pin = “{ $p0 }” geeft geen pen voor kanaal { $p1 }: schrijf de pen van kanaal n met accolades, zoals {"{"}n+1{"}"} of X2:{"{"}n+1{"}"}
error-part-plc-pin-twice = { $p0 } zou de pen van twee kanalen zijn; elk kanaal heeft een eigen pen nodig
error-part-plc-slots = “{ $p0 }” is geen lijst van slots: typ getallen en reeksen, zoals 1-8, 10
error-part-plc-max = “{ $p0 }” is geen aantal modules: typ een geheel getal, zoals 32
error-part-plc-kind2-way = De tweede soort is een andere dan de eerste: ingangen of uitgangen naast zijn kanalen, elk DI, DO, AI, AO of teller
# An image over the pixel limit that an earlier build took in is kept at open, not drawn, and named.
banner-image-not-drawn = De afbeelding op folio { $p0 } is { $p1 } × { $p2 } pixels, meer dan een tekening kan tonen, en wordt daarom bewaard maar niet getekend; verklein haar en voeg haar opnieuw toe.
banner-image-not-drawn-folios = De afbeelding op folio's { $p0 } is { $p1 } × { $p2 } pixels, meer dan een tekening kan tonen, en wordt daarom bewaard maar niet getekend; verklein haar en voeg haar opnieuw toe.
banner-logo-not-drawn = Het bedrijfslogo is { $p0 } × { $p1 } pixels, meer dan een tekening kan tonen, en wordt daarom bewaard maar niet getekend; verklein het en voeg het opnieuw toe.
saveerr-external-collisions = de wijziging op schijf botst met uw bewerkingen; kies eerst uw versie of die op schijf
saveerr-external-unreadable = het project op schijf is gewijzigd en kan niet worden gelezen; uw bewerkingen blijven bewaard
reason-cores-no-wires = Selecteer de draden die de aders van de kabel worden
reason-cores-no-cable = Het project heeft nog geen kabel; maak er eerst een
error-cores-too-few = { $p0 } heeft { $p1 } vrije aders voor { $p2 } draden: selecteer minder draden, of kies een andere kabel.
error-cable-type = “{ $p0 }” is geen kabeltype. Schrijf het als 3G1.5 of 4x0.75, of geef het artikelnummer van een kabel.
error-cable-core-unknown = De kabel heeft geen ader { $p0 }: zijn aders zijn { $p1 }.
error-cable-core-twice = Ader { $p0 } is aan twee draden gegeven: geef elke draad een eigen ader.
error-cable-core-not-in-type = Ader { $p0 } heeft nog een draad, maar { $p1 } heeft die ader niet: geef die draad een ader van het type ({ $p2 }) of geen.
symbol-items-limit = Het symbool heeft meer dan { $p0 } tekenelementen of aansluitpunten, het meeste dat een symbool mag hebben.
symbol-input-version = Dit formaat voor symboolontwerp wordt niet ondersteund.
symbol-invalid-key = Gebruik een sleutel met letters, cijfers, punten, koppeltekens of onderstrepingstekens: { $p0 }.
symbol-key-required = Geef het symbool een sleutel.
symbol-unknown-member = Het symbool bevat een veld dat deze versie niet kent: { $p0 }. Verwijder of hernoem het voordat u opslaat.
symbol-export-exists = Er bestaat al een bestand met deze naam. Kies een andere naam.
symbol-invalid-version = Voer een versie in als hoofdversie.subversie.patch: { $p0 }.
symbol-name-required = Geef het symbool een naam: { $p0 }.
symbol-provenance-required = Voeg een licentie en bron toe voor { $p0 }.
symbol-grid-unsupported = Kies het standaardraster van 4 mm of het raster van 2,65 mm voor { $p0 }.
symbol-cp-off-grid = Aansluitpunt { $p0 } ligt buiten het verbindingsraster. Verplaats het naar het raster voordat u opslaat.
symbol-cp-mapping = Aansluitpunt { $p0 } vereist een uniek, passend functieaansluitpunt.
symbol-cp-direction = Kies een uitgaande richting voor aansluitpunt { $p0 }.
symbol-slot-pin = De aanduidingstekst verwijst naar een ontbrekend aansluitpunt: { $p0 }.
symbol-anchor-slot = Het anker verwijst naar een ontbrekende tekstpositie in { $p0 }.
symbol-graphic-invalid = Grafisch element { $p0 } is leeg of gebruikt een niet-ondersteund tekentype.
symbol-geometry-limit = De symboolgeometrie overschrijdt de toegestane coördinaten of complexiteit.
symbol-slot-arrangement = Tekstindeling { $p0 } verwijst naar een ontbrekende tekstpositie.
symbol-function-changed = Wat het symbool is, is in de bibliotheek gewijzigd. Kies Wat het is opnieuw voordat u opslaat.
symbol-function-required = Kies eerst Wat het is: wat het symbool tekent, zoals een contact, een spoel of een apparaatkast.
symbol-input-object = Het symbooldocument is ongeldig.
symbol-import-review = Controleer de geïmporteerde geometrie, verbindingen en bronvoorwaarden voordat u opslaat.
symbol-graphics-required = Teken ten minste één grafisch element voordat u opslaat.
symbol-link-duplicate = Koppelingspunt { $p0 } moet een unieke naam hebben.
symbol-extra-variants = Opgeslagen alternatieve tekeningen moeten afzonderlijk worden gecontroleerd; maak eerst een kopie van de gewenste tekening.
symbol-qet-review = De QElectroTech-lezer heeft beperkingen bij de conversie gemeld. Vergelijk het concept vóór gebruik met de bron.
eplan-archive-invalid = Het EPLAN-archief is beschadigd, versleuteld of niet ondersteund.
eplan-archive-method = Deze compressiemethode wordt niet ondersteund.
eplan-binary-unsupported = Deze binaire EPLAN-bibliotheek of macro wordt niet ondersteund. Exporteer een PXF XML-macro of artikel-XML vanuit EPLAN.
eplan-xml-invalid = De EPLAN-XML is ongeldig of bevat niet-toegestane declaraties.
eplan-geometry-invalid = De EPLAN-tekening bevat ongeldige coördinaten.
eplan-pxf-version = Deze EPLAN PXF-versie wordt niet ondersteund; de lezer ondersteunt revisie 1.23.
eplan-no-symbols = Er is geen ondersteunde symbooltekening of verbindingssjabloon gevonden.
eplan-format-unsupported = Dit EPLAN-documenttype wordt niet ondersteund.
symbol-function-connections = De functie bevat een ongeldige interne verbinding. Controleer de aansluitingsindexen en het verbindingstype.
symbol-function-semantics = Niet-ondersteunde elektrische functiegegevens: { $p0 }. Kies een ondersteunde functie of corrigeer de verbindingsgegevens voor het opslaan.

eplan-slk-invalid = De database van de symboolbibliotheek is beschadigd of heeft een niet-ondersteunde recordlayout.
eplan-slk-version = Deze versie van de EPLAN-symboolbibliotheekdatabase wordt niet ondersteund.
eplan-slk-encoding = Dit oudere SLK-bestand heeft een niet-ondersteunde tekstcodering. UTF-16- en UTF-8-bestanden worden ondersteund.
eplan-slk-companion = Bewaar het SLK-bestand naast de volledige .sdb-map en open het opnieuw. Een vereiste tekentabel ontbreekt.
eplan-slk-record-unsupported = De database van de symboolbibliotheek bevat een niet-ondersteunde recordcodering.
eplan-slk-folder-name = Het SLK-bestand noemt geen eigen databasemap: een gewone mapnaam die op .sdb eindigt, ernaast.
eplan-slk-link = “{ $p0 }” is een koppeling: de database van een SLK-bestand wordt alleen als zichzelf gelezen, nooit via een koppeling.
dxf-no-unit = De tekening noemt geen eenheid. Kies de eenheid waarin ze getekend is.
dxf-no-blocks = de tekening heeft geen blok met een naam om een symbool van te maken
dxf-no-page = Het project heeft geen getekende pagina { $p0 }.
dxf-outline-empty = { $p0 } bevat geen lijn om een contour van te maken.

# A date typed in the project's date format.
refusal-input-date = “{ $p0 }” is geen datum: typ hem als { $p1 }

# The Libraries pane's states and its Update button in words.
library-state-current = Actueel
library-state-update = Update beschikbaar ({ $p0 })
error-part-pin-gives-return = { $p0 } voert { $p1 }, een retour, en levert dus 0 V. Typ 0 V, of zet Voert op de geleider die het is
error-part-pin-gives-current = { $p0 } voert { $p1 }, en dat is { $p2 }, maar er is { $p3 } getypt. Typ de spanning als { $p2 }, of zet Voert op de geleider die het is
error-part-pin-unknown = Het artikel heeft geen pen { $p0 }
error-part-pin-name = Geef de pen een naam zoals op het apparaat staat, bijvoorbeeld 13 of L+
error-part-pin-role = { $p0 } is geen potentiaal die een pen kan voeren
rack-channel-no-device = Op dit kanaal zit nog geen draad: zijn functietekst wordt die van het apparaat dat erop aangesloten wordt. Tot dan drukt de kaart de symboolnaam van het kanaal in zijn cel af: geef het er een.
error-cable-section-cores = “{ $p0 }” is geen aantal aders: typ een geheel getal van 1 tot { $p1 }, zoals 3
error-cable-section-pe = Een kabel met één ader heeft geen beschermingsleiding ernaast: geef hem twee aders of meer, of zet de beschermingsleiding uit
error-cable-section-no-csa = De aders hebben geen doorsnede: typ de vierkante millimeters, zoals 1,5, of een maat zoals AWG20 of 250 kcmil
error-cable-row-no-size = { $p0 } aders hebben een doorsnede nodig: geef die in de kolom die naar { $p1 } gaat, of noem bij Zoals een kabel die er een heeft
error-cable-section-csa = “{ $p0 }” is geen doorsnede: typ de vierkante millimeters, zoals 1,5, of een maat zoals AWG20 of 250 kcmil
error-cable-section-core = Ader { $p0 } heeft een eigen naam nodig (“{ $p1 }”), zoals 1 of BN
error-cable-section-colour = Ader { $p0 }: “{ $p1 }” is geen kleurcode; typ er een zoals BK, BN of GNYE, of laat het leeg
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
part-misfit-own-twice = { $p0 } heeft het al als eigen artikel; een apparaat heeft een artikel maar één keer als eigen artikel
part-misfit-plug = Het is een blindstop voor { $p0 }; dit is { $p1 }.
part-misfit-plug-no-size = Zijn gegevens noemen geen schroefdraad of steekmaat.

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
nav-fluid-devices = Fluïdumapparaten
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
kind-segment-solenoidsolenoid = Spoel/spoel-
kind-segment-solenoidspring = Spoel/veer-
kind-segment-solenoidspringno = Spoel/veer-NO-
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
kind-segment-lubricator = olienevelaar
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
strips-from-stock = uit de voorraad
strips-bracket-none = geen artikel gekozen
strips-accessory = Toebehoren
table-derived-accessory = het komt met het artikel van de klemmen: de cel Artikel neemt een ander artikel, Verwijderen laat het op deze klemmenstrook weg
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
column-connections-part = Draadartikel
misfit-of = Past niet bij { $p0 } van { $p1 }; { $p2 }: { $p3 }
misfit-function = Een artikel van een andere soort: zijn functie is niet die van het apparaat
misfit-function-kinds = Een artikel van een andere soort: { $p0 }, geen { $p1 }
misfit-pin = Het heeft geen pin { $p0 }; { $p1 }:{ $p0 } is bedraad
misfit-clamp = Zijn klem { $p0 } neemt { DECIMAL($p1) } tot { DECIMAL($p2) } mm²; draad { $p3 } is { DECIMAL($p4) }
misfit-clamp-unnumbered = Zijn klem { $p0 } neemt { DECIMAL($p1) } tot { DECIMAL($p2) } mm²; een draad erop is { DECIMAL($p3) }

## Hoe de wartel van een kabel en zijn gat afgeleid zijn (doc 12 §3.9): de woorden van een herkomstlabel
via-gland-proposed = voorgesteld
via-gland-proposed-for = voorgesteld voor { $p0 } mm
via-gland-no-diameter = de kabel geeft geen buitendiameter
via-gland-none-seals = geen wartel van de voorraad dicht { $p0 } mm af
via-gland-pre-assembled = voorgemonteerd: geen gevraagd
via-gland-hole-on-page = op pagina { $p0 }
via-gland-hole-placed = geplaatst
via-gland-hole-not-placed = niet geplaatst
via-cabinet-set = zoals ingesteld
gland-why-no-diameter = { $p0 } heeft geen wartel: zijn kabelartikel geeft geen buitendiameter. Geef het artikel er een in Artikelen (Artikel bewerken…).
duct-cut-length = Op { $p0 } mm gezaagd waar kabelgoten samenkomen
gland-why-misfit = { $p0 } is { $p1 } mm dik, en de wartel die ervoor gekozen is, klemt { $p2 } tot { $p3 } mm. Kies een andere wartel, of maak de rij leeg om er een van de werkvoorraad te nemen.
gland-why-none-seals = { $p0 } heeft geen wartel: geen wartel van de werkvoorraad dicht zijn buitendiameter van { $p1 } mm af. Kies er een in zijn rij Wartel, of voeg een wartel aan de voorraad toe.
gland-why-pre-assembled = { $p0 } is voorgemonteerd, dus er wordt geen wartel voor gevraagd. Kies er een in zijn rij Wartel als hij een eigen wartel neemt.
gland-why-inside = { $p0 } blijft binnen { $p1 }: er is geen wartel nodig.
gland-why-unfinished = { $p0 } heeft nog geen wartel: een einde ervan is open of zit op een apparaat zonder locatie. Zijn wartel volgt zodra hij { $p1 } verlaat.
gland-why-no-cabinet = { $p0 } heeft geen einde in een kast: er is geen wartel nodig.

## Wat een gat van een vlak maakte, zijn rij Gemaakt (doc 12 §10.6), en de koppeling van de rij
hole-made-by-hand = Met de hand
hole-made-for-cable = Voor de wartel van { $p0 }
hole-made-for-gone-cable = Voor de wartel van een kabel; de kabel is er niet meer
# A thing on a face in Properties (doc 12-3d §12.6): its title, the line under it and where its place counts from.
thing-title-gland = Kabelwartel van { $p0 }
thing-title-hole = Gat H{ $p0 }
thing-on-face = op { $p0 } van { $p1 } · pagina { $p2 }
thing-gland-line = gat H{ $p0 } · { $p1 }
place-measured = Gemeten vanaf de hoek { $p0 } van { $p1 }, { $p2 }, zoals de gatentabel meet.
place-measured-many = Gemeten vanaf de hoek { $p0 } van { $p1 }, { $p2 }, zoals de gatentabel meet. Een maat die je hier typt, krijgen ze alle { $p3 }.
place-along-rail = Gemeten langs { $p0 } vanaf het { $p1 } tot waar het apparaat vastklikt. De montagelijst geeft zijn randen: { $p2 } tot { $p3 } mm.
place-along-rail-brackets = Gemeten langs { $p0 } vanaf het { $p1 } tot de klemmen van de klemmenstrook. De montagelijst telt de eindsteunen mee: { $p2 } tot { $p3 } mm.
place-not-free-rail = Midden X en Midden Y zijn voor wat vrij op een vlak staat. Van deze { $p0 } staat { $p1 } op { $p2 }: zijn plaats is zijn positie langs de rail.
place-not-free-carrier = Midden X en Midden Y zijn voor wat vrij op een vlak staat. Van deze { $p0 } wordt { $p1 } met zijn eigen rijen geplaatst.
place-select-free = { $count ->
        [one] Selecteer het ene dat vrij staat
       *[other] Selecteer de { $n } die vrij staan
    }
# What a column of a list holds, under List columns…'s table (doc 13 §3.7).
list-column-part-field = Het { $p0 } van het artikel, getypt in Artikelen onder { $p1 }: { $p2 } van de { $p3 } regels van deze lijst hebben er geen.
list-column-counted = Waaruit het aantal van elke regel geteld is, zodat een getal zonder het artikelblad te vertrouwen is.
list-column-category = Het kopje waaronder elke regel staat. De pagina toont de kopjes; het bestand van de lijst heeft deze kolom altijd, om op te sorteren en te filteren.
hole-cable-select = Selecteer de kabel

## De loop van een draad zoals een voorbeeld hem noemt (de kaart van Routeren, de geschiedenis)
preview-channel-takes = { $p0 } krijgt { $p1 }
preview-channel-free = { $p0 } laat zijn sensor los
preview-point-unused = { $p0 } wordt als niet gebruikt gemarkeerd
preview-route-way = { $p0 }: een loop door { $p1 }, { $p2 }
preview-route-way-plain = { $p0 }: een loop van { $p1 }
preview-route-way-was = { $p0 }: een loop door { $p1 }, { $p2 } (was { $p3 })
preview-route-way-plain-was = { $p0 }: een loop van { $p1 } (was { $p2 })
preview-route-unfinished = { $p0 }: zijn loop vervalt, de draad is niet af
preview-route-replaced = { $p0 }: zijn oude loop maakt plaats voor de nieuwe

## How a value beside its derived row is had (doc 16 §2.2): the provenance chip's words
via-joined = { $p0 } · { $p1 }
via-connectivity = verbindingen
via-potential-definition-at = potentiaaldefinitie bij { $p0 }
via-pin-role = de rol van aansluiting { $p0 }
via-pin-name = genoemd naar aansluiting { $p0 }
via-plc-channel = het adres van zijn PLC-kanaal
via-source-output = de uitgangsspanning van { $p0 }
via-output-pin = wat uitgang { $p0 } van { $p1 } levert
via-fed-through = gevoed via { $p0 }
via-interruption-point = onderbrekingspunt
via-unfed = geen voeding bereikt deze potentiaal
fed-from-nothing = niets
gives-not-given = niet ingevuld bij { $p0 }
fed-from-no-wire = nog niets: er komt geen draad op deze aansluiting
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
via-colour-no-row = ingebouwde standaard: het kleurprofiel heeft geen regel voor het potentiaaltype van zijn potentiaal
protected-by-supply = { $p0 }, { $p1 } A
protected-by-unrated = { $p0 }, geen nominale stroom
via-no-protection = geen beveiligingsapparaat vóór de draad bepaalt de doorsnede
via-unrated-protection = { $p0 } heeft geen nominale stroom
via-frozen = vastgezet
via-frozen-sign-hidden = vastgezet (teken verborgen)
via-wire-numbering = draadnummering
note-wire-number-hidden = Niet op de pagina's getoond.
note-text-once-in-row = De rij drukt de tekst één keer af, bij een ander symbool.
note-text-at-main = Dit symbool laat de tekst over aan het hoofdsymbool van het apparaat, op pagina { $p0 }.
note-text-hidden = Bij dit symbool verborgen.
text-show-here = Hier tonen
note-action-show-wire-numbers = Draadnummers tonen
# Under the size and the colour of a wire no supply reaches (doc 08 §14.7, S2 to S4), with the link to the supply form.
note-no-supply-device = Geen voeding bereikt { $p0 }, dus de nominale stroom ervan bepaalt de doorsnede van deze draad niet.
note-no-supply = Geen voeding bereikt deze draad, dus bepaalt geen beveiligingsapparaat de doorsnede.
# Under Type in Properties of several wires or potentials that cannot be changed together.
note-potentials-apart = Een van deze potentialen heeft nog geen definitie. Selecteer alleen de draad ervan om naam, type of spanning in te stellen.
note-colour-untyped = De potentiaal heeft geen type, dus dit is de standaardkleur.
note-action-supply-in = Voeding komt hier binnen…
note-wire-number-stays = Het blijft bij deze draad. Draden hernummeren… zet de nummers van een pagina terug in tekenvolgorde.
note-tube-number-own = Met de hand getypt: het blijft zoals geschreven. Maak het veld leeg en de slang krijgt een nummer zoals Instellingen fluïdtechniek… aangeeft.
note-medium-also-at = Ook voor { $p0 }: de druk wijzigt daar ook.
note-medium-at-each = Voor { $p0 }: de druk wijzigt bij elk ervan.
row-link-medium-own = Nieuw medium
note-wire-number-own = Met de hand getypt: het blijft zoals geschreven, ook bij Draden hernummeren. Maak het veld leeg en de draad krijgt het volgende vrije nummer van zijn pagina.
via-numbering = nummering
via-numbering-scheme = nummeringsschema “{ $p0 }”
via-child-of = kind van { $p0 }
via-terminal-of-strip = klem van klemmenstrook { $p0 }
via-earth-connection = een aardsymbool: een verbinding met aarde, geen apparaat, dus geen kenmerk
via-main-representation = hoofdweergave
via-strip-groups = klemmenstrookgroepen
via-strip-bridges = de bruggen van de klemmenstrook
props-bridge-none = Niet gebrugd. Klemmen bruggen in het menu van deze regel verbindt de geselecteerde klemmen.
props-bridge-joins = Verbindt { $p0 } en { $p1 }.
props-bridge-joins-passes = Verbindt { $p0 } en { $p1 }, loopt over { $p2 }.
via-function-definition = functiedefinitie
via-shared-stretch = meerdere draden delen dit stuk: zet de eigen waarden van een draad in de tabel Verbindingen
via-set-by-hand = met de hand gezet
via-workshop-marking = de merkertekst van het project
via-workshop-stock = werkplaatsvoorraad
via-made-outside = buiten het project gemaakt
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
via-no-terminal = op geen ventieleiland
via-valve-positions = zijn ventielposities
via-with = met { $p0 }
via-plc-station = zijn PLC-station
via-plc-address-auto = automatisch, uit de plaats van de module in zijn station
via-plc-output = PLC-uitgang { $p0 }
via-no-plc-output = nog geen PLC-uitgang
via-signal = de weg van zijn signaal vanaf de kaart
via-plug = zijn stekker
via-driven-by = de ventielen waarvan hij het gevolgde doel is
via-sensor-mount = zijn sensorkoppeling
via-sensor-input = de ingang waarvan de sensor het doel is
via-valve-part = het artikel van het ventiel
via-medium-definition-at = medium bepaald op { $p0 }
via-through-valves = via de ventielen doorgegeven
via-media-mixed = er komen meer media: { $p0 }
via-no-medium = geen medium bepaald
via-no-medium-yet = nog geen medium: kies er hier een
via-port-no-medium = geen medium: kies er een in de rij Medium van de bron, de persluchtaansluiting
via-project-default-tube = de standaardslang van het project
via-medium = medium { $p0 }
via-tube-part = slangartikel { $p0 }
via-no-tube-spec = geen standaardslang, mediumslang of slangartikel
via-tube-estimate = { $p0 } → { $p1 }, Instellingen fluïdtechniek…
via-primary-part = primair artikel
via-part = artikel
bus-symbol-derived-note = Getekend uit de netwerkpoorten van { $p0 }; het volgt het artikel wanneer zijn poorten veranderen.
bus-symbol-own-note = { $p0 }: het programma tekent het nooit opnieuw; een aansluiting die het mist, staat op het blad van het artikel en in de controle.
bus-symbol-program = standaard
bus-symbol-own = eigen
bus-symbol-make-own = Mijn eigen ervan maken…
bus-symbol-open = Het bussymbool openen
via-layout-label = layoutlabel
via-rail-length = raillengte min plaatsingen en eindsteunen
via-path = pad
via-stored-ways = opgeslagen lopen
via-hole-table = gatentabel
via-hole = H{ $p0 } · { $p1 }
via-hole-tap = { $p0 } · draad M{ $p1 }
via-hole-moved = verplaatst · { $p0 }
via-hole-left-out = weggelaten

## Bewaren in Mijn artikelen (doc 07 §5.8)
reason-part-keep = Alleen een artikel dat alleen in dit project staat, wordt in Mijn artikelen bewaard.
reason-part-section-held = Deze waarde van een artikel dat al aanwezig is, blijft zoals ze is: ze wordt hier niet gewijzigd.
reason-part-edit-not-yours = Dit artikel is niet het uwe om te wijzigen: maak er een eigen artikel van (Mijn eigen maken in Artikelen)
reason-part-edit-mine = Dit artikel staat in Mijn artikelen: wijzig het in Artikelen, waar Opslaan er de volgende versie van maakt

## De eerste vraag van Nieuw artikel…, Wat is het? (doc 07 §5.5): de groepen, en per begin de kaart met de regel van
## wat erna gevraagd wordt
part-starts-devices = Apparaten
part-starts-wiring = Klemmen, kabels en bedrading
part-starts-cabinet = Kastopbouw
part-starts-fluid = Pneumatiek
part-start-device = Apparaat met symbolen
part-start-device-line = Een magneetschakelaar, een automaat, een relais, een schakelaar, een lamp: getekend als zijn delen.
part-start-box = Apparaat getekend als blok
part-start-box-line = Een voeding, een aandrijving, een busapparaat: een blok met zijn aansluitingen en poorten.
part-port-screws-in = Poort { $p0 } gaat zelf in de poort van een ander onderdeel: er komt geen slang en geen koppeling voor in de lijsten.
part-port-pushes-in = Poort { $p0 } wordt zelf in de poort van een ander onderdeel gestoken: er komt geen slang en geen koppeling voor in de lijsten.
part-start-module = PLC-kaart of station
part-start-module-line = Kanalen met adressen, op een rek of een bus.
part-start-door = Drukknop of lamp in een deur
part-start-door-line = Getekend met een symbool, gemonteerd in een uitsparing.
part-start-terminal = Klem
part-start-terminal-line = Zijn etages en klemmen, zijn breedte.
part-start-cable = Kabel
part-start-cable-line = Zijn aders en zijn buitendiameter.
part-start-wire = Draad
part-start-wire-line = Een doorsnede en een kleur, voor de voorraad.
part-start-ferrule = Adereindhuls of kabelschoen
part-start-ferrule-line = De doorsneden die het neemt.
part-start-marker = Merker
part-start-marker-line = Wat het merkt en hoeveel tekst erop past.
part-start-gland = Kabelwartel
part-start-gland-line = Zijn draad en de kabels die het klemt.
part-start-enclosure = Kast
part-start-enclosure-line = Zijn maten, zijn montageplaat, zijn deuren.
part-start-plate = Montageplaat
part-start-plate-line = Zijn maten.
part-start-rail = Rail
part-start-rail-line = Zijn profiel.
part-start-duct = Kabelgoot
part-start-duct-line = Zijn buiten- en binnenmaat.
part-start-accessory = Eindsteun of toebehoren
part-start-accessory-line = Een eindplaat, een deksel, een brug: geteld met waar het bij hoort.
part-start-valve = Ventiel
part-start-valve-alone = Op zichzelf: zijn functie, zijn spoel, zijn poorten.
part-start-terminal-valve = Ventiel voor een ventieleiland
part-start-terminal-valve-line = Op een ventieleiland: zijn functie en zijn debiet.
part-start-valve-terminal = Ventieleiland
part-start-valve-terminal-line = Zijn posities, zijn busknooppunt of stekker, zijn poorten.
part-start-cylinder = Cilinder
part-start-cylinder-line = Zuiger en slag, gelezen uit zijn type.
part-start-gripper = Grijper of aandrijving
part-start-gripper-line = Een grijper, een zwenkaandrijving: zijn werking.
part-start-sensor = Sensor
part-start-sensor-line = Op een cilinder of in een leiding: zijn uitgang en zijn pennen.
part-start-air = Luchtbehandeling
part-start-air-line = Een filter, een regelaar, een verzorgingseenheid: zijn debiet.
part-start-flow = Smoor- of terugslagventiel
part-start-flow-line = Een eenrichtingssmoorventiel, een terugslagventiel: zijn poorten.
part-start-tube = Slang
part-start-tube-line = Zijn diameters en zijn druk.
part-start-fitting = Koppeling
part-start-fitting-line = Zijn schroefdraad, de slang die hij neemt, zijn vorm.
part-start-fluid = Ander pneumatisch apparaat
part-start-other-line = Een geluiddemper, een ejector, een zuignap: getekend met een symbool.
# A cylinder's piston and stroke read from its type (doc 07 §5.14.3): the marks of the sizes.
part-type-read = Zijn type { $p0 } leest hetzelfde.
part-type-reads = Zijn type { $p0 } leest { $p1 }.
part-type-reads-nothing = Zijn type geeft geen zuiger en slag: die worden gelezen uit een type geschreven als serie-zuiger-slag, zoals CY-32-100. Typ ze hier.
# The label file's export profile in a line (doc 13-package §7.3): its form, then its headings.
label-file-summary = { $p0 } · { $p1 }
label-file-xlsx = Excel
label-file-csv-comma = CSV met komma's
label-file-csv-semicolon = CSV met puntkomma's
label-file-csv-other = CSV met { $p0 }
label-file-change = Wijzigen…
# The name a label file of a change ends with (doc 13 §5.4), and why a label belongs to the change, as Labels… groups them.
label-file-changed-since = gewijzigd sinds { $p0 }
label-why-new = Wat nieuw wordt ingebouwd
label-why-replaced = Wat vervangen wordt: opnieuw gelegd of gemonteerd in plaats van het oude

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
label-why-text = Hun tekst is gewijzigd
label-why-moved = Wat verplaatst is: het label ernaast blijft achter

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
pdf-page-size = pagina { $p0 } van het bestand heeft geen maat die een PDF kan bevatten
pdf-date = de datum van het bestand is geen geldige datum
pdf-duplicate-destination = pagina { $p0 } van het bestand herhaalt het koppelingsdoel van een eerdere pagina
pdf-writer = het PDF-programma weigerde het bestand: { $p0 }
output-empty-item = “{ $p0 }” heeft een leeg element: folio's en bereiken worden door komma's gescheiden
output-empty-section = “{ $p0 }” heeft een leeg element: sectienummers worden door komma's gescheiden
output-no-section = er is geen sectie { $p0 }; de secties zijn { $p1 }
output-no-sections = er is geen sectie { $p0 }: het project heeft geen secties
output-backwards = het bereik “{ $p0 }” loopt achteruit in de paginavolgorde
output-no-rows = { $p0 } wordt niet afgedrukt: het rapport heeft nog geen rijen
output-divider-place = { $p0 } wordt niet gedrukt: sectie { $p1 } bevat nog geen pagina die gedrukt wordt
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
job-cause-file-name = de naam van een bestand, gemaakt uit de codes van het project, bevat een / of een \ of een ander teken dat een bestandsnaam niet kan bevatten
job-cause-not-folder = het pad bevat een bestand waar een map hoort
job-cause-other = het systeem meldt een fout
rework-no-release = Dit project heeft nog geen vrijgegeven revisie: de wijzigingslijst vergelijkt met een vrijgave. Geef het vrij op het tabblad Controle, of kies een archiefbestand.
rework-no-archive = { $p0 } is vrijgegeven, maar het archief ervan, { $p1 }, staat niet in de map naast het project: kies het met Archiefbestand…
rework-archive-name = { $p0 } is vrijgegeven, maar de vrijgave noemt het archief met een pad, niet met een bestandsnaam, dus het wordt niet gelezen: het archief van een vrijgave is { $p1 } in de map naast het project. Kies het met Archiefbestand…
rework-archive-too-large = Het archiefbestand is groter dan een archief kan zijn (2 GiB), dus het wordt niet gelezen: kies het archiefbestand met Archiefbestand…
rework-other-archive = { $p0 } is niet het archief van { $p1 }: het is een ander bestand met die naam. Kies het archiefbestand.
rework-not-opened = Het archief opent niet: { $p0 }
rework-not-an-archive = Het bestand is geen archief van ElektraWatt, of het is beschadigd: de controle klopt niet. Kies het archief van een vrijgave (.ewarchive) of een projectarchief (.ewz) met Archiefbestand…
svg-page-size = pagina { $p0 } heeft geen maat die een SVG kan bevatten
svg-duplicate-file = pagina { $p0 } zou naar “{ $p1 }” worden geschreven, net als een eerdere pagina
zip-entry-twice = twee van de bestanden erin zouden “{ $p0 }” heten
zip-too-large = het zou te groot worden voor een ZIP-bestand zonder ZIP64
zip-not-written = het archief kon niet worden geschreven
rows-no-block = het project heeft nog geen lijst “{ $p0 }”
rows-unknown-block = geen lijst heet “{ $p0 }”: noem een lijst bij het folio van een van haar pagina's
rows-ambiguous-block = meer dan één lijst begint op folio { $p0 }
rows-wrong-kind = de lijst bij “{ $p0 }” is een “{ $p1 }”, geen “{ $p2 }”
rows-not-derived-unsupported = deze versie maakt de lijst “{ $p0 }” niet
rows-not-derived-cycle = de lijst “{ $p0 }” hangt af van haar eigen pagina's, dus haar rijen worden niet gemaakt
rows-no-kind-rows = de lijst “{ $p0 }” heeft geen rijen van het hele project
rows-unknown-strip = er is geen klemmenstrook “{ $p0 }” in de klemmenschema's
rows-unknown-strip-listed = er is geen klemmenstrook “{ $p0 }” in de klemmenschema's; die tonen { $p1 }
rows-ambiguous-strip = meer dan één klemmenstrook heeft het kenmerk “{ $p0 }”: { $p1 }
rows-no-pages = de lijst “{ $p0 }” heeft geen eigen pagina's
rows-kind-and-block = een lijst wordt bij haar blok of bij haar soort genoemd, niet bij beide
rows-kind-pages = een soort lijst heeft alleen pagina's via een rapportblok
rows-unknown-kind = er is geen soort lijst “{ $p0 }”
rows-kind-one-strip = de klemmenschema's tonen één strook tegelijk
xlsx-too-many-rows = het blad “{ $p0 }” zou { $p1 } rijen hebben, en een blad bevat er hoogstens { $p2 }: exporteer minder rijen, of als CSV
xlsx-too-many-columns = het blad “{ $p0 }” zou { $p1 } kolommen hebben, en een blad bevat er hoogstens { $p2 }: exporteer minder kolommen, of als CSV
xlsx-zip = de werkmap kan niet worden geschreven: { $p0 }; exporteer minder rijen, of als CSV
xlsx-no-base-digest = de tabel “{ $p0 }” heeft kolommen om te bewerken maar geen controlesom van de geëxporteerde cellen; dit is een fout van het programma: meld die, en exporteer intussen als CSV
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
package-no-rework = Het archief van de vrijgave achter het project staat er niet naast, dus de wijzigingslijst wordt niet gemaakt: Uitvoer ▸ Werkplaats ▸ Wijzigingslijst… zegt waarom
package-rework-nothing = Geen werk op de wijzigingslijst sinds { $p0 }
package-rework-failed = het archief van de vrijgave achter het project is niet te lezen, dus de wijzigingslijst wordt niet gemaakt: Uitvoer ▸ Werkplaats ▸ Wijzigingslijst… zegt waarom
package-holds-rework = het werk sinds { $since }: { $count ->
        [one] 1 regel
       *[many] { $n } regels
    } in de volgorde van het werk, { $count2 ->
        [one] 1 label
       *[many] { $m } labels
    } van de wijziging
package-rework-file = { $p0 } Wijzigingslijst sinds { $p1 }
package-about-rework = Het werk in de gebouwde kast sinds { $since }, in de volgorde waarin een monteur het doet: { $count ->
        [one] 1 regel.
       *[many] { $n } regels.
    }
package-about-rework-labels = { $count ->
        [one] 1 label
       *[many] { $n } labels
    } van de wijziging sinds { $since }, en alleen die: druk deze af voor de gebouwde kast.
package-contents-rework = Voor een kast gebouwd als { $p0 }: het werk sinds { $p0 } is de wijzigingslijst, { $p1 }, met de labels van de wijziging; de andere papieren zijn de hele kast zoals hij wordt.
package-lacks-marker = { $p0 }: de voorraad heeft geen merkerartikel voor { $p1 }; het labelprogramma vraagt waarop het afdrukt.
package-lacks-part = { $p0 }: { $p1 }
package-holds-labels = { $count ->
        [one] 1 bestand
       *[many] { $n } bestanden
    }, { $count2 ->
        [one] 1 label
       *[many] { $m } labels
    }
package-holds-drilling = { $count ->
        [one] 1 vlak · 1 boorsjabloon op A4 en 1 DXF
       *[many] { $n } vlakken · { $n } boorsjablonen op A4 en { $n } DXF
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
        [one] 1 regel
       *[many] { $n } regels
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
package-about-pages = Elke pagina van de tekeningen in paginavolgorde, de lijstpagina's ertussen.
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
package-contents-builds = Dit pakket bouwt { $p0 }.
package-contents-elsewhere-in = de apparaten van { $p0 } ({ $p1 })
package-contents-on-machine = op de machine ({ $p0 })
package-contents-builds-elsewhere = Dit pakket bouwt { $cabinets }. Niet { $count ->
        [one] erin
       *[many] daarin
    } gemonteerd, al staan ze in de stuklijst en de labelbestanden: { $elsewhere }.
package-about-labels-no-part = { $count ->
        [one] 1 label
       *[many] { $n } labels
    }; geen merkerartikel: kies de merker in het labelprogramma.
package-about-dxf = { $count ->
        [one] 1 gat
       *[many] { $n } gaten
    }, voor een machine; 0,0 in de hoek van het vlak van waaruit de gaten gemeten zijn.
package-about-template = { $count ->
        [one] 1 gat
       *[many] { $n } gaten
    } op { $count2 ->
        [one] 1 vel
       *[many] { $m } vellen
    } A4, af te drukken op 100 %.
package-contents-file = Inhoud.txt
package-contents-released-on = Pakket voor de werkplaats, revisie { $p0 }, vrijgegeven op { $p1 }
package-contents-released-undated = Pakket voor de werkplaats, revisie { $p0 }, vrijgegeven; de revisie vermeldt geen dag van vrijgave
package-contents-made-on = Pakket voor de werkplaats, revisie { $p0 }, gemaakt op { $p1 }
package-contents-made-on-none = Pakket voor de werkplaats, gemaakt op { $p0 }
package-contents-undated = Pakket voor de werkplaats, revisie { $p0 }; het project heeft geen datum
package-contents-undated-none = Pakket voor de werkplaats; het project heeft geen datum
package-contents-draft = CONCEPT: revisie { $p0 } is open, niet vrijgegeven. Op elke pagina van de tekeningen staat “{ $p1 }”.
package-contents-draft-none = CONCEPT: het project heeft geen revisie. Op elke pagina van de tekeningen staat “{ $p0 }”.
package-contents-release = Het pakket van de vrijgave: de pagina's dragen geen merkteken.
package-contents-ready = Voordat het naar de werkplaats ging, is het project gecontroleerd: de controle voor de vrijgave vond geen fout, geen waarschuwing en geen melding.
package-contents-stood = Voordat het naar de werkplaats ging, is het project gecontroleerd: { $count ->
        [one] 1 punt stond open
       *[many] { $n } punten stonden open
    }. Een fout houdt een vrijgave tegen; een waarschuwing of een melding houdt niets tegen.
package-no-length-site = { $count ->
        [one] 1 draad heeft geen lengte: één einde ervan wordt ter plaatse gemaakt
       *[many] { $n } draden hebben geen lengte: van elk wordt één einde ter plaatse gemaakt
    }
package-no-length-not-laid-in = { $count ->
        [one] 1 draad van { $cabinet } heeft nog geen lengte: Routeren geeft hem er een, of typ hem
       *[many] { $n } draden van { $cabinet } hebben nog geen lengte: Routeren geeft ze er een, of typ ze
    }
package-no-length-not-laid = { $count ->
        [one] 1 draad heeft nog geen lengte: typ hem
       *[many] { $n } draden hebben nog geen lengte: typ ze
    }
package-no-length-no-layout = { $count ->
        [one] 1 draad heeft geen lengte: dit project heeft geen paneellayout; typ hem, of maak de paneellayout en routeer
       *[many] { $n } draden hebben geen lengte: dit project heeft geen paneellayout; typ ze, of maak de paneellayout en routeer
    }
package-no-length-no-location = { $count ->
        [one] 1 draad van { $cabinet } heeft geen lengte: een apparaat aan een van zijn einden heeft geen locatie; geef het apparaat zijn locatie en routeer
       *[many] { $n } draden van { $cabinet } hebben geen lengte: een apparaat aan een van hun einden heeft geen locatie; geef de apparaten hun locatie en routeer
    }
package-no-length-stale = { $count ->
        [one] 1 draad heeft een lengte langs een weg die niet meer klopt, afgedrukt na "≈": Routeren geeft hem een nieuwe
       *[many] { $n } draden hebben een lengte langs een weg die niet meer klopt, afgedrukt na "≈": Routeren geeft ze nieuwe
    }
package-no-length-measure-in = { $count ->
        [one] 1 draad van { $cabinet } heeft nog geen lengte: de monteur meet hem
       *[many] { $n } draden van { $cabinet } hebben nog geen lengte: de monteur meet ze
    }
package-no-length-measure = { $count ->
        [one] 1 draad heeft nog geen lengte: de monteur meet hem
       *[many] { $n } draden hebben nog geen lengte: de monteur meet ze
    }
package-no-length-measure-no-location = { $count ->
        [one] 1 draad van { $cabinet } heeft geen lengte: een apparaat aan een van zijn einden heeft geen locatie; de monteur meet hem
       *[many] { $n } draden van { $cabinet } hebben geen lengte: een apparaat aan een van hun einden heeft geen locatie; de monteur meet ze
    }
package-no-length-elsewhere = { $count ->
        [one] 1 draad heeft geen lengte: zijn einden liggen niet allebei in een kast die dit pakket bouwt
       *[many] { $n } draden hebben geen lengte: hun einden liggen niet allebei in een kast die dit pakket bouwt
    }
package-no-length-stale-check = { $count ->
        [one] 1 draad heeft een lengte langs een weg die sindsdien veranderd is, afgedrukt na "≈": controleer hem
       *[many] { $n } draden hebben een lengte langs een weg die sindsdien veranderd is, afgedrukt na "≈": controleer ze
    }
package-contents-no-length = { $p0 } ({ $p1 }).
package-no-length-line = { $p0 }.
package-contents-every-length = Elke draad heeft zijn lengte in de draadlijst; een kabelader heeft die van zijn kabel.
package-contents-other-lengths = Elke andere draad heeft zijn lengte in de draadlijst; een kabelader heeft die van zijn kabel.
package-contents-lacks = Van de werkplaatsvoorraad beoordeelt de controle alleen of er voor elke draad een artikel in staat. Wat de bestanden missen van de voorraad en van de gegevens van zijn artikelen:
package-contents-what = Wat erin zit
package-about-label-columns = De kolommen houden de namen die het labelprogramma leest: { $p0 }.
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
package-about-drilling-folder = Per vlak met gaten: een boorsjabloon om op 100 % af te drukken en erop te leggen, en een DXF voor een machine.
package-about-lists-folder = De werkplaatslijsten, elk als de Excel-export van de lijst.
package-about-manifest = Dezelfde lijst voor een programma, met een SHA-256 van elk bestand.
package-contents-made-by = Gemaakt door ElektraWatt { $p0 }.
# De kaart van Routeren en `ew route`: de opgeslagen lopen die Routeren verwijdert (doc 12-3d §8.5); `$count` is
# `one` of `many`, `$n` het aantal.
route-ways-removed = { $count ->
        [one] 1 loop van een draad die { $cabinet } niet meer legt, wordt verwijderd: { $wires }
       *[many] { $n } lopen van draden die { $cabinet } niet meer legt, worden verwijderd: { $wires }
    }
# Voorbeeld van Bibliotheek bijwerken: wat in een kopie verandert, één regel elk (`CopyUpdate::summary`).
library-diff-cp-added = Aansluiting { $p0 } komt erbij
library-diff-cp-removed = Aansluiting { $p0 } vervalt
library-diff-cp-designation = Aansluiting { $p0 } heet nu { $p1 }
library-diff-pin-field = Aansluiting { $p0 }, { $p1 }: { $p2 } → { $p3 }
library-diff-pin-unnamed = { $p0 } (zonder naam)
library-diff-joined-alike = De twee aansluitingen { $p0 } zijn in het apparaat doorverbonden: wat erop is aangesloten, is één punt
library-diff-parted-alike = De twee aansluitingen { $p0 } zijn in het apparaat niet meer doorverbonden: wat erop is aangesloten, zijn twee punten
library-diff-joined = Aansluitingen { $p0 } en { $p1 } zijn in het apparaat doorverbonden: wat erop is aangesloten, is één punt
library-diff-parted = Aansluitingen { $p0 } en { $p1 } zijn in het apparaat niet meer doorverbonden: wat erop is aangesloten, zijn twee punten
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
props-carrier-start-x = Begin X
props-carrier-start-y = Begin Y
props-carrier-end-x = Eind X
props-carrier-end-y = Eind Y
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
where-edited-supply-in = Voeding komt hier binnen… op het punt
where-edited-stock = Werkplaatsvoorraad in Artikelen (Project ▸ Voorraad bewerken…)
where-edited-label-file = Labelbestand… (Uitvoer)
# Why Properties shows a row read-only that a command could set (the narrowing table), and where a human-only
# command's confirmed step is when nothing names it.
narrowed-sign-off = ingesteld bij de aftekening volgens de vier-ogenregel, met Controle ▸ Revisie ▸ Auteur instellen en Goedkeuren
narrowed-item-kind = de soort van een pagina-element wijzigt niet ter plekke; verwijder het element en plaats een ander
narrowed-marker-wires = de draden van een markering wijzigen door de markering te verwijderen en een andere te plaatsen
narrowed-panel-view = het aanzicht van een paneelpagina wijzigt in de eigen Eigenschappen van de pagina, onder Plaataanzicht
narrowed-own-page = blijft op zijn pagina; verwijder het en plaats het op de andere pagina
narrowed-mounted-sensor = een gemonteerde sensor staat waar zijn actuator staat; stel dit in op de actuator
narrowed-released = vrijgegeven in { $p0 }; wijzigingen gaan naar de open revisie
narrowed-potentials = een van deze potentialen heeft nog geen definitie: selecteer die alleen om naam, type of spanning te typen
human-only-step = zijn eigen bevestigde stap
clearance-none = geen
clearance-sides = links { $p0 }, rechts { $p1 }, boven { $p2 }, onder { $p3 }, vóór { $p4 } mm
footprint-unknown = onbekend
refusal-input-pin-form = “{ $p0 }” is geen aansluitpunt: typ het kenmerk van het apparaat en de aanduiding van het punt, zoals -104A1:A
refusal-input-pin-none = { $p0 } heeft geen aansluitpunt { $p1 }; zijn punten zijn { $p2 }
refusal-input-pin-many = { $p0 } heeft meer dan één aansluitpunt { $p1 }: noem het punt van één apparaat
refusal-input-form-elsewhere = Dit wordt hier niet gemaakt; het wordt gemaakt met { $p0 }
refusal-input-form-needs = De waarde komt na het woord: typ het woord, een spatie en de waarde
where-edited-cable-cores = Aders verbinden… (Tekenen ▸ Verbinden)
where-edited-bridge = Klemmen bruggen (Tekenen ▸ Verbinden)
refusal-input-range-words = “{ $p0 }” is geen bereik: typ twee hele getallen, zoals 100–199
refusal-input-grid-words = “{ $p0 }” is geen raster van de lijst: kies een van de aangeboden rasters, zoals 4 mm
where-edited-renumber-pages = Pagina's hernummeren… (Pagina ▸ Volgorde)
where-edited-crossings = Kruisingen als sprongen tonen (Tekenen ▸ Verbinden)
where-edited-rack = het rek van het station: sleep de kaart of het ventiel naar zijn positie
where-edited-bind-channel = het slepen van de rij van het kanaal naar zijn pin op het tekenvlak
where-edited-anchor-policy = het scriptcommando Ankerbeleid instellen; het venster heeft er nog geen instelling voor
where-edited-set-property = het scriptcommando Eigenschap instellen; het venster heeft er nog geen instelling voor
where-edited-set-project-settings = het scriptcommando Projectinstellingen instellen; het venster heeft er nog geen instelling voor
where-edited-bus-plugs = de rij Stekkers, die het kabelformulier van de busleiding opent
where-edited-safety-data = Veiligheidsgegevens…, op de rij van de module in de PLC-navigator
where-edited-plc-import = Uit PLC-software importeren… (PLC)
where-edited-new-station = Nieuw station… (PLC)
where-edited-title-block = Titelblokvelden… (Pagina)
where-edited-own-fields = de rijen van de eigen velden, en Nieuw eigen veld…
where-edited-tech-data = de rijen van de technische gegevens van het apparaat
where-edited-strip-editor = Klemmenstrookeditor (Bewerken)
where-edited-cp-rows = de rijen van zijn aansluitpunten, in de Eigenschappen van het apparaat
where-edited-text-slots = Tekst verbergen en Tekst terugzetten, op de tekst van een symbool op het tekenvlak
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
field-connection-derived-way = Loop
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
field-word-gives = Levert
field-word-protected-by = Beveiligd door
field-word-channel = Kanaal
field-word-tag = Kenmerk
field-word-free-length = Vrije lengte
field-word-inner-area = Binnenoppervlak
field-word-wires = Draden
field-word-behind-door = Achter de deur
field-word-clearance = Vrije ruimte
field-word-footprint = Voetafdruk
field-word-front = Voorzijde
field-word-reaches = Reikwijdte
field-word-realised-part = Uitgevoerd artikel
field-word-rotation = Draaiing
field-word-ways = Lopen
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
sensor-draw-none = zijn artikel heeft er geen
sensor-link-go = Ga naar { $p0 }
sensor-input-row-wired = { $p0 }, bedraad
sensor-position-unknown = stand
sensor-position-unread = een stand luidt ingetrokken, uitgeschoven of tussenstand n
sensor-part-unresolved = de definities van het artikel staan in geen bibliotheek: { $p0 }
drive-misfit-thread = De schroefdraad { $p0 } van { $p1 } past niet in poort { $p2 } van { $p3 } ({ $p4 }).
drive-misfit-stem = De steeknippel van { $p0 } mm van { $p1 } past niet in poort { $p2 } van { $p3 } ({ $p4 } mm).
drive-misfit-kind = { $p0 } en { $p1 }: dat past niet in elkaar.
drive-end-external = { $p0 } heeft een buitendraad
drive-end-stem = { $p0 } heeft een steeknippel
drive-port-internal = poort { $p0 } van { $p1 } heeft een binnendraad
drive-port-push-in = poort { $p0 } van { $p1 } is een insteek voor een slang
drive-port-barb = poort { $p0 } van { $p1 } is een slangpilaar
sensor-none-waiting = geen van deze sensoren wacht op een ingang: elke is ingestoken of bedraad
sensor-inputs-short = { $p0 } heeft { $p1 } vrije ingangen voor { $p2 } sensoren: kies minder sensoren of een ander station
sensor-terminal-inputs-short = { $p0 } heeft te weinig vrije ingangen (vrij: { $p1 }, in te steken sensoren: { $p2 }, zonder ingang: { $p3 }). Geef { $p0 } een ingangsmodule erbij, of steek ze een voor een in.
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
via-air-rows = uit de maten van zijn artikel, de druk aan zijn poorten en zijn bedrijfsgegevens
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
air-why-no-medium = Geen medium bereikt de poorten van { $p0 }: geef zijn persluchtaansluiting het medium (haar Eigenschappen, Medium); is er geen, teken dan een persluchtaansluiting op een fluïdumpagina
air-why-no-pressure = Het medium van { $p0 } is geen perslucht boven 0 bar: geen kracht of lucht
air-why-no-part = { $p0 } heeft geen artikel: geen kracht of lucht
air-why-not-sized = { $p0 } geeft geen { $p1 }: geen kracht of lucht
air-link-edit-part = Artikel bewerken…
air-link-choose-part = Artikel kiezen…
air-edit-part = — Artikel bewerken…
air-choose-part = — Artikel kiezen…
air-edit-part-note = { $p0 } · Artikel bewerken…
table-reason-air-no-medium = geen medium bereikt zijn poorten
table-reason-air-no-pressure = zijn medium is geen perslucht boven 0 bar
table-reason-air-no-part = hij heeft geen artikel
table-reason-air-not-sized = zijn artikel geeft zijn maten niet
table-reason-air-no-cycles = er zijn geen cycli per minuut getypt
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
line-screwed-in-no-number = geen: het apparaat zit in de poort. Met een slangartikel of een lengte wordt het een slang.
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

plc-no-config = Het project heeft geen PLC-configuratieproject: er is niets uit te wisselen.
plc-config-several = Het project heeft meerdere PLC-configuratieprojecten ({ $p0 }); noem er een.
plc-config-named = Het project heeft geen PLC-configuratieproject “{ $p0 }”; het heeft { $p1 }.
plc-config-named-none = Het project heeft geen PLC-configuratieproject “{ $p0 }”; het heeft er geen.
plc-no-station = Geen station van het configuratieproject heeft het kenmerk “{ $p0 }”.
plc-invalid-symbols = De export wordt geblokkeerd door EW-PLC-005: { $p0 }
plc-tag-table-empty = het blad is leeg: een PLC-kenmerkentabel begint met de kopregel
plc-tag-table-columns = het blad heeft geen kolom “{ $p0 }” of geen kolom “{ $p1 }”: het is geen PLC-kenmerkentabel
plc-instrument-empty = de tabel is leeg: een instrumentenlijst begint met de kopregel
plc-instrument-columns = de tabel heeft geen kolom “{ $p0 }” of geen kolom “{ $p1 }”: het is geen instrumentenlijst
plc-instrument-signal = rij { $p0 }: het signaaltype van { $p1 } is “{ $p2 }”; het is DI, DO, AI of AO
plc-instrument-twice = rij { $p0 }: het kenmerk { $p1 } staat twee keer in de lijst
plc-unwritable-rows = De PLC-kenmerkentabel zou { $p0 } rijen hebben; een blad bevat er hoogstens { $p1 }: exporteer minder stations.
plc-unwritable = De PLC-kenmerkentabel kan niet als werkmap worden geschreven.

## An import that is not applied, a re-import of a file that is no earlier import, a parts import that needs a bump

import-apply-too-large = { $p0 } maakt meer records dan een import kan vastleggen ({ $p1 }); er is niets geïmporteerd.
import-apply-no-lineage = De import noemt geen importherkomst; er is niets geïmporteerd.
import-not-a-reimport = { $p0 } is geen eerdere import van dit project; importeer het in een nieuw project.
dxf-cache = Het bestand van de ondergrond kon niet in de ondergrondcache worden bewaard; sluit het in plaats daarvan in.
catalog-needs-bump-row = regel { $p0 }: { $p1 } ({ $p2 })
catalog-needs-bump = { $count ->
        [one] 1 artikel is gewijzigd onder zijn gepubliceerde versie (geef de import `--bump` om het als de volgende patchversie te schrijven): { $rows }
       *[many] { $n } artikelen zijn gewijzigd onder hun gepubliceerde versie (geef de import `--bump` om ze als de volgende patchversie te schrijven): { $rows }
    }

# Een eigen tabel die een import leest, geweigerd: symbol-map.csv naast een QElectroTech-bestand, fndef-map.toml met de
# EPLAN-functiedefinities. $p0 het bestand; de plaats erin; wat er mis is.
map-file-unreadable = { $p0 } kan niet worden gelezen
map-file-too-large = { $p0 } is groter dan { $p1 }, het meeste dat zo'n tabel mag zijn
map-file-at = { $p0 }, regel { $p1 }: { $p2 }
map-file-at-column = { $p0 }, regel { $p1 }, kolom “{ $p2 }”: { $p3 }
map-file-at-place = { $p0 }, regel { $p1 }, teken { $p2 }: { $p3 }
symbol-map-unknown-column = de kolom “{ $p0 }” is geen kolom van een symbooltabel, die heeft { $p1 }
symbol-map-missing-column = de kolom “{ $p0 }” ontbreekt
symbol-map-no-element = de regel noemt geen elementdefinitie
symbol-map-mapped-already = “{ $p0 }” is al gekoppeld op regel { $p1 }
symbol-map-no-function = de regel noemt geen functiedefinitie
symbol-map-unknown-function = geen functiedefinitie van de starterbibliotheek heeft de sleutel “{ $p0 }”
symbol-map-not-bound = “{ $p0 }” is geen spoel, contact, klem of onderbrekingspunt, de functies die een symbooltabel koppelt
symbol-map-no-cp = “{ $p0 }” heeft geen aansluitpunt “{ $p1 }”; het heeft { $p2 }
symbol-map-cp-twice = het aansluitpunt “{ $p0 }” staat er twee keer in
symbol-map-no-text = “{ $p0 }” noemt geen tekst: schrijf “label”, “user”, “-” of de naam van een elementinformatie
symbol-map-not-taken-coil = een spoel neemt niets in deze kolom
symbol-map-not-taken-contact = een contact neemt niets in deze kolom
symbol-map-not-taken-terminal = een klem neemt niets in deze kolom
symbol-map-not-taken-ip = een onderbrekingspunt neemt niets in deze kolom
fndef-map-not-toml = dit is geen TOML
fndef-map-not-rows = dit is geen tabel van regels: elke regel “[[map]]” heeft een category, een group, een id, een fndef en zo nodig een kind, elk een tekst tussen aanhalingstekens
fndef-map-row-incomplete = de regel heeft een category, een group en een fndef nodig, en geen lege id
fndef-map-unknown-fndef = “{ $p0 }” is geen functiedefinitie van de starterbibliotheek
ewz-unreadable = het kan niet worden gelezen
ewz-too-large = het is groter dan de { $p0 } die een .ewz mag bevatten
ewz-entry-name = { $p0 }: “{ $p1 }”
ewz-entry-twice = het bevat het bestand “{ $p0 }” twee keer
ewz-limit = het bevat meer dan een .ewz mag bevatten
ewz-entry-damaged = het bestand “{ $p0 }” in het archief is beschadigd
ewz-form = het heeft niet de vorm van een .ewz die dit programma schrijft
ewz-not-project-file = het bevat “{ $p0 }”, dat geen bestand van een project is
ewz-pending = het manifest geeft “{ $p0 }” nog geen hash (het project is samengevoegd)
ewz-hash = “{ $p0 }” bevat niet wat het manifest zegt
ewz-missing = het manifest noemt “{ $p0 }”, dat niet in het archief staat
ewz-extract-exists = de map “{ $p0 }” staat ernaast, en een .ewz wordt alleen in een nieuwe map uitgepakt
ewz-extract-staging = de map “{ $p0 }” van een ander of onderbroken uitpakken staat ernaast: verwijder die en probeer het opnieuw
ewz-extract-unwritable = “{ $p0 }” kon niet worden geschreven
ewz-extract-verify = “{ $p0 }” las niet terug zoals het geschreven was
ewz-extract-not-durable = de map “{ $p0 }” is helemaal uitgepakt, maar de schijf heeft het niet bevestigd: het overleeft een stroomstoring misschien niet
ewz-pack-unsaved = het project is nog niet opgeslagen: sla het eerst op
ewz-pack-incomplete = een opslag is nog niet voltooid: wacht tot die klaar is en exporteer dan opnieuw
ewz-pack-changed = “{ $p0 }” is op de schijf veranderd sinds het project is opgeslagen, door een ander programma
ewz-pack-changed-since-open = “{ $p0 }” is op de schijf veranderd sinds het project is geopend: open het project opnieuw
ewz-pack-merged = het project is samengevoegd en sindsdien niet opgeslagen: sla het eerst op
ewz-pack-unreadable = een bestand van het project kan niet worden gelezen: { $p0 }
ewz-pack-too-many = het project heeft { $p0 } bestanden, meer dan de { $p1 } die een .ewz bevat: deel in plaats daarvan de projectmap
ewz-pack-not-git = “{ $p0 }” is geen git-bestand dat een .ewz bevat
texts-stepped-aside = De teksten van { $p0 } zijn naar een andere plaats verplaatst: er staat nu iets waar ze stonden.
texts-stepped-aside-one-more = De teksten van { $p0 } en nog 1 symbool zijn naar andere plaatsen verplaatst: er staat nu iets waar ze stonden.
texts-stepped-aside-more = De teksten van { $p0 } en nog { $p1 } symbolen zijn naar andere plaatsen verplaatst: er staat nu iets waar ze stonden.
pins-on-one-point = { $p0 } staat op { $p1 }, en de pagina toont geen draad ertussen.
pins-on-one-point-tube = { $p0 } staat op { $p1 }, en de pagina toont geen slang ertussen.
texts-of-ip = onderbrekingspunt { $p0 }
texts-of-sensor-mark = de markering van sensor { $p0 }
