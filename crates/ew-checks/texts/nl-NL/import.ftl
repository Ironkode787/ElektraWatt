# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# Wat een bevinding van een import zegt (`ew_interop_api::Say`, doc 14 §2.4): één tekst `import-<soort>` voor elke
# soort bevinding die een importer kent, met de argumenten onder de namen die de soort vastlegt. Een waarde uit het
# bronbestand (een naam, een pad, een waarde zoals getypt) staat zoals ze is; een woord van het programma dat een
# importer bij naam bewaart (een eenheid, een soort record, een reden) staat hier in een term. Het migratierapport (de
# EW-IMP-regels) en het rapport van de import zelf lezen deze teksten.

## De woorden die een importer bij naam bewaart: `import-word-<argument>-<waarde>`, waardoor het argument van die naam wordt vervangen

-dropped = rij overgeslagen:

import-word-unit-um = micrometer
import-word-unit-mm = millimeter
import-word-unit-cm = centimeter
import-word-unit-dm = decimeter
import-word-unit-m = meter
import-word-unit-in = inch
import-word-unit-ft = voet
import-word-unit-yd = yard

import-word-what-parent = bovenliggend item
import-word-what-interruption-point = onderbrekingspunt
import-word-what-terminal = klem
import-word-what-location = locatie
import-word-what-party = partij

import-word-rows-devices = apparaten
import-word-rows-structure = structuur

import-word-why-syntax = geen decimaal getal
import-word-why-too-long = te veel significante cijfers
import-word-why-out-of-range = waarde buiten het bereik

import-word-route_reason-no-position = een uiteinde heeft geen plaats op de pagina
import-word-route_reason-direction-unknown = de richting van een klem is onbekend
import-word-route_reason-out-of-range = een coördinaat ligt buiten het bereik
import-word-route_reason-slanted = een segment loopt niet horizontaal of verticaal
import-word-route_reason-off-grid = een hoek ligt niet op het raster van 5 px
import-word-route_reason-overlap = een segment loopt over een ander

import-word-end_reason-no-cp = de klem is niet aan een aansluitpunt gekoppeld
import-word-end_reason-not-imported = het element is niet geïmporteerd
import-word-end_reason-terminal-not-found = klem niet gevonden
import-word-end_reason-terminal-not-specified = klem niet opgegeven
import-word-end_reason-element-not-found = element niet gevonden
import-word-end_reason-terminal-id-not-found = klem-ID niet gevonden
import-word-end_reason-nothing-named = geen element en geen klem-ID

import-word-drop_reason-builtin-fndef = de definitie verwijst naar een ingebouwde functiedefinitie
import-word-drop_reason-cable-or-fndef = de kabel of de functiedefinitie is niet geïmporteerd
import-word-drop_reason-master-or-fndef = de master of de functiedefinitie is niet geïmporteerd
import-word-drop_reason-ip-fndef = een foliorapport heeft het ingebouwde onderbrekingspunt `ew.fn.ip` nodig, dat niet beschikbaar is
import-word-drop_reason-terminal-builtin-fndef = de klemdefinitie verwijst naar een ingebouwde functiedefinitie

import-word-logo_reason-no-logo = het logo staat niet in het sjabloon
import-word-logo_reason-storage = het logo is opgeslagen in een indeling die niet wordt ondersteund
import-word-logo_reason-too-large = het bestand is groter dan de grens
import-word-logo_reason-refused = het bestand is geen ondersteunde afbeelding
import-word-logo_reason-no-size = het afbeeldingsbestand bevat geen afmetingen
import-word-logo_reason-geometry = het logo past niet in zijn cel

import-word-dimension-width = breedte
import-word-dimension-height = hoogte
import-word-dimension-depth = diepte

import-word-ident-type-number = typenummer
import-word-ident-order-number = bestelnummer

import-word-role-main = hoofdfunctie
import-word-role-aux = hulpfunctie

import-word-direction-target = doel
import-word-direction-source = bron

import-word-arrow-incoming = binnenkomende
import-word-arrow-outgoing = uitgaande

## Een import die geen eigen soort vond

import-unknown = Deze bevinding komt uit een nieuwere versie van ElektraWatt en kan in deze versie niet worden weergegeven.

## Tabellen van het `ew`-dialect

import-tables-column-unknown = onbekende kolom “{ $column }” genegeerd
import-tables-columns-missing = tabel niet geïmporteerd: verplichte kolom(men) ontbreken: { $columns }
import-tables-row-key-empty = { -dropped } lege sleutel
import-tables-row-key-duplicate = { -dropped } dubbele sleutel
import-tables-findings-capped = { $count } verdere bevindingen zijn niet vermeld (hoogstens { $limit } per import)
import-tables-file-not-csv = geen .csv-bestand, genegeerd
import-tables-table-unknown = onbekende tabel, genegeerd
import-tables-csv-bom = tabel niet geïmporteerd: het bestand begint met een byteordemarkering
import-tables-csv-not-utf8 = tabel niet geïmporteerd: regel { $line }: geen geldige UTF-8
import-tables-csv-empty = tabel niet geïmporteerd: het bestand heeft geen kopregel
import-tables-csv-empty-column-name = tabel niet geïmporteerd: kolom { $column } heeft geen naam
import-tables-csv-duplicate-column = tabel niet geïmporteerd: kolomnaam “{ $name }” komt dubbel voor
import-tables-csv-empty-line = tabel niet geïmporteerd: regel { $line }: lege regel
import-tables-csv-stray-quote = tabel niet geïmporteerd: regel { $line }, kolom { $column }: onverwacht aanhalingsteken
import-tables-csv-stray-cr = tabel niet geïmporteerd: regel { $line }, kolom { $column }: onverwachte wagenterugloop
import-tables-csv-unterminated-quote = tabel niet geïmporteerd: regel { $line }, kolom { $column }: het afsluitende aanhalingsteken ontbreekt
import-tables-csv-ragged-row = tabel niet geïmporteerd: regel { $line }: { $expected } velden verwacht, { $found } gevonden
import-tables-cell-empty = { -dropped } kolom “{ $column }” is leeg
import-tables-cell-not-ident = { -dropped } kolom “{ $column }”: “{ $value }” is geen identificatie: { $ident_why }
import-tables-cell-not-uint = { -dropped } kolom “{ $column }”: “{ $value }” is geen geheel getal van 0 of hoger
import-tables-cell-out-of-range = { -dropped } kolom “{ $column }”: “{ $value }” ligt buiten het bereik
import-tables-cell-not-int = { -dropped } kolom “{ $column }”: “{ $value }” is geen geheel getal
import-tables-cell-not-dec = { -dropped } kolom “{ $column }”: “{ $value }” is geen decimaal getal: { $number_why }
import-tables-cell-not-gauge = { -dropped } kolom “{ $column }”: “{ $value }” is geen AWG-maat (AWG40 tot AWG4/0)
import-tables-cell-not-bool = { -dropped } kolom “{ $column }”: “{ $value }” is niet true of false
import-tables-cell-not-date = { -dropped } kolom “{ $column }”: “{ $value }” is geen datum (JJJJ-MM-DD)
import-tables-cell-list-malformed = { -dropped } kolom “{ $column }”: onjuiste lijst “{ $value }”
import-tables-cell-not-one-of = { -dropped } kolom “{ $column }”: “{ $value }” is niet een van { $names }
import-tables-cell-length-count = { -dropped } kolom “{ $column }”: { $expected } lengten in mm, niet { $found }
import-tables-cell-not-point = { -dropped } kolom “{ $column }”: “{ $value }” is geen punt `u v`
import-tables-cell-tech-malformed = { -dropped } kolom “{ $column }”: “{ $value }” is niet <sleutel>=<waarde>
import-tables-cell-tech-unit-unknown = { -dropped } kolom “{ $column }”: “{ $symbol }” is geen eenheid van het formaat
import-tables-cell-key-repeated = { -dropped } kolom “{ $column }”: een sleutel komt dubbel voor
import-tables-cell-colour-invalid = { -dropped } kolom “{ $column }”: “{ $value }”: { $colour_why }
import-tables-colour-foreign = kolom “{ $column }”: “{ $alias }” bewaard als vreemde kleurcode (IEC 60757: { $code })
import-tables-colour-foreign-many = kolom “{ $column }”: { $pairs } bewaard als vreemde kleurcodes (IEC 60757)
import-tables-colour-foreign-refused = { -dropped } kolom “{ $column }”: “{ $alias }” is een vreemde kleurcode (IEC 60757: { $code }). Een strenge import accepteert geen vreemde codes (EW-CORE-031).
import-tables-colour-foreign-many-refused = { -dropped } kolom “{ $column }”: { $pairs } zijn vreemde kleurcodes (IEC 60757). Een strenge import accepteert geen vreemde codes (EW-CORE-031).
import-tables-fix-use-colours = gebruik { $codes }
import-tables-unknown = { -dropped } { $what } “{ $value }” is onbekend
import-tables-unknown-in = { -dropped } { $what } “{ $value }” in kolom “{ $column }” is onbekend
import-tables-parent-cycle = { -dropped } de bovenliggende items verwijzen in een kring naar elkaar ({ $rows })
import-tables-parent-dropped = { -dropped } het bovenliggende item “{ $parent }” is overgeslagen
import-tables-not-interruption-point = { -dropped } “{ $value }” is geen onderbrekingspunt
import-tables-interruption-point-no-cp = { -dropped } “{ $value }” heeft geen aansluitpunt
import-tables-not-endpoint = { -dropped } “{ $value }” is geen eindpunt (`<apparaat>:<aansluitpunt>`, `ip:<punt>` of `@<aftakking>`)
import-tables-terminal-cp-needs-selector = { -dropped } “{ $value }”: het aansluitpunt van een klem heeft een kiezer nodig (`/a`, `/s1`, `/field` …)
import-tables-occurrence-bad = { -dropped } “{ $value }”: onjuist volgnummer
import-tables-occurrence-from-one = { -dropped } “{ $value }”: volgnummers tellen vanaf 1
import-tables-device-no-cp = { -dropped } apparaat “{ $device }” heeft geen aansluitpunt “{ $designation }”{ $count ->
        [0] { "" }
       *[other] . Beschikbaar: { $points }.
    }
import-tables-endpoint-ambiguous = { -dropped } “{ $value }” is dubbelzinnig. Voeg `#<n>` toe ({ $count } aansluitpunten “{ $designation }”).
import-tables-occurrence-of = { -dropped } “{ $value }”: volgnummer { $index } van { $count }
import-tables-terminal-no-cp = { -dropped } klem “{ $terminal }” heeft geen aansluitpunt “/{ $selector }”
import-tables-terminal-cp-ambiguous = { -dropped } klem “{ $terminal }”: “/{ $selector }” is dubbelzinnig ({ $count } aansluitpunten)
import-tables-frame-row-range = { -dropped } cel “{ $cell }”: de rij moet A–H zijn
import-tables-frame-column-range = { -dropped } cel “{ $cell }”: de kolom moet 0–16 zijn
import-tables-place-off-grid = { -dropped } plaats ligt niet op het paginaraster
import-tables-place-unreachable = { -dropped } het ankerpunt van het symbool kan niet precies op deze celplaats worden gezet (anker op een halve rasterstap)
import-tables-place-out-of-range = { -dropped } plaats buiten het bereik
import-tables-column-needs = { -dropped } kolom “{ $column }” heeft kolom “{ $other }” nodig
import-tables-columns-need = { -dropped } kolommen { $columns } hebben kolom “{ $other }” nodig
import-tables-column-required-with = { -dropped } kolom “{ $column }” is leeg (verplicht bij “{ $other }”)
import-tables-not-cable-device = { -dropped } “{ $value }” is geen kabelapparaat
import-tables-not-cable-device-in = { -dropped } “{ $value }” in kolom “{ $column }” is geen kabelapparaat
import-tables-route-needs-page = { -dropped } kolom `route` heeft een pagina nodig
import-tables-kind-unsupported = { -dropped } kolom `kind`: “{ $value }” wordt niet ondersteund (wire, core, bridge of bus)
import-tables-cable-only-for-bus = { -dropped } kolom `cable` wordt alleen gelezen bij soort `bus`
import-tables-endpoints-same = { -dropped } beide eindpunten zijn hetzelfde
import-tables-route-end-not-drawn = { -dropped } kolom `route`: “{ $value }” is geen aftakking en geen getekend aansluitpunt van een symbool of black box op de pagina van de verbinding
import-tables-route-corner-out-of-range = { -dropped } kolom `route`: een hoek ligt buiten het bereik
import-tables-route-end-off-grid = { -dropped } kolom `route`: het punt van een uiteinde ligt niet op het paginaraster
import-tables-route-corner-off-grid = { -dropped } kolom `route`: een hoek ligt niet op het paginaraster
import-tables-route-item-bad = { -dropped } kolom `route`: “{ $value }” is niet `<cel>` of `<cel> <dx> <dy>`
import-tables-route-px-bad = { -dropped } “{ $value }” is geen geheel aantal px
import-tables-junction-dropped = { -dropped } de aftakking “{ $value }” is overgeslagen
import-tables-sequence-unknown-connection = { -dropped } onbekende verbinding in de volgorde: “{ $value }”
import-tables-sequence-not-at-junction = { -dropped } verbinding “{ $connection }” eindigt niet bij aftakking “{ $junction }”
import-tables-sequence-listed-twice = { -dropped } verbinding “{ $connection }” staat dubbel in de lijst
import-tables-sequence-missing = { -dropped } verbinding “{ $connection }” eindigt bij aftakking “{ $junction }” maar ontbreekt in de volgorde van die aftakking
import-tables-scheme-invalid = { -dropped } kolom `scheme`: “{ $value }” is niet default, child of named:<naam>
import-tables-strip-group-bad = { -dropped } kolom `strip_groups`: “{ $value }” is niet <van>-<tot>:<opschrift>
import-tables-cable-length-bad = { -dropped } kolom `cable_length`: “{ $value }” is niet missing, from_part of een lengte in mm
import-tables-strip-and-cable = { -dropped } een apparaat is een klemmenstrook of een kabel, niet allebei
import-tables-key-must-be = { -dropped } de sleutel moet “{ $key }” zijn
import-tables-not-strip = { -dropped } “{ $value }” is geen klemmenstrook
import-tables-template-origin =
    { -dropped } kolom `part`: het apparaat heeft geen artikel “{ $part }” waarin sjabloon { $template } het eerste is met functiedefinitie “{ $fndef }” en rol { $role } (regel van de sjabloonherkomst)
import-tables-interruption-point-has-no-device = { -dropped } een onderbrekingspunt heeft geen apparaat
import-tables-device-empty = { -dropped } kolom `device` is leeg (alleen onderbrekingspunten hebben geen apparaat)
import-tables-cp-alias-bad = { -dropped } kolom `cp_aliases`: “{ $value }” is niet <aanduiding>=<alias>
import-tables-cp-alias-no-single-cp = { -dropped } kolom `cp_aliases`: “{ $value }” komt niet overeen met precies één aansluitpunt
import-tables-main-function-repeats = { -dropped } apparaat “{ $device }” heeft al een hoofdfunctie
import-tables-cp-alias-repeats = { -dropped } twee aliassen voor één aansluitpunt
import-tables-no-main-function = { -dropped } apparaat “{ $device }” heeft geen hoofdfunctie
import-tables-slot-pos-bad = { -dropped } kolom `slot_pos`: “{ $value }” is niet `<plaats> <x> <y>`
import-tables-orient-bad = { -dropped } kolom `orient`: “{ $value }” is geen letter A tot H
import-tables-interruption-point-drawn-alone = { -dropped } een onderbrekingspunt kan niet samen met een andere functie worden getekend
import-tables-functions-of-different-devices = { -dropped } de functies horen bij verschillende apparaten
import-tables-interruption-point-drawn-twice = { -dropped } onderbrekingspunt “{ $value }” heeft al een weergave
import-tables-interruption-point-wrong-arrow =
    { -dropped } een { $direction }-onderbrekingspunt wordt getekend met de { $arrow } pijl. Symbool “{ $symbol }” is voor de andere richting.
import-tables-symbol-no-arrangement = { -dropped } symbool “{ $symbol }” heeft geen opstelling “{ $arrangement }”
import-tables-symbol-no-text-slot = { -dropped } symbool “{ $symbol }” heeft geen tekstvak { $slot }
import-tables-slot-moved-twice = { -dropped } kolom `slot_pos` verplaatst tekstvak { $slot } twee keer
import-tables-black-box-off-grid = { -dropped } de vorm van de black box ligt niet op het paginaraster
import-tables-interruption-point-undrawn = { -dropped } onderbrekingspunt zonder weergave
import-tables-order-code-repeats = { -dropped } “{ $assembly }” heeft al een bestelcode met n = { $n }
import-tables-covers-listed-twice = { -dropped } kolom `covers`: “{ $key }” staat dubbel in de lijst
import-tables-covers-not-descendant = { -dropped } kolom `covers`: “{ $key }” is niet “{ $assembly }” en valt er niet onder
import-tables-rate-zero = { -dropped } kolom `rate`: een datasnelheid van 0 bit/s
import-tables-address-invalid = { -dropped } kolom `address`: “{ $value }” is niet tbd, not_applicable of een PROFIBUS-stationsadres van een profibus_dp-poort
import-tables-function-dropped = { -dropped } de functie “{ $value }” is overgeslagen
import-tables-path-rail-points = { -dropped } kolom `path`: een rail heeft twee punten, niet { $count }
import-tables-path-duct-points = { -dropped } kolom `path`: een kabelgoot heeft minstens twee punten, niet { $count }
import-tables-path-no-length = { -dropped } kolom `path`: segment { $index } heeft geen lengte
import-tables-path-slanted = { -dropped } kolom `path`: segment { $index } loopt niet horizontaal of verticaal
import-tables-location-has-space = { -dropped } de locatie heeft al layoutruimte “{ $first }”. Een locatie kan maar één layoutruimte hebben.
import-tables-plate-frame-one-point = { -dropped } kolom `plate_frame`: vul één punt in als `u v`
import-tables-space-has-enclosure = { -dropped } de layoutruimte heeft al kast “{ $first }”. Een layoutruimte kan maar één kast hebben.
import-tables-rail-profile-bad = { -dropped } kolom `profile`: het railprofiel moet een van deze zijn: ts35x7_5, ts35x15, ts32 of ts15
import-tables-duct-size-bad = { -dropped } kolommen `width` en `height`: beide moeten een lengte zijn die groter is dan 0
import-tables-rail-position-negative = { -dropped } kolom `s`: een plaats op een rail kan niet negatief zijn
import-tables-device-not-using-part = { -dropped } apparaat “{ $device }” gebruikt artikel “{ $part }” niet
import-tables-carrier-is-duct = { -dropped } drager “{ $carrier }” is een kabelgoot. Op een kabelgoot kan niets worden geplaatst.
import-tables-device-already-placed = { -dropped } apparaat “{ $device }” is met dit artikel al geplaatst door “{ $first }”
import-tables-clamp-bad = { -dropped } kolom “{ $column }”: “{ $value }” is geen klem (a–z, s<n>, rail)
import-tables-pattern-index-repeats = { -dropped } patroonindex { $index } komt dubbel voor
import-tables-template-cps-empty = { -dropped } kolom `cps` is leeg (voor een sjabloonfunctie zijn patroonindexen verplicht)
import-tables-template-cp-not-in-pattern = { -dropped } kolom `cps`: “{ $value }” is geen index van het aansluitpatroon van het artikel
import-tables-pattern-indexes-repeat = { -dropped } dubbele indexen in het aansluitpatroon
import-tables-station-dropped = het configuratieproject “{ $value }” is overgeslagen. Het stationsaspect is verwijderd.
import-tables-solenoid-bad = { -dropped } kolom `position_map`: “{ $value }” is niet <magneetspoel>:<kanaaluitdrukking> (`14:2p`)
import-tables-io-bad = { -dropped } kolom `io`: “{ $value }” is niet <in|out>:<bits>[:<digital|analog>]
import-tables-channel-repeats = { -dropped } dubbel kanaal: “{ $module }” heeft al kanaal { $number }
import-tables-binding-is-junction = { -dropped } kolom `binding` moet een aansluitpunt zijn, geen aftakking
import-tables-ends-same-device = { -dropped } beide uiteinden zijn hetzelfde apparaat
import-tables-profile-row-missing = tabel genegeerd: profiles.csv heeft geen rij “{ $kind }” voor deze tabel
import-tables-profile-repeats = { -dropped } een tweede profiel “{ $kind }”
import-tables-dbu-code-bad = { -dropped } kolom `dbu_code`: “{ $value }” is niet <code>:<basis>:<tint>
import-tables-cell-not-json = { -dropped } kolom “{ $column }”: geen JSON: { $reason }
import-tables-size-differs = { -dropped } kolom “{ $class }”: de maat “{ $size }” is anders dan “{ $first }” in een eerdere rij
import-tables-folio-range-reversed = { -dropped } folio_from is hoger dan folio_to
import-tables-grid-bad = { -dropped } kolom `grid`: “{ $value }” is niet qet10 of mm4
import-tables-view-columns-go-together = { -dropped } view_surface en view_datum moeten samen worden ingevuld
import-tables-view-datum-one-point = { -dropped } kolom `view_datum`: vul één punt in als `x y` in mm
import-tables-surface-view-needs-panel-layout = { -dropped } een vlakweergave kan alleen op een panel_layout-pagina staan
import-tables-embedded-columns-go-together = { -dropped } embedded_page en embedded_rect moeten samen worden ingevuld
import-tables-block-needs-first-folio = { -dropped } een paginagericht blok heeft first_folio nodig
import-tables-rect-bad = { -dropped } kolom `embedded_rect`: “{ $value }” is niet x0;y0;x1;y1
import-tables-rect-reversed = { -dropped } kolom `embedded_rect`: “{ $value }” heeft een tweede hoek die kleiner is dan de eerste
import-tables-format-product-sign = { -dropped } kolom “{ $column }”: niet toegestaan in een formaat: het productteken `-`
import-tables-format-unclosed = { -dropped } kolom “{ $column }”: onafgesloten `{"{"}` in “{ $format }”
import-tables-format-unknown-token = { -dropped } kolom “{ $column }”: onbekend teken “{"{"}{ $token }{"}"}” in “{ $format }”
import-tables-format-stray-brace = { -dropped } kolom “{ $column }”: losse `{"}"}` in “{ $format }”
import-tables-numbering-format-required = { -dropped } kolom `numbering_format` is verplicht bij de andere nummeringskolommen
import-tables-project-one-row = { -dropped } project.csv moet precies één rij hebben
import-tables-supply-needs-values = { -dropped } een voeding heeft supply_u_nom en supply_frequency nodig
import-tables-checker-is-author = { -dropped } kolommen `author` en `checker`: de controleur kan niet dezelfde partij zijn als de auteur
import-tables-second-open-revision = { -dropped } kolom `state`: een tweede open revisie. Er kan maar één revisie open zijn.
import-tables-changed-page-twice = { -dropped } kolom `changed_pages`: pagina “{ $value }” staat dubbel in de lijst
import-tables-revision-label-bad = { -dropped } kolom `key`: geen revisielabel

## QElectroTech

import-qet-style-unsupported = stijl “{ $name }:{ $value }” wordt niet ondersteund
import-qet-style-pairs-dropped = { $count } verdere niet-ondersteunde stijlparen overgeslagen
import-qet-style-pairs-not-parsed = { $count } verdere stijlparen niet gelezen. Per primitief worden er hoogstens { $limit } gelezen.
import-qet-style-pairs-over-budget = { $count } niet-ondersteunde stijlparen overgeslagen. Per definitie worden er hoogstens { $limit } bewaard.
import-qet-findings-over-cap = { $count } verdere bevindingen in deze definitie zijn niet vermeld. Per definitie worden er hoogstens { $limit } gemeld.
import-qet-line-end-unsupported = lijneinde “{ $value }” wordt niet ondersteund, getekend zonder markering
import-qet-arc-fill-unsupported = het vullen van een boog wordt niet ondersteund, getekend zonder vulling
import-qet-terminal-type-unsupported = klemsoort “{ $value }” wordt niet ondersteund
import-qet-alignment-unsupported = { $attribute } “{ $value }” wordt niet ondersteund, { $used } gebruikt
import-qet-font-not-understood = lettertype “{ $value }” niet herkend, standaardstijl gebruikt
import-qet-size-not-understood = grootte “{ $value }” niet herkend, standaardstijl gebruikt
import-qet-font-substituted = lettertypefamilie “{ $family }” vervangen door { $by }
import-qet-font-substituted-no-table = lettertypefamilie “{ $family }” vervangen door { $by } (niet in de lettertypetabel)
import-qet-text-colour-dropped = tekstkleur “{ $value }” weggelaten
import-qet-element-unsupported = niet-ondersteund element <{ $name }> weggelaten
import-qet-name-language-dropped = naam met taal “{ $value }” weggelaten: geen taalcode
import-qet-item-attribute-missing = item overgeslagen: attribuut { $name } ontbreekt
import-qet-item-attribute-bad = item overgeslagen: attribuut { $name }=“{ $value }”: { $why }
import-qet-item-value-bad = item overgeslagen: { $attribute }: { $why }
import-qet-item-marker-coordinate = item overgeslagen: een coördinaat van een markering ligt buiten het bereik
import-qet-item-line-length = item overgeslagen: de lengte van een lijn ligt buiten het bereik
import-qet-item-marker-radius = item overgeslagen: de straal van een markering ligt buiten het bereik
import-qet-item-polygon-points = item overgeslagen: de veelhoek heeft { $count } punt(en), minstens 2 nodig
import-qet-item-terminal-orientation = item overgeslagen: klemrichting “{ $value }” niet herkend
import-qet-item-user-property-empty = item overgeslagen: lege naam voor een eigen eigenschap
import-qet-item-user-property-bad = item overgeslagen: eigen eigenschap { $name }: { $ident_why }
import-qet-item-text-lines = item overgeslagen: tekst: te veel regels
import-qet-item-text-line-range = item overgeslagen: tekst: een regel ligt buiten het bereik
import-qet-item-text-from-bad = item overgeslagen: text_from “{ $value }” niet herkend
import-qet-item-composite-bad = item overgeslagen: qet.composite: { $ident_why }
import-qet-label-shared = label “{ $label }” wordt door meerdere elementen gebruikt. Elk element houdt het als eigen kenmerk.
import-qet-label-off-rule = label “{ $label }” past niet bij de paginaregel {"{"}page{"}"}{"{"}letter{"}"}{"{"}counter{"}"}. Het is bewaard als eigen kenmerk en wordt niet hernummerd.
import-qet-label-not-ident = label “{ $label }” is geen identificatie. Het is bewaard als tekst en het kenmerk is niet genummerd.
import-qet-slave-without-master = slave-element zonder gekoppelde master. Het is geïmporteerd als een apart apparaat met een hoofdfunctie.
import-qet-elements-unlabelled =
    { $count ->
        [one] 1 element zonder label. Het apparaatkenmerk krijgt de voorvoegselletter van het element of anders van de soort (“{ $letter }” als die onbekend is) en wordt bij de import genummerd. Het kenmerk wordt niet op de pagina afgedrukt, net als in QET
       *[other] { $count } elementen zonder label. De apparaatkenmerken krijgen de voorvoegselletter van het element of anders van de soort (“{ $letter }” als die onbekend is) en worden bij de import genummerd. De kenmerken worden niet op de pagina afgedrukt, net als in QET
    }.
import-qet-element-info-kept = elementinformatie “{ $name }” bewaard als tekst bij { $count } elementen (niet overgebracht naar artikel-, gegevens- of structuurvelden)
import-qet-element-text-bad-position = tekst { $number } van het element overgeslagen: onjuiste x/y
import-qet-element-dropped-position = element weggelaten: plaats buiten het bereik
import-qet-element-dropped-definition = element weggelaten: elementdefinitie “{ $path }” niet gevonden of niet geïmporteerd
import-qet-element-uuid-shared = element-UUID is gelijk aan die van een eerder element (kopiëren en plakken). De elementen worden onderscheiden door folio en volgnummer.
import-qet-thumbnail-graphic = miniatuurelement is een afbeelding en wordt niet geïmporteerd
import-qet-black-box = QElectroTech heeft geen soort voor dit element. Het is geïmporteerd als een apparaatkader met zijn aansluitingen.
import-qet-pass-through-terminals = { $count } klemmen waar een doorgangspaar wordt verwacht. Er zijn geen interne koppelingen gemaakt.
import-qet-project-findings-capped = { $count } verdere bevindingen niet vermeld (hoogstens { $limit } per project): { $per_code }
import-qet-free-text-bad-position = vrije tekst overgeslagen: onjuiste x/y
import-qet-shape-point-no-xy = vorm overgeslagen: een punt zonder x/y
import-qet-shape-few-points = vorm overgeslagen: minder dan twee punten
import-qet-shape-type-unknown = vorm overgeslagen: vormsoort “{ $value }” niet herkend
import-qet-shape-out-of-range = vorm overgeslagen: { $why }
import-qet-shape-dash-dot-dot = streep-punt-punt-lijn getekend als streep-punt
import-qet-shape-pen-style = lijnstijl “{ $value }” getekend als doorgetrokken
import-qet-shape-pen-colour = lijnkleur “{ $value }” getekend in zwart
import-qet-shape-brush = vulling “{ $value }” getekend als gevuld
import-qet-image-too-large = afbeelding overgeslagen: het afbeeldingsbestand is { $size }, meer dan de grens van { $limit }
import-qet-image-refused = afbeelding overgeslagen: { $image_why }
import-qet-image-no-size = afbeelding overgeslagen: het afbeeldingsbestand bevat geen afmetingen
import-qet-image-bad-position = afbeelding overgeslagen: onjuiste x/y
import-qet-image-out-of-range = afbeelding overgeslagen: { $why }
import-qet-image-rotation-dropped = draaiing van een afbeelding weggelaten. Afbeeldingen kunnen niet worden gedraaid.
import-qet-collection-path-twice = collectiepad komt twee keer voor. De eerste definitie wordt gebruikt.
import-qet-definition-refused = elementdefinitie niet geïmporteerd: { $reason }
import-qet-symbol-map-bound = { $file }, regel { $line }: { $count } elementen gekoppeld aan “{ $key }”
import-qet-symbol-map-unused = { $file }, regel { $line }: de definitie in deze regel wordt door geen enkel element van deze set gebruikt
import-qet-per-folio-value-differs = waarde “{ $name }” van { $property_set } verschilt per folio ({ $distinct } verschillende waarden), per pagina bewaard: { $list }
import-qet-folio-kept-as-found = folio “{ $folio }” wordt al door een eerder schema gebruikt. De aanduiding is ongewijzigd bewaard.
import-qet-default-folio-label = { $count } folio's gebruiken het standaard foliolabel van QET `%id/%total` (afgedrukt { $example } …). ElektraWatt drukt het folionummer af.
import-qet-saved-file-path-dropped = projecteigenschap `savedfilepath` weggelaten (een lokaal bestandspad)
import-qet-top-level-not-imported = <{ $name }> ({ $count }) niet geïmporteerd
import-qet-xref-own-formulas = masters van soort “{ $kind }” hebben eigen kruisverwijzingsformules “{ $own_master }” en “{ $own_slave }”. Ze worden afgedrukt met “{ $master }” en “{ $slave }”, zoals bij de meeste soorten.
import-qet-xref-display-cross = masters van soort “{ $kind }” tonen hun contacten in QET als een kruis. Ze worden afgedrukt als een lijst van posities.
import-qet-xref-snap-bottom = de kruisverwijzing van masters van soort “{ $kind }” staat in QET onderaan de folio. Die wordt onder het label afgedrukt.
import-qet-xref-slave-position = bij slaves van masters van soort “{ $kind }” drukt QET de positie van de master naast het label af. Die wordt onder het label afgedrukt.
import-qet-xref-prefix-not-printed = masters van soort “{ $kind }”: het voorvoegsel “{ $text }” van het { $contact }-contact wordt niet afgedrukt
import-qet-xref-masters-format = masters tonen hun contacten in QET met “{ $master }”. Ze worden afgedrukt met het foliorapportformaat “{ $report }”.
import-qet-xref-folio-index = kruisverwijzingen gebruiken de foliovariabele `%f` van QET (“{ $value }”)
import-qet-element-bad-position = element overgeslagen: onjuiste x/y
import-qet-orientation-invalid = ongeldige richting “{ $value }”, 0 gebruikt
import-qet-segment-bad-length = segment weggelaten: onjuiste lengte
import-qet-collection-category-path-long = collectiecategorie overgeslagen: pad te lang
import-qet-collection-element-path-long = collectie-element overgeslagen: pad te lang
import-qet-collection-element-no-definition = collectie-element zonder definitie
import-qet-terminals-continue-strip = { $count } klemelementen zonder kop van de klemmenstrook op deze folio zijn toegevoegd aan klemmenstrook { $strip } van de vorige folio
import-qet-terminals-inferred-strip = { $count } klemelementen zonder kop van de klemmenstrook of labelvoorvoegsel zijn toegewezen aan klemmenstrook X?{ $folio }
import-qet-strip-segments = klemmenstrook in { $count } stukken getekend met één aanduiding. Ze zijn samengevoegd tot één klemmenstrook.
import-qet-terminals-numbered-by-sequence = { $count } klemmen van deze klemmenstrook hadden geen bruikbare aanduiding en zijn na de andere genummerd
import-qet-table-own-query = een tabel met een eigen query wordt niet geïmporteerd
import-qet-tables-as-report-blocks = de tabellen van QET worden geïmporteerd als rapportblokken met de kolommen en de tabelstijl van ElektraWatt
import-qet-table-no-position = een tabel zonder bruikbare plaats en maat wordt niet geïmporteerd
import-qet-table-continues = deze tabel is een vervolg van de tabel op folio { $folio }. Alleen de tabel op die folio wordt getekend.
import-qet-table-orphan = een vervolgtabel zonder eerste tabel in het project wordt niet geïmporteerd
import-qet-border-defaults = een rand heeft een aantal of maat van kolommen of rijen dat niet wordt ondersteund. De standaard van QET wordt gebruikt: 17 kolommen van 60 px en 8 rijen van 80 px.
import-qet-title-block-below = een titelblok dat QET rechts van de rand tekent, wordt eronder getekend
import-qet-title-block-template-missing = het titelbloksjabloon “{ $name }” zit niet in het project. Het standaardtitelblok van QET wordt getekend.
import-qet-border-headers-shown = een rand die alleen zijn kolomkop of alleen zijn rijkop verbergt, toont beide
import-qet-title-block-path-variable = de titelblokvariabele “%{ $name }” verwijst naar een lokaal bestandspad en wordt niet afgedrukt
import-qet-title-block-grid-bad = het raster van titelbloksjabloon “{ $template }” kan niet worden gelezen. Het standaardtitelblok van QET wordt niet als vervanging getekend.
import-qet-title-block-cell-outside = een cel buiten het raster van titelbloksjabloon “{ $template }” wordt niet getekend
import-qet-logo-not-imported = het titelbloklogo “{ $logo }” is niet geïmporteerd ({ $logo_reason }). De cel blijft leeg.
import-qet-element-dropped = element weggelaten: { $drop_reason }
import-qet-folio-report-names-differ = namen van een foliorapportpaar verschillen: bron “{ $source }”, doel “{ $target }”. Het paar heet “{ $pair }”.
import-qet-folio-report-shares-name = foliorapport “{ $name }” is in QET niet aan een ander rapport gekoppeld maar heeft dezelfde naam als andere rapporten. Het is hernoemd naar “{ $named }” en blijft ongekoppeld.
import-qet-ip-name-explicit-pairs = naam “{ $name }” van een onderbrekingspunt heeft { $count } expliciete QET-paren. De ketenvolgorde is ingesteld (sort 2i, 2i + 1) en de paren in het project gebruiken de ketenmodus.
import-qet-folio-report-terminals = foliorapport met { $count } klemmen. Alleen de eerste wordt gebruikt als aansluitpunt van het onderbrekingspunt.
import-qet-folio-report-names-synthesised = { $count } foliorapportnamen aangemaakt als IP-{ $folio }-<n> (geen label of tekst aan een van beide uiteinden)
import-qet-conductor-dropped = draad weggelaten: uiteinde { $which }: { $end_reason }
import-qet-conductor-same-cp = draad weggelaten: beide uiteinden zitten op hetzelfde aansluitpunt
import-qet-conductor-end-repeated = uiteinde { $which } van de draad: de element-UUID komt op deze folio meer dan één keer voor. Het uiteinde is met de eerste kopie verbonden.
import-qet-wire-number-kept = draadnummer “{ $value }” bewaard als tekst
import-qet-conductor-field-kept = draad-{ $name } bewaard als tekst bij { $count } draden ({ $distinct } verschillende waarden) en niet overgebracht naar draadeigenschappen
import-qet-junction-star = aftakkingsbedrading als ster aangenomen bij een QET-aftakkingselement
import-qet-wire-unrouted = draad heeft geen route: { $route_reason }
import-qet-wire-stored-path-not-kept = bewaard pad niet overgenomen ({ $route_reason }). Het automatische pad van QET wordt gebruikt.
import-qet-collection-too-deep = { $path }: niet omgezet: meer dan { $depth } mappen diep
import-qet-collection-too-large = { $path }: niet omgezet: groter dan { $limit }
import-qet-collection-not-utf8 = { $path }: niet omgezet: geen UTF-8-tekst
import-qet-collection-not-converted = { $path }: niet omgezet: { $reason }
import-qet-collection-element-twice = { $path }: hetzelfde element als in een eerder bestand, één keer bewaard

## EPLAN

import-eplan-terms-notice-shown = de voorwaardenmelding van de EPLAN Data Portal is voor deze EDZ-import getoond
import-eplan-fndef-not-mapped = de functiedefinitie “{ $definition }” van artikel “{ $part }” staat niet in de functiedefinitietabel. De aansluitingen zijn algemeen.
import-eplan-plc-part-box = artikel “{ $part }” is een PLC-artikel. Het wordt geïmporteerd als apparaatkader met zijn aansluitingen, zonder kanalen en adressen.
import-eplan-pins-not-known = artikel “{ $part }” is geïmporteerd als apparaatkader. Het bestand geeft niet aan wat de aansluitingen { $pins } voeren. Vul dat in Artikelen in, onder Potentiaal.
import-eplan-valve-coils-kept = ventielartikel “{ $part }” heeft { $coils ->
        [one] 1 spoel
       *[other] { $coils } spoelen
    } en { $pilots ->
        [one] 1 stuurpoort
       *[other] { $pilots } stuurpoorten
    }. Er is niet precies één ventielfunctie met dit aantal wegen die hierbij past. De functie van de rij is behouden, met magneetspoelen voor de aanwezige spoelen. Kies de ventielfunctie in Artikelen, of vul die in een eigen rij in.
import-eplan-macro-read = de delen en poorten van artikel “{ $part }” zijn gelezen uit de schemamacro “{ $macro_file }”. Het artikelbestand heeft geen functiesjabloon.
import-eplan-macro-read-not-fluid = de delen en poorten van artikel “{ $part }” zijn gelezen uit de eerste variant van de schemamacro “{ $macro_file }”, die geen fluïdvariant heeft. Controleer ze in Artikelen.
import-eplan-macro-absent = de schemamacro “{ $macro_file }” van artikel “{ $part }” zit niet in het bestand. Het artikel is geïmporteerd zonder delen. Kies in Artikelen de functie.
import-eplan-macro-unreadable = de schemamacro “{ $macro_file }” van artikel “{ $part }” kan niet worden gelezen. Het artikel is geïmporteerd zonder delen. Kies in Artikelen de functie.
import-eplan-sensor-mark-only = sensorartikel “{ $part }” is geïmporteerd als cilindersensormarkering, alleen ingestoken. Het bestand geeft niet aan welk elektrisch deel bij de draden { $pins } hoort (PNP of NPN, maakcontact of verbreekcontact). Kies het elektrische deel in Artikelen. De draden worden er dan op naam aan toegewezen.
import-eplan-left-as-made = artikel “{ $part }” behoudt de gegevens uit Artikelen waar het bestand afwijkt: { $line }
import-part-piece-comes-in = Deel { $piece } wordt toegevoegd
import-part-piece-has-pins = Deel { $piece } heeft nu de aansluitingen { $pins }
import-part-piece-goes = Deel { $piece } wordt verwijderd. Het staat niet meer in het bestand.
import-part-typed-pin-goes = Aansluiting { $pin } wordt verwijderd, met de gegevens die ervoor zijn ingevuld ({ $fields })
import-part-pin-waits = Aansluiting { $pin } wordt toegevoegd maar is niet aan een deel toegewezen. Wijs de aansluiting in Artikelen aan een deel toe, of verwijder die.
import-part-piece-named = De aansluitingen van { $piece } krijgen hun namen uit het bestand: { $pins }
import-part-pins-described = Aansluitingen { $pins } krijgen hun omschrijving uit het bestand
import-part-piece-read-as = Deel { $piece } blijft zoals het in Artikelen is gemaakt. In het bestand is het { $theirs }. Kies dat bij Functie om het over te nemen.
import-part-piece-read-pins = Deel { $piece } blijft zoals het in Artikelen is gemaakt. In het bestand heten de aansluitingen { $pins }.
import-part-piece-not-known = Deel { $piece } blijft zoals het in Artikelen is gemaakt. Het bestand geeft niet aan wat het is en vermeldt de aansluitingen { $pins }.
import-part-kind-stays = Het artikel blijft onder { $kind }, omdat de delen ervan in Artikelen zijn gemaakt. In het bestand staat het onder { $theirs }.
import-part-piece-not-taken = Deel { $theirs } uit het bestand wordt niet overgenomen. De aansluitingen { $pins } zitten in deel { $piece }, dat blijft zoals het in Artikelen is gemaakt.
import-part-piece-stays-out = Deel { $theirs } uit het bestand wordt niet toegevoegd. Het is in Artikelen uit dit artikel verwijderd. Voeg het daar toe om het terug te krijgen.
import-part-pin-stays-out = Aansluiting { $pin } uit het bestand wordt niet toegevoegd. Die is in Artikelen uit dit artikel verwijderd. Voeg de aansluiting daar toe om die terug te krijgen.
import-part-piece-in-use = Deel { $piece } blijft in dit project ongewijzigd. { $device } heeft { $what } aan aansluiting { $pin }. Maak dat eerst los om de wijziging over te nemen.
import-part-pin-in-use = Aansluiting { $pin } blijft in dit project. { $device } heeft { $what } aan deze aansluiting. Maak dat eerst los om de wijziging over te nemen.
import-part-document-stays-out = { $file } uit het bestand wordt niet toegevoegd. Het is in Artikelen uit dit artikel verwijderd. Voeg het daar toe om het terug te krijgen.
import-part-document-replaced = { $file } is gewijzigd en vervangt het bestand dat het artikel had.
import-eplan-edz-is-zip = de EDZ is een ZIP-archief, geen 7-Zip-archief
import-eplan-edz-models-ignored =
    { $count ->
        [one] 1 3D-modelbestand (.e3d) genegeerd. Het STEP-model van het artikel wordt gebruikt
       *[other] { $count } 3D-modelbestanden (.e3d) genegeerd. Het STEP-model van het artikel wordt gebruikt
    }.
import-eplan-edz-members-ignored =
    { $count ->
        [one] 1 ander bestand in de EDZ wordt niet gelezen
       *[other] { $count } andere bestanden in de EDZ worden niet gelezen
    }
import-eplan-edz-not-read = niet gelezen uit de EDZ: { $list }
import-eplan-file-holds =
    { $count ->
        [one] { $file } bevat 1 artikel
       *[other] { $file } bevat { $count } artikelen
    }
import-eplan-part-documents =
    { $count ->
        [one] artikel “{ $part }” brengt 1 document mee
       *[other] artikel “{ $part }” brengt { $count } documenten mee
    }
import-eplan-document-unnamed = { $file } is weggelaten. Geen artikel in de EDZ noemt het.
import-eplan-document-too-large = { $file } is weggelaten. Het is { $size } groot. Een document mag hoogstens { $limit } groot zijn.
import-eplan-documents-not-in-project =
    { $count ->
        [one] 1 document uit het bestand wordt niet aan de kopie in dit project toegevoegd. Importeer het bestand in een bibliotheek om het te behouden.
       *[other] { $count } documenten uit het bestand worden niet aan de kopie in dit project toegevoegd. Importeer het bestand in een bibliotheek om ze te behouden.
    }
import-eplan-length-unit-converted = lengten in “{ $file_unit }” worden omgerekend naar nanometers
import-eplan-part-pins-limit = artikel “{ $part }” heeft meer aansluitingen dan is toegestaan voor één artikel of één bestand. { $skipped } aansluitingen zijn weggelaten.
import-eplan-part-ident-not-valid = het { $ident } “{ $value }” van artikel “{ $part }” is geen geldige identificatie en is weggelaten
import-eplan-part-description-language = “{ $value }” in de omschrijving van artikel “{ $part }” bestaat niet uit een taal en een tekst en is weggelaten
import-eplan-part-length-bad = de { $dimension } “{ $value }” van artikel “{ $part }” is geen lengte en is weggelaten
import-eplan-tube-colour = de kleur “{ $value }” van de slang “{ $part }” is geen kleurcode van ElektraWatt. Kies een kleur bij het artikel.
import-eplan-part-free-property-name = de vrije eigenschap “{ $name }” van artikel “{ $part }” heeft geen bruikbare naam en is weggelaten
import-eplan-part-free-property-twice = de vrije eigenschap “{ $name }” van artikel “{ $part }” komt twee keer voor. De laatste waarde is bewaard.
import-eplan-part-variants = artikel “{ $part }” heeft { $count } varianten. De aansluitingen zijn uit de eerste gelezen, de andere zijn als tekst bewaard onder `eplan.variants`.
import-eplan-part-drilling = artikel “{ $part }” heeft { $count } boorposities. Die kunnen nog niet worden geïmporteerd.
import-eplan-part-picture = de afbeelding van artikel “{ $part }” is niet geïmporteerd. Het bestand bevat geen PNG- of JPEG-bestand met de naam die het artikel noemt.
import-eplan-level-not-number = de etage “{ $level }” van “{ $end }” is geen getal. Etage 1 wordt gebruikt.
import-eplan-report-column-missing = de kolom “{ $header }” ({ $report_member }) staat niet in de tabel. De waarden worden niet geïmporteerd.
import-eplan-report-column-unmapped = de kolom “{ $header }” is niet gekoppeld. De waarden worden niet geïmporteerd.
import-eplan-not-designation = “{ $value }” is geen aanduiding, rij overgeslagen
import-eplan-listed-twice = “{ $value }” staat dubbel in de lijst, één keer bewaard
import-eplan-not-strip-and-terminal = “{ $value }” is geen klemmenstrook met klem, rij overgeslagen
import-eplan-places-in-properties =
    { $count ->
        [one] 1 aanduiding begint met een plaats (“=” of “+”). Het kenmerk is zonder die plaats. U ziet de plaats in Eigenschappen.
       *[other] { $count } aanduidingen beginnen met een plaats (“=” of “+”). De kenmerken zijn zonder die plaats. U ziet de plaats in Eigenschappen.
    }
import-eplan-pen-terminal = “{ $terminal }” komt binnen als gewone klem. Geef de potentiaal ervan het type PEN.
import-eplan-level-folded = “{ $terminal }” etage { $level } samengevoegd tot één etageklem
import-eplan-multi-level-terminal = “{ $terminal }” is één etageklem met de etages { $levels }
import-eplan-connection-end-not-terminal = “{ $from }” naar “{ $to }”: één uiteinde is geen klem in deze lijst (voor aansluitpunten van een apparaat is het artikel nodig). De verbinding is weggelaten.
import-eplan-connection-to-itself = “{ $value }” is met zichzelf verbonden, verbinding weggelaten
import-eplan-connection-sides-assumed = de kanten van de klemmen staan niet in de lijst. Elke verbinding gebruikt de eerste kant van de eerste klem en de tweede kant van de andere klem.
import-eplan-findings-capped = { $count } verdere bevindingen niet vermeld (hoogstens { $limit } per bestand)

## Een tabelbestand, zoals elke import ervan het meldt

import-table-rows-above =
    { $count ->
        [one] 1 rij boven de kolomnamen is niet gelezen.
       *[other] { $count } rijen boven de kolomnamen zijn niet gelezen.
    }
import-table-error-cell = Rij { $row }, kolom “{ $column }”: de cel bevat de fout { $error } en is niet gelezen.

## Artikelen uit een tabel

import-catalog-maker-aliased = fabrikant “{ $maker }” gekoppeld aan { $name } ({ $key }) via zijn aliassen
import-catalog-maker-new = fabrikant “{ $name }” staat niet in de hoofdlijst. Die is toegevoegd als nieuwe fabrikant “{ $key }”. Controleer deze vermelding.
import-catalog-map-column-missing = de gekoppelde kolom “{ $header }” ({ $member }) staat niet in de tabel
import-catalog-column-unmapped = de kolom “{ $header }” is niet gekoppeld. De waarden worden niet geïmporteerd.
import-catalog-rows-beyond-header = { $count } rijen hebben waarden voorbij de laatste kop. Deze waarden worden niet geïmporteerd.
import-catalog-part-number-split = het artikelnummer “{ $number }” bevat { $count } artikelen. Ze zijn geïmporteerd als de kandidaten { $candidates }. Controleer ze.
import-catalog-row-repeats = rij overgeslagen: zelfde fabrikant en artikelnummer als regel { $line }
import-catalog-cell-no-field = de kolom “{ $column }” ({ $member }): “{ $value }” is niet geïmporteerd, omdat artikelen van deze soort dit veld niet hebben
import-catalog-cell-same-field = de kolom “{ $column }” ({ $member }): “{ $value }” is niet geïmporteerd, omdat de kolom “{ $other }” hetzelfde veld vult
import-catalog-cell-tick-by-metre = de kolom “{ $column }”: “{ $value }” is niet geïmporteerd, omdat de kabel volgens de kolom “{ $other }” per meter wordt verkocht
# A refused row in a report: the reason below in its frame; the window names the row its own way.
import-refusal-row = rij geweigerd: { $why }
import-catalog-reject-no-part-number = geen artikelnummer
import-catalog-reject-no-manufacturer = geen fabrikant
import-catalog-reject-error-cell = kolom “{ $column }”: de cel bevat de fout { $error }
import-catalog-reject-maker-ambiguous = de fabrikant “{ $maker }” is dubbelzinnig. Die komt overeen met { $keys }.
import-catalog-reject-maker-no-letters = de fabrikant “{ $maker }” heeft geen letters of cijfers
import-catalog-reject-number-no-letters = het artikelnummer “{ $number }” heeft geen letters of cijfers
import-catalog-reject-repeats = zelfde fabrikant en artikelnummer als regel { $line }, met andere inhoud
import-catalog-reject-field-refused = kolom “{ $column }”: de waarde is ongeldig
import-catalog-reject-like-unknown = het artikel “{ $part }” in de kolom Gebaseerd op is niet bekend
import-catalog-reject-like-several = meerdere fabrikanten hebben het artikelnummer “{ $part }” uit de kolom Gebaseerd op: { $makers }
import-catalog-reject-not-his = “{ $number }” hoort niet bij uw eigen artikelen
import-catalog-reject-same-as-readable = is gelijk aan een artikel dat al beschikbaar is
import-catalog-reject-no-next-version = de bewaarde versie “{ $version }” kan niet worden verhoogd
import-catalog-reject-kind-unknown = kolom “{ $column }”: onbekende soort “{ $kind }”
import-catalog-reject-unit-unknown = kolom “{ $column }”: onbekende besteleenheid “{ $order_unit }” (piece, m, set)
import-catalog-reject-gtin = kolom “{ $column }”: “{ $value }” is geen GTIN (8, 12, 13 of 14 cijfers)
import-catalog-reject-tech-unit = kolom “{ $column }”: “{ $value }”: “{ $symbol }” is geen eenheid van het formaat
import-catalog-reject-tech-value = kolom “{ $column }”: “{ $value }” is geen technische waarde: { $reason }
import-catalog-reject-two-readings = kolom “{ $column }”: “{ $value }” kan { DECIMAL($thousands) } of { DECIMAL($decimal) } betekenen. Typ wat u bedoelt.
import-catalog-reject-tech-number = kolom “{ $column }”: het getal in “{ $value }” is ongeldig: { $number_why }
import-catalog-reject-not-ident = kolom “{ $column }”: “{ $value }” is geen identificatie: { $ident_why }
import-catalog-reject-number-not-ident = het artikelnummer “{ $number }” is geen identificatie: { $ident_why }
import-catalog-reject-maker-not-ident = de fabrikant “{ $maker }” kan niet worden vastgelegd: { $ident_why }
import-catalog-reject-maker-unrecordable = de fabrikant “{ $maker }” kan niet worden vastgelegd: { $reason }
import-catalog-reject-value-unparsed = een waarde kan niet worden gelezen: { $reason }

## DXF en DWG

import-dxf-unit-chosen = De tekening heeft geen eenheid. Die is gelezen in { $unit }, zoals gekozen.
import-dxf-item-not-number = Een item heeft een coördinaat die geen getal is en is niet geïmporteerd.
import-dxf-item-out-of-range = Een item ligt buiten het coördinatenbereik van een pagina en is niet geïmporteerd.
import-dxf-spline-too-large = Een item is niet geïmporteerd: de spline heeft meer dan { $limit } stuurpunten.
import-dxf-block-too-deep = Een item is niet geïmporteerd: het blok { $block } is dieper genest dan { $limit } niveaus.
import-dxf-layer-hidden =
    { $count ->
        [one] 1 item op de laag { $layer }, die uit of bevroren is, is niet geïmporteerd.
       *[other] { $count } items op de laag { $layer }, die uit of bevroren is, zijn niet geïmporteerd.
    }
import-dxf-shx-substituted = Teksten in het SHX-lettertype { $font } worden in { $family } getekend. De tekstbreedtes kunnen verschillen.
import-dxf-entities-unsupported =
    { $count ->
        [one] 1 object van het type { $entity } is niet geïmporteerd.
       *[other] { $count } objecten van het type { $entity } zijn niet geïmporteerd.
    }
import-dxf-external-file = Het externe bestand { $name } is niet geopend. In plaats daarvan is een kader getekend.
import-dxf-hatch-pattern =
    { $count ->
        [one] 1 arcering met het patroon { $pattern } is teruggebracht tot de omtrek.
       *[other] { $count } arceringen met het patroon { $pattern } zijn teruggebracht tot hun omtrek.
    }
import-dxf-dwg-converted = { $name } is voor de import door de ODA File Converter naar DXF omgezet.
import-dxf-block-no-pins = Het blok { $block } heeft geen aansluitpunten. Plaats ze met het aansluitpuntgereedschap.
import-dxf-pins-snapped = Aansluitpunten van het blok { $block } zijn tot { DECIMAL($moved) } mm op het verbindingsraster verschoven.
import-dxf-pins-snapped-scalable = Aansluitpunten van het blok { $block } zijn tot { DECIMAL($moved) } mm op het verbindingsraster verschoven. De tekening schalen met { DECIMAL($factor) } zou hun onderlinge afstand op het raster leggen.

## De weigeringen van een heel bestand: `import-refused-<soort>`; de woorden eromheen: `import-refusal-<categorie>`

import-refusal-malformed-at = onjuiste invoer op regel { $line }: { $why }
import-refusal-malformed = onjuiste invoer: { $why }
import-refusal-unsupported = niet-ondersteunde invoer: { $why }
import-refusal-said = { $file }{ $row }{ $line }: { $why }
import-refusal-said-row = , rij “{ $row }”
import-refusal-said-line = , regel { $line }
import-refusal-unreadable = het bestand kan niet worden gelezen: { $why }
import-refusal-file = { $file } is niet gelezen, want { $why }
import-refusal-unopened = het kan niet worden geopend
import-refusal-alone = { $file } is niet gelezen. Importeer het apart

import-refused-limit = de invoer overschrijdt de grens voor { $limit_what }: { $limit }
import-refused-limit-of = de invoer overschrijdt de grens voor { $limit_what } van { $file }: { $limit }
import-refused-limit-cell = de invoer overschrijdt de grens voor de celgrootte op regel { $line }: { $limit }
import-refused-xml-reader = de XML kan niet worden gelezen: { $reason }
import-refused-doctype = een DOCTYPE wordt niet geaccepteerd
import-refused-not-utf8-at = geen UTF-8 vanaf byte { $byte }
import-refused-not-utf8 = het bestand is geen UTF-8
import-refused-parser-thread = de thread van de XML-lezer kan niet worden gestart: { $reason }
import-refused-unknown-entity = een onbekende entiteit “&{ $entity };”
import-refused-input-name-empty = de bestandsnaam is leeg
import-refused-input-name-path = geen bestandsnaam (bevat een padscheiding, ':' of NUL)
import-refused-qet-root-not-definition = het hoofdelement <{ $root }> is geen elementdefinitie <definition type="element">
import-refused-qet-root-not-project = het hoofdelement is <{ $root }>, niet <project>
import-refused-qet-fndef-duplicate-cps = de gemaakte functiedefinitie heeft dubbele aansluitpunten
import-refused-qet-symbol-duplicate-cps = het gemaakte symbool heeft dubbele aansluitpunten
import-refused-qet-map-cps-count = symbol-map.csv, regel { $line }: { $name } heeft { $terminals ->
        [one] 1 aansluiting
       *[other] { $terminals } aansluitingen
    }. De rij heeft { $count ->
        [one] 1 aansluitpunt
       *[other] { $count } aansluitpunten
    }.
import-refused-qet-map-cps-fewer = symbol-map.csv, regel { $line }: { $name } heeft { $terminals ->
        [one] 1 aansluiting
       *[other] { $terminals } aansluitingen
    }, maar “{ $key }” heeft { $count } aansluitpunten. Vermeld ze alle in `cps`.
import-refused-qet-map-cps-duplicate = symbol-map.csv, regel { $line }: een aansluitpunt van het symbool staat dubbel in de rij
import-refused-eplan-archive-method = het archief is versleuteld of gebruikt een compressiemethode die niet wordt ondersteund
import-refused-eplan-archive-entry-name = { $name_why }: “{ $name }”
import-refused-eplan-archive-entry-twice = het onderdeel “{ $name }” staat twee keer in het archief
import-refused-eplan-binary-part = een artikelbestand is geen XML-tekst
import-refused-eplan-archive-damaged = het archief is beschadigd
import-refused-eplan-no-part-data = de EDZ bevat geen *.part.xml-artikelgegevens
import-refused-eplan-unknown-unit = de lengte-eenheid “{ $unit }” is niet bekend (mm, cm, dm, m, um, in, ft)
import-refused-eplan-nested-part = regel { $line }: een artikel staat in een ander artikel. Geneste artikelen worden niet ondersteund.
import-refused-eplan-member-no-part = { $member } bevat geen artikel
import-refused-eplan-file-no-part = het bestand bevat geen artikel
import-refused-map-column-missing = de gekoppelde kolom “{ $header }” ({ $member }) staat niet in de tabel
import-refused-report-column-missing = de gekoppelde kolom “{ $header }” ({ $report_member }) staat niet in de tabel
import-refused-eplan-fndef-missing = de functiedefinitie “{ $key }” ontbreekt
import-refused-map-key-not-name = de sleutel van de koppeling is geen naam
import-refused-workbook-no-sheet = de werkmap heeft geen blad
import-refused-no-header-row = geen kopregel gevonden in de tabel
import-refused-dxf-no-unit = de tekening heeft geen eenheid. Kies er een.
import-refused-dxf-no-layout = de tekening heeft geen layout met de naam { $name }
import-refused-dxf-no-section = het bestand heeft geen DXF-sectie
import-refused-dxf-outline-range = een coördinaat van een omtrek ligt buiten het bereik van een artikel
import-refused-dxf-group-code-not-number = een groepscode is geen getal
import-refused-dxf-ends-after-group-code = het bestand eindigt na een groepscode
import-refused-dxf-unknown-group-code = onbekende groepscode { $code }
import-refused-dxf-value-not-number = de waarde van groepscode { $code } is geen getal
import-refused-dxf-value-not-integer = de waarde van groepscode { $code } is geen geheel getal
import-refused-dxf-binary-ends-in-value = het binaire bestand eindigt midden in een waarde
import-refused-dxf-binary-ends-in-string = het binaire bestand eindigt midden in een tekenreeks
import-refused-tables-lineage-only = de CSV-opstart importeert alleen in zijn eigen vaste importherkomst
import-refused-tables-file-twice = tabelbestand { $file } twee keer opgegeven
import-refused-tables-no-project = project.csv met een projectrij is vereist
import-refused-tables-project-mismatch = EW-IMP-002: de import is voor project { $context }, maar de sleutel “{ $key }” in project.csv hoort bij project { $project }. De CSV-import maakt een eigen project.
import-refused-tables-project-unusable = de projectrij van project.csv is onbruikbaar (zie het rapport)
import-refused-header-row-empty = de kopregel is leeg
import-refused-table-not-utf8 = de tabel is geen UTF-8-tekst
import-refused-quote-not-closed = een veld tussen aanhalingstekens is niet gesloten
import-refused-text-after-quote = tekst na een sluitend aanhalingsteken: “{ $text }”
import-refused-column-twice = de kolom “{ $header }” komt meer dan eens voor
import-refused-map-member-needs-fields = de kolom voor { $member } kan alleen in het venster worden geïmporteerd, bij Artikelen
import-refused-workbook-no-sheet-named = de werkmap heeft geen blad met de naam “{ $name }”
import-refused-zip-no-central-directory = geen leesbare XLSX-werkmap: geen centrale ZIP-map
import-refused-zip-broken-central-directory = geen leesbare XLSX-werkmap: een beschadigde centrale ZIP-map
import-refused-zip64 = een ZIP64-werkmap
import-refused-zip-encrypted = een versleutelde werkmap
import-refused-zip-entry-name = geen leesbare XLSX-werkmap: { $name_why }: “{ $name }”
import-refused-zip-entry-twice = geen leesbare XLSX-werkmap: het onderdeel { $name } staat twee keer in de lijst
import-refused-zip-entry-broken = geen leesbare XLSX-werkmap: het onderdeel { $name } is beschadigd
import-refused-zip-entry-inflate = geen leesbare XLSX-werkmap: het onderdeel { $name } kan niet worden uitgepakt
import-refused-zip-compression = compressiemethode { $method } van { $name }
import-refused-zip-entry-size = geen leesbare XLSX-werkmap: het onderdeel { $name } is uitgepakt { $actual } bytes, maar volgens de inhoudsopgave { $stated }
import-refused-zip-entry-not-utf8 = geen leesbare XLSX-werkmap: { $name } is geen UTF-8
import-refused-xlsx-doctype = geen leesbare XLSX-werkmap: een deel bevat een DOCTYPE, en DTD's worden niet geaccepteerd
import-refused-xlsx-target-leaves = geen leesbare XLSX-werkmap: het doel { $target } ligt buiten het archief
import-refused-xlsx-shared-index = geen leesbare XLSX-werkmap: ongeldige index van een gedeelde tekenreeks “{ $value }”
import-refused-xlsx-shared-missing = geen leesbare XLSX-werkmap: de gedeelde tekenreeks { $index } bestaat niet
import-refused-xlsx-no-workbook-part = geen leesbare XLSX-werkmap: geen werkmapdeel { $part }
import-refused-xlsx-sheet-relationship = geen leesbare XLSX-werkmap: de bladrelatie { $rid } ontbreekt
import-refused-xlsx-no-sheet-part = geen leesbare XLSX-werkmap: geen bladdeel { $path }
import-refused-xlsx-row-number = geen leesbare XLSX-werkmap: ongeldig rijnummer “{ $value }”
import-refused-xlsx-cell-reference = geen leesbare XLSX-werkmap: ongeldige celverwijzing “{ $value }”
import-refused-caex-root = het hoofdelement is “{ $root }”, niet `CAEXFile`. Dit is geen AutomationML-bestand.
import-refused-caex-version = het bestand is CAEX “{ $version }”. Alleen CAEX 2.15 en 3.0 worden ondersteund.
import-refused-caex-no-project = het bestand bevat geen AR APC-project (een element met de rol `AutomationProject`)
import-refused-caex-attribute-not-number = het attribuut “{ $name }” van “{ $element }” is “{ $value }”, geen geheel getal
import-refused-file-ends-in-element = het bestand eindigt midden in een element
import-refused-file-no-element = het bestand bevat geen element
import-refused-file-many-roots = het bestand bevat meer dan één hoofdelement

import-word-name_why-empty = de naam van het archiefonderdeel is leeg
import-word-name_why-parent-segment = de naam van het archiefonderdeel verwijst naar een plaats buiten het archief (“..”)
import-word-name_why-absolute = de naam van het archiefonderdeel is een absoluut pad
import-word-name_why-backslash = de naam van het archiefonderdeel bevat een backslash
import-word-name_why-colon = de naam van het archiefonderdeel bevat “:” (een pad met een stationsletter)
import-word-name_why-control = de naam van het archiefonderdeel bevat NUL of een stuurteken
import-word-name_why-empty-segment = de naam van het archiefonderdeel heeft een leeg deel of een deel “.”
import-word-name_why-too-long = de naam van het archiefonderdeel is te lang
import-word-name_why-directory = het archiefonderdeel is een map, maar er wordt een bestand verwacht
import-word-name_why-file-and-directory = de naam van het archiefonderdeel is zowel een bestand als de map van een ander onderdeel
import-word-name_why-windows-character = de naam van het archiefonderdeel bevat een teken dat Windows niet toestaat in een bestandsnaam
import-word-name_why-trailing-dot = een deel van de naam van het archiefonderdeel eindigt op een punt of een spatie
import-word-name_why-device-name = een deel van de naam van het archiefonderdeel is een apparaatnaam van Windows (zoals CON of NUL)

import-word-end_reason-terminal-id-not-of-element = het klem-ID hoort niet bij het element

# What a limit bounds, with its article: the frame reads “de grens voor het aantal rijen”.
import-word-limit_what-input-size = de invoergrootte
import-word-limit_what-xml-depth = de XML-diepte
import-word-limit_what-xml-node-count = het aantal XML-knooppunten
import-word-limit_what-xml-attribute-size = de grootte van een XML-attribuut
import-word-limit_what-xml-attributes-per-element = het aantal XML-attributen per element
import-word-limit_what-xml-attribute-count = het aantal XML-attributen
import-word-limit_what-xml-attribute-work = het aantal vergelijkingen van XML-attributen
import-word-limit_what-xml-text-node = de grootte van een XML-tekstknooppunt
import-word-limit_what-xml-markup-characters = het aantal XML-opmaaktekens
import-word-limit_what-terminals-per-definition = het aantal klemmen per elementdefinitie
import-word-limit_what-dxf-string-length = de lengte van een DXF-tekenreeks
import-word-limit_what-dxf-memory-budget = het geheugen voor een DXF-bestand
import-word-limit_what-dxf-line-length = de lengte van een DXF-regel
import-word-limit_what-dxf-block-expansion = de uitbreiding van DXF-blokken (vormen)
import-word-limit_what-table-files = het aantal tabelbestanden
import-word-limit_what-expanded-archive-size = de uitgepakte grootte van het archief
import-word-limit_what-archive-entry-count = het aantal onderdelen van het archief
import-word-limit_what-archive-entry-size = de grootte van een archiefonderdeel
import-word-limit_what-archive-entry-expansion-ratio = de uitpakverhouding van een archiefonderdeel
import-word-limit_what-unpacked-workbook-size = de uitgepakte grootte van de werkmap
import-word-limit_what-shared-string-count = het aantal gedeelde tekenreeksen
import-word-limit_what-shared-strings-size = de grootte van de gedeelde tekenreeksen
import-word-limit_what-shared-string-size = de grootte van een gedeelde tekenreeks
import-word-limit_what-cell-text-size = de grootte van de celtekst
import-word-limit_what-row-count = het aantal rijen
import-word-limit_what-column-count = het aantal kolommen
import-word-limit_what-cell-count = het aantal cellen
import-word-limit_what-cell-size = de celgrootte
import-word-limit_what-file-size = de bestandsgrootte
import-word-limit_what-unpacked-size = de uitgepakte grootte
import-word-limit_what-parts = het aantal artikelen
import-word-limit_what-input-file-count = het aantal invoerbestanden
import-word-limit_what-expanded-input-size = de uitgepakte grootte van de invoer
import-word-limit_what-archive-size = de archiefgrootte
import-word-limit_what-collection-size = de grootte van de collectie
import-word-limit_what-collection-files = het aantal bestanden van de collectie
import-word-limit_what-symbol-graphics = het aantal tekenelementen per symbool
import-word-limit_what-read-graphics = het aantal tekenelementen per import
import-word-limit_what-symbols = het aantal symbolen

import-refused-dwg-no-converter = DWG-bestanden worden gelezen met de ODA File Converter, die niet bij ElektraWatt is inbegrepen. Installeer die van de Open Design Alliance. Geef daarna het pad naar het programma op met --converter, of in het venster wanneer erom wordt gevraagd.
import-refused-dwg-failed = De ODA File Converter is mislukt: { $why }.
import-refused-dwg-exited = De ODA File Converter is mislukt met afsluitcode { $code }.
import-refused-dwg-timed-out = De ODA File Converter was niet klaar binnen { $seconds } seconden en is gestopt.
import-refused-dwg-no-output = De ODA File Converter heeft geen DXF-bestand voor de tekening gemaakt.
import-refused-dwg-no-work-folder = De tijdelijke map voor de DWG-omzetting kon niet worden gemaakt.
import-refused-dwg-output-too-large = Het DXF-bestand van de ODA File Converter is groter dan de importgrens van { $limit }.
import-refused-dwg-cancelled = De omzetting is geannuleerd.

import-refused-importer-panicked = De importfunctie is gestopt door een interne fout bij het lezen van { $file }. Er is niets geïmporteerd.
import-refused-import-contract = De import van { $file } is gestopt omdat { $breach }. Er is niets geïmporteerd.
import-word-breach-shared-identity = twee records dezelfde identiteit hebben
import-word-breach-identity-not-from-key = de identiteit van een record niet overeenkomt met de bronsleutel
import-word-breach-other-lineage = een record naar een andere import verwijst
import-word-breach-out-of-order = de records in de verkeerde volgorde staan

import-refused-pdf-unreadable = het bestand is geen leesbare PDF (beschadigd of versleuteld)
import-refused-pdf-too-many-pages = de PDF heeft { $pages } pagina's. Het maximum is { $max }.
import-refused-pdf-no-page = de PDF heeft geen pagina { $page }. Aantal pagina's: { $pages }.
import-word-property_set-title-block = het titelblok
import-word-property_set-folio-property = de folio-eigenschappen
import-refused-map-syntax = de koppeling kan niet worden gelezen: { $reason }
import-refused-map-unknown-member = “{ $member }” is geen veld van een artikel (manufacturer, part_number, type_designation, order_number, gtin, description[.<taal>], kind, unit, tech_data.<sleutel>, free_props.<sleutel>, like, of het pad van een veld)
import-refused-map-read-only-member = { $member } is geen enkelvoudige waarde in de gegevens van een artikel en kan niet aan een kolom worden gekoppeld
import-refused-map-bad-key = “{ $member }”: de sleutel is geen geldige naam
import-refused-map-bad-language = “description.{ $language }”: “{ $language }” is geen canonieke taalcode
import-refused-map-missing = de koppeling heeft een kolom nodig voor { $member }
import-refused-map-empty-header = { $member }: de kolomkop is leeg
import-refused-map-mixed-description = `description` en `description.<taal>` kunnen niet samen worden gekoppeld
import-word-ident_why-not-nfc = de tekst staat niet in Unicode-normalisatievorm C
import-word-ident_why-empty = de identificatie is leeg
import-word-ident_why-surrounding-whitespace = de identificatie heeft witruimte aan het begin of einde
import-word-ident_why-control-character = de identificatie bevat een stuurteken
import-word-ident_why-other = het is geen identificatie
import-word-number_why-malformed = het is geen correct geschreven decimaal getal
import-word-number_why-not-canonical = het staat niet in de canonieke vorm (hoogstens 3 decimalen, geen nullen aan het eind, geen '+', geen '-0', geen voorloopnullen)
import-word-number_why-out-of-range = het ligt buiten het bereik
import-word-number_why-other = het is geen geldig decimaal getal
import-word-colour_why-count = een kleur heeft een of twee codes
import-word-colour_why-company-code-is-iec = een bedrijfskleurcode mag geen IEC 60757-code zijn
import-word-colour_why-other = het is geen geldige kleur
import-word-image_why-unknown-format = geen SVG-, PNG- of JPEG-bestand
import-word-image_why-too-large = het bestand is groter dan is toegestaan voor een afbeelding
import-word-image_why-too-many-nodes = het SVG-bestand heeft te veel elementen
import-word-image_why-too-many-pixels = de afbeelding heeft meer pixels dan in een tekening kunnen worden getoond. Verklein de afbeelding in het bronbestand en voeg die opnieuw toe.
import-word-image_why-damaged = de kop van de afbeelding is beschadigd of afgekapt
import-word-image_why-not-base64 = de afbeelding is geen base64-tekst
import-word-image_why-unsafe-svg = het SVG-bestand bevat inhoud die niet is toegestaan
import-refused-source-key-bad = “{ $key }” is geen bronsleutel (1 tot 64 tekens: a-z, 0-9, `-`, `_`, `.`, maar geen `.` als eerste teken)
