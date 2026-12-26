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

import-word-end_reason-no-cp = de klem hoort bij geen aansluitpunt
import-word-end_reason-not-imported = het element is niet geïmporteerd
import-word-end_reason-terminal-not-found = klem niet gevonden
import-word-end_reason-terminal-not-specified = klem niet opgegeven
import-word-end_reason-element-not-found = element niet gevonden
import-word-end_reason-terminal-id-not-found = klem-ID niet gevonden
import-word-end_reason-nothing-named = geen element en geen klem-ID

import-word-drop_reason-builtin-fndef = de definitie verwijst naar een ingebouwde functiedefinitie
import-word-drop_reason-cable-or-fndef = de kabel of de functiedefinitie is niet geïmporteerd
import-word-drop_reason-master-or-fndef = de master of de functiedefinitie is niet geïmporteerd
import-word-drop_reason-ip-fndef = een foliorapport heeft het ingebouwde onderbrekingspunt `ew.fn.ip` nodig, dat er niet is
import-word-drop_reason-terminal-builtin-fndef = de klemdefinitie verwijst naar een ingebouwde functiedefinitie

import-word-logo_reason-no-logo = het sjabloon heeft zo'n logo niet
import-word-logo_reason-storage = een logo dat op een manier is bewaard die niet wordt gelezen
import-word-logo_reason-too-large = het bestand is groter dan de grens
import-word-logo_reason-refused = het bestand is geen afbeelding die wordt gelezen
import-word-logo_reason-no-size = de afbeelding heeft geen eigen afmeting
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

import-unknown = Een bevinding van een nieuwere versie van ElektraWatt die deze versie niet kan verwoorden.

## Tabellen van het `ew`-dialect

import-tables-column-unknown = onbekende kolom “{ $column }” genegeerd
import-tables-columns-missing = tabel geweigerd: verplichte kolom(men) ontbreken: { $columns }
import-tables-row-key-empty = { -dropped } lege sleutel
import-tables-row-key-duplicate = { -dropped } dubbele sleutel
import-tables-findings-capped = { $count } verdere bevindingen zijn niet vermeld (hoogstens { $limit } per import)
import-tables-file-not-csv = geen .csv-bestand; genegeerd
import-tables-table-unknown = onbekende tabel; genegeerd
import-tables-csv-bom = tabel geweigerd: het bestand begint met een byteordemarkering
import-tables-csv-not-utf8 = tabel geweigerd: regel { $line }: geen geldige UTF-8
import-tables-csv-empty = tabel geweigerd: het bestand heeft geen kopregel
import-tables-csv-empty-column-name = tabel geweigerd: kolom { $column } heeft een lege naam
import-tables-csv-duplicate-column = tabel geweigerd: kolomnaam “{ $name }” komt dubbel voor
import-tables-csv-empty-line = tabel geweigerd: regel { $line }: lege regel
import-tables-csv-stray-quote = tabel geweigerd: regel { $line }, kolom { $column }: een aanhalingsteken op een verkeerde plaats
import-tables-csv-stray-cr = tabel geweigerd: regel { $line }, kolom { $column }: een wagenterugloop op een verkeerde plaats
import-tables-csv-unterminated-quote = tabel geweigerd: regel { $line }, kolom { $column }: een veld tussen aanhalingstekens wordt niet gesloten
import-tables-csv-ragged-row = tabel geweigerd: regel { $line }: { $expected } velden verwacht, { $found } gevonden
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
import-tables-cell-colour-invalid = { -dropped } kolom “{ $column }”: “{ $value }” is geen kleurcode: { $colour_why }
import-tables-colour-foreign = kolom “{ $column }”: “{ $alias }” bewaard als vreemde kleurcode (IEC 60757: { $code })
import-tables-colour-foreign-many = kolom “{ $column }”: { $pairs } bewaard als vreemde kleurcodes (IEC 60757)
import-tables-colour-foreign-refused = { -dropped } kolom “{ $column }”: “{ $alias }” is een vreemde kleurcode (IEC 60757: { $code }); een strenge import bewaart geen vreemde code (EW-CORE-031)
import-tables-colour-foreign-many-refused = { -dropped } kolom “{ $column }”: { $pairs } zijn vreemde kleurcodes (IEC 60757); een strenge import bewaart geen vreemde code (EW-CORE-031)
import-tables-fix-use-colours = gebruik { $codes }
import-tables-unknown = { -dropped } { $what } “{ $value }” is onbekend
import-tables-unknown-in = { -dropped } { $what } “{ $value }” in kolom “{ $column }” is onbekend
import-tables-parent-cycle = { -dropped } de keten van bovenliggende items loopt rond ({ $rows })
import-tables-parent-dropped = { -dropped } het bovenliggende item “{ $parent }” is overgeslagen
import-tables-not-interruption-point = { -dropped } “{ $value }” is geen onderbrekingspunt
import-tables-interruption-point-no-cp = { -dropped } “{ $value }” heeft geen aansluitpunt
import-tables-not-endpoint = { -dropped } “{ $value }” is geen eindpunt (`<apparaat>:<aansluitpunt>`, `ip:<punt>` of `@<aftakking>`)
import-tables-terminal-cp-needs-selector = { -dropped } “{ $value }”: het aansluitpunt van een klem heeft een kiezer nodig (`/a`, `/s1`, `/field` …)
import-tables-occurrence-bad = { -dropped } “{ $value }”: onjuist volgnummer
import-tables-occurrence-from-one = { -dropped } “{ $value }”: volgnummers tellen vanaf 1
import-tables-device-no-cp = { -dropped } apparaat “{ $device }” heeft geen aansluitpunt “{ $designation }”{ $count ->
        [0] { "" }
       *[other] ; het heeft { $points }
    }
import-tables-endpoint-ambiguous = { -dropped } “{ $value }” is dubbelzinnig ({ $count } aansluitpunten “{ $designation }”; voeg `#<n>` toe)
import-tables-occurrence-of = { -dropped } “{ $value }”: volgnummer { $index } van { $count }
import-tables-terminal-no-cp = { -dropped } klem “{ $terminal }” heeft geen aansluitpunt “/{ $selector }”
import-tables-terminal-cp-ambiguous = { -dropped } klem “{ $terminal }”: “/{ $selector }” is dubbelzinnig ({ $count } aansluitpunten)
import-tables-frame-row-range = { -dropped } cel “{ $cell }”: de rij moet A–H zijn
import-tables-frame-column-range = { -dropped } cel “{ $cell }”: de kolom moet 0–16 zijn
import-tables-place-off-grid = { -dropped } plaats buiten het paginaraster (plaatsen worden nooit uitgelijnd)
import-tables-place-unreachable = { -dropped } geen rasterplaats legt het ankerpunt van het symbool precies op deze celplaats (anker op een halve rasterstap)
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
import-tables-route-end-not-drawn = { -dropped } kolom `route`: “{ $value }” is geen aansluitpunt dat een symbool of een black box tekent, en geen aftakking, op de pagina van de verbinding
import-tables-route-corner-out-of-range = { -dropped } kolom `route`: een hoek ligt buiten het bereik
import-tables-route-end-off-grid = { -dropped } kolom `route`: het punt van een uiteinde ligt buiten het paginaraster (plaatsen worden nooit uitgelijnd)
import-tables-route-corner-off-grid = { -dropped } kolom `route`: een hoek ligt buiten het paginaraster (plaatsen worden nooit uitgelijnd)
import-tables-route-item-bad = { -dropped } kolom `route`: “{ $value }” is niet `<cel>` of `<cel> <dx> <dy>`
import-tables-route-px-bad = { -dropped } “{ $value }” is geen geheel aantal px
import-tables-junction-dropped = { -dropped } de aftakking “{ $value }” is overgeslagen
import-tables-sequence-unknown-connection = { -dropped } de volgorde noemt de onbekende verbinding “{ $value }”
import-tables-sequence-not-at-junction = { -dropped } verbinding “{ $connection }” eindigt niet bij aftakking “{ $junction }”
import-tables-sequence-listed-twice = { -dropped } verbinding “{ $connection }” staat dubbel in de lijst
import-tables-sequence-missing = { -dropped } verbinding “{ $connection }” eindigt bij aftakking “{ $junction }” maar ontbreekt in zijn volgorde
import-tables-scheme-invalid = { -dropped } kolom `scheme`: “{ $value }” is niet default, child of named:<naam>
import-tables-strip-group-bad = { -dropped } kolom `strip_groups`: “{ $value }” is niet <van>-<tot>:<opschrift>
import-tables-cable-length-bad = { -dropped } kolom `cable_length`: “{ $value }” is niet missing, from_part of een lengte in mm
import-tables-strip-and-cable = { -dropped } een apparaat is een klemmenstrook of een kabel, niet allebei
import-tables-key-must-be = { -dropped } de sleutel moet “{ $key }” zijn
import-tables-not-strip = { -dropped } “{ $value }” is geen klemmenstrook
import-tables-template-origin =
    { -dropped } kolom `part`: het apparaat heeft geen artikel “{ $part }” waarvan sjabloon { $template } als eerste functiedefinitie “{ $fndef }” met rol { $role } noemt (regel van de sjabloonherkomst)
import-tables-interruption-point-has-no-device = { -dropped } een onderbrekingspunt heeft geen apparaat
import-tables-device-empty = { -dropped } kolom `device` is leeg (alleen onderbrekingspunten hebben geen apparaat)
import-tables-cp-alias-bad = { -dropped } kolom `cp_aliases`: “{ $value }” is niet <aanduiding>=<alias>
import-tables-cp-alias-no-single-cp = { -dropped } kolom `cp_aliases`: “{ $value }” noemt niet precies één aansluitpunt
import-tables-main-function-repeats = { -dropped } apparaat “{ $device }” heeft al een hoofdfunctie
import-tables-cp-alias-repeats = { -dropped } twee aliassen voor één aansluitpunt
import-tables-no-main-function = { -dropped } apparaat “{ $device }” heeft geen hoofdfunctie
import-tables-slot-pos-bad = { -dropped } kolom `slot_pos`: “{ $value }” is niet `<plaats> <x> <y>`
import-tables-orient-bad = { -dropped } kolom `orient`: “{ $value }” is geen letter A tot H
import-tables-interruption-point-drawn-alone = { -dropped } een onderbrekingspunt wordt alleen getekend
import-tables-functions-of-different-devices = { -dropped } de functies horen bij verschillende apparaten
import-tables-interruption-point-drawn-twice = { -dropped } onderbrekingspunt “{ $value }” heeft al een weergave
import-tables-interruption-point-wrong-arrow =
    { -dropped } een { $direction }-onderbrekingspunt wordt getekend met de { $arrow } pijl; symbool “{ $symbol }” hoort bij de andere richting
import-tables-symbol-no-arrangement = { -dropped } symbool “{ $symbol }” heeft geen opstelling “{ $arrangement }”
import-tables-symbol-no-text-slot = { -dropped } symbool “{ $symbol }” heeft geen tekstplaats { $slot }
import-tables-slot-moved-twice = { -dropped } kolom `slot_pos` verplaatst tekstplaats { $slot } twee keer
import-tables-black-box-off-grid = { -dropped } de vorm van de black box ligt buiten het paginaraster
import-tables-interruption-point-undrawn = { -dropped } onderbrekingspunt zonder weergave
import-tables-order-code-repeats = { -dropped } “{ $assembly }” heeft al een bestelcode met n = { $n }
import-tables-covers-listed-twice = { -dropped } kolom `covers`: “{ $key }” staat dubbel in de lijst
import-tables-covers-not-descendant = { -dropped } kolom `covers`: “{ $key }” is niet “{ $assembly }” en valt er niet onder
import-tables-rate-zero = { -dropped } kolom `rate`: een datasnelheid van 0 bit/s
import-tables-address-invalid = { -dropped } kolom `address`: “{ $value }” is niet tbd, not_applicable of een PROFIBUS-stationsadres van een profibus_dp-poort
import-tables-function-dropped = { -dropped } de functie “{ $value }” is overgeslagen
import-tables-path-rail-points = { -dropped } kolom `path`: een rail is twee punten, niet { $count }
import-tables-path-duct-points = { -dropped } kolom `path`: een kabelgoot is minstens twee punten, niet { $count }
import-tables-path-no-length = { -dropped } kolom `path`: segment { $index } heeft geen lengte
import-tables-path-slanted = { -dropped } kolom `path`: segment { $index } loopt niet horizontaal of verticaal
import-tables-location-has-space = { -dropped } de locatie heeft al layoutruimte “{ $first }”; een locatie heeft één layoutruimte
import-tables-plate-frame-one-point = { -dropped } kolom `plate_frame`: één punt `u v`
import-tables-space-has-enclosure = { -dropped } de layoutruimte heeft al kast “{ $first }”; een layoutruimte heeft één kast
import-tables-rail-profile-bad = { -dropped } kolom `profile`: het profiel van een rail is ts35x7_5, ts35x15, ts32 of ts15
import-tables-duct-size-bad = { -dropped } kolommen `width` en `height`: de maat van een kabelgoot is twee lengten groter dan 0
import-tables-rail-position-negative = { -dropped } kolom `s`: een plaats op een rail is niet negatief
import-tables-device-not-using-part = { -dropped } apparaat “{ $device }” gebruikt artikel “{ $part }” niet
import-tables-carrier-is-duct = { -dropped } drager “{ $carrier }” is een kabelgoot; een kabelgoot draagt geen plaatsingen
import-tables-device-already-placed = { -dropped } apparaat “{ $device }” is met dit artikel al geplaatst door “{ $first }”
import-tables-clamp-bad = { -dropped } kolom “{ $column }”: “{ $value }” is geen klem (a–z, s<n>, rail)
import-tables-pattern-index-repeats = { -dropped } patroonindex { $index } komt dubbel voor
import-tables-template-cps-empty = { -dropped } kolom `cps` is leeg (een sjabloonfunctie noemt de indexen van haar patroon)
import-tables-template-cp-not-in-pattern = { -dropped } kolom `cps`: “{ $value }” is geen index van het aansluitpatroon van het artikel
import-tables-pattern-indexes-repeat = { -dropped } de indexen van het aansluitpatroon komen dubbel voor
import-tables-station-dropped = het configuratieproject “{ $value }” is overgeslagen: het stationsaspect is verwijderd
import-tables-solenoid-bad = { -dropped } kolom `position_map`: “{ $value }” is niet <spoel>:<kanaaluitdrukking> (`14:2p`)
import-tables-io-bad = { -dropped } kolom `io`: “{ $value }” is niet <in|out>:<bits>[:<digital|analog>]
import-tables-channel-repeats = { -dropped } dubbel kanaal: “{ $module }” heeft al kanaal { $number }
import-tables-binding-is-junction = { -dropped } kolom `binding` moet een aansluitpunt zijn, geen aftakking
import-tables-ends-same-device = { -dropped } beide uiteinden zijn hetzelfde apparaat
import-tables-profile-row-missing = tabel genegeerd: profiles.csv heeft geen rij “{ $kind }” ervoor
import-tables-profile-repeats = { -dropped } een tweede profiel “{ $kind }”
import-tables-dbu-code-bad = { -dropped } kolom `dbu_code`: “{ $value }” is niet <code>:<basis>:<tint>
import-tables-cell-not-json = { -dropped } kolom “{ $column }”: geen JSON: { $reason }
import-tables-size-differs = { -dropped } kolom “{ $class }”: de maat “{ $size }” verschilt van “{ $first }” van een eerdere rij
import-tables-folio-range-reversed = { -dropped } folio_from ligt boven folio_to
import-tables-grid-bad = { -dropped } kolom `grid`: “{ $value }” is niet qet10 of mm4
import-tables-view-columns-go-together = { -dropped } view_surface en view_datum horen bij elkaar
import-tables-view-datum-one-point = { -dropped } kolom `view_datum`: één punt `x y` in mm
import-tables-surface-view-needs-panel-layout = { -dropped } een vlakweergave hoort op een panel_layout-pagina
import-tables-embedded-columns-go-together = { -dropped } embedded_page en embedded_rect horen bij elkaar
import-tables-block-needs-first-folio = { -dropped } een paginagericht blok heeft first_folio nodig
import-tables-rect-bad = { -dropped } kolom `embedded_rect`: “{ $value }” is niet x0;y0;x1;y1
import-tables-rect-reversed = { -dropped } kolom `embedded_rect`: “{ $value }” heeft een tweede hoek die kleiner is dan de eerste
import-tables-format-product-sign = { -dropped } kolom “{ $column }”: een formaat bevat nooit het productteken `-`
import-tables-format-unclosed = { -dropped } kolom “{ $column }”: onafgesloten `{"{"}` in “{ $format }”
import-tables-format-unknown-token = { -dropped } kolom “{ $column }”: onbekend teken “{"{"}{ $token }{"}"}” in “{ $format }”
import-tables-format-stray-brace = { -dropped } kolom “{ $column }”: losse `{"}"}` in “{ $format }”
import-tables-numbering-format-required = { -dropped } kolom `numbering_format` is verplicht bij de andere nummeringskolommen
import-tables-project-one-row = { -dropped } project.csv bevat precies één rij
import-tables-supply-needs-values = { -dropped } een voeding heeft supply_u_nom en supply_frequency nodig
import-tables-checker-is-author = { -dropped } kolommen `author` en `checker`: dezelfde partij; de controleur is een andere partij
import-tables-second-open-revision = { -dropped } kolom `state`: een tweede open revisie; er is hoogstens één open
import-tables-changed-page-twice = { -dropped } kolom `changed_pages`: pagina “{ $value }” staat dubbel in de lijst
import-tables-revision-label-bad = { -dropped } kolom `key`: geen revisielabel

## QElectroTech

import-qet-style-unsupported = stijl “{ $name }:{ $value }” wordt niet ondersteund
import-qet-style-pairs-dropped = { $count } verdere niet-ondersteunde stijlparen overgeslagen
import-qet-style-pairs-not-parsed = { $count } verdere stijlparen niet gelezen: per primitief worden er hoogstens { $limit } gelezen
import-qet-style-pairs-over-budget = { $count } niet-ondersteunde stijlparen overgeslagen: per definitie worden er hoogstens { $limit } bewaard
import-qet-findings-over-cap = { $count } verdere bevindingen in deze definitie zijn niet vermeld: per definitie worden er hoogstens { $limit } gemeld
import-qet-line-end-unsupported = lijneinde “{ $value }” wordt niet ondersteund, getekend zonder markering
import-qet-arc-fill-unsupported = het vullen van een boog wordt niet ondersteund, getekend zonder vulling
import-qet-terminal-type-unsupported = klemsoort “{ $value }” wordt niet ondersteund
import-qet-alignment-unsupported = { $attribute } “{ $value }” wordt niet ondersteund, { $used } gebruikt
import-qet-font-not-understood = lettertype “{ $value }” niet begrepen, de standaardstijl gebruikt
import-qet-size-not-understood = grootte “{ $value }” niet begrepen, de standaardstijl gebruikt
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
import-qet-item-terminal-orientation = item overgeslagen: klemrichting “{ $value }” niet begrepen
import-qet-item-user-property-empty = item overgeslagen: lege naam voor een eigen eigenschap
import-qet-item-user-property-bad = item overgeslagen: eigen eigenschap { $name }: { $ident_why }
import-qet-item-text-lines = item overgeslagen: tekst: te veel regels
import-qet-item-text-line-range = item overgeslagen: tekst: een regel ligt buiten het bereik
import-qet-item-text-from-bad = item overgeslagen: text_from “{ $value }” niet begrepen
import-qet-item-composite-bad = item overgeslagen: qet.composite: { $ident_why }
import-qet-label-shared = label “{ $label }” hoort bij meerdere elementen; elk houdt het als eigen kenmerk, zodat het staat zoals in QET
import-qet-label-off-rule = label “{ $label }” past niet bij de paginaregel {"{"}page{"}"}{"{"}letter{"}"}{"{"}counter{"}"}; bewaard als eigen kenmerk, dat de nummering laat staan
import-qet-label-not-ident = label “{ $label }” is geen identificatie; bewaard als tekst, kenmerk niet genummerd
import-qet-slave-without-master = slave-element zonder gekoppelde master: eigen apparaat, functie tot hoofdfunctie gemaakt
import-qet-elements-unlabelled =
    { $count ->
        [one] 1 element zonder label: het apparaatkenmerk draagt de voorvoegselletter van het element, anders de letter van wat het is (“{ $letter }” waar niets dat zegt), en wordt bij de import genummerd; de pagina toont er geen kenmerk voor, net als QET
       *[other] { $count } elementen zonder label: de apparaatkenmerken dragen de voorvoegselletter van het element, anders de letter van wat het is (“{ $letter }” waar niets dat zegt), en worden bij de import genummerd; de pagina toont er geen kenmerk voor, net als QET
    }
import-qet-element-info-kept = elementinformatie “{ $name }” bewaard als tekst bij { $count } elementen (niet overgebracht naar artikel-, gegevens- of structuurvelden)
import-qet-element-text-bad-position = tekst { $number } van het element overgeslagen: onjuiste x/y
import-qet-element-dropped-position = element weggelaten: plaats buiten het bereik
import-qet-element-dropped-definition = element weggelaten: elementdefinitie “{ $path }” niet gevonden of geweigerd
import-qet-element-uuid-shared = element-UUID gedeeld met een eerder element (kopiëren en plakken); onderscheiden door folio en volgnummer
import-qet-thumbnail-graphic = miniatuurelement is een afbeelding; niet geïmporteerd (nog geen pagina-itemrecords)
import-qet-black-box = QElectroTech zegt niet wat dit element is; het is binnengekomen als een apparaatkast met zijn pennen
import-qet-pass-through-terminals = { $count } klemmen waar een doorgangspaar wordt verwacht: geen interne koppelingen gemaakt
import-qet-project-findings-capped = { $count } verdere bevindingen niet vermeld (hoogstens { $limit } per project): { $per_code }
import-qet-free-text-bad-position = vrije tekst overgeslagen: onjuiste x/y
import-qet-shape-point-no-xy = vorm overgeslagen: een punt zonder x/y
import-qet-shape-few-points = vorm overgeslagen: minder dan twee punten
import-qet-shape-type-unknown = vorm overgeslagen: vormsoort “{ $value }” niet begrepen
import-qet-shape-out-of-range = vorm overgeslagen: { $why }
import-qet-shape-dash-dot-dot = streep-punt-punt-lijn getekend als streep-punt
import-qet-shape-pen-style = lijnstijl “{ $value }” getekend als doorgetrokken
import-qet-shape-pen-colour = lijnkleur “{ $value }” getekend in zwart
import-qet-shape-brush = vulling “{ $value }” getekend als gevuld
import-qet-image-too-large = afbeelding overgeslagen: het afbeeldingsbestand is { $size }, meer dan de grens van { $limit }
import-qet-image-refused = afbeelding overgeslagen: { $image_why }
import-qet-image-no-size = afbeelding overgeslagen: de afbeelding heeft geen eigen afmeting
import-qet-image-bad-position = afbeelding overgeslagen: onjuiste x/y
import-qet-image-out-of-range = afbeelding overgeslagen: { $why }
import-qet-image-rotation-dropped = draaiing van een afbeelding weggelaten: een afbeelding wordt niet gedraaid
import-qet-collection-path-twice = collectiepad twee keer gegeven; de eerste definitie wordt gebruikt
import-qet-definition-refused = elementdefinitie geweigerd: { $reason }
import-qet-symbol-map-bound = { $file }, regel { $line }: { $count } elementen gekoppeld aan “{ $key }”
import-qet-symbol-map-unused = { $file }, regel { $line }: geen element van deze set gebruikt de definitie die ze noemt
import-qet-per-folio-value-differs = waarde “{ $name }” van { $property_set } verschilt per folio ({ $distinct } verschillende waarden), per pagina bewaard: { $list }
import-qet-folio-kept-as-found = folio “{ $folio }” wordt door een eerder schema gebruikt; bewaard zoals gevonden
import-qet-default-folio-label = { $count } folio's gebruiken het standaard foliolabel van QET `%id/%total` (afgedrukt { $example } …); EW drukt het folionummer af
import-qet-saved-file-path-dropped = projecteigenschap `savedfilepath` weggelaten (een lokaal bestandspad)
import-qet-top-level-not-imported = <{ $name }> ({ $count }) niet geïmporteerd
import-qet-xref-own-formulas = masters van soort “{ $kind }” gebruiken eigen kruisverwijzingsformules “{ $own_master }” en “{ $own_slave }”; ze drukken af met “{ $master }” en “{ $slave }”, wat de meeste soorten gebruiken
import-qet-xref-display-cross = masters van soort “{ $kind }” tonen hun contacten in QET als een kruis; ze drukken af als een lijst van posities
import-qet-xref-snap-bottom = masters van soort “{ $kind }” drukken hun kruisverwijzing in QET onderaan de folio af; ze staat onder het label
import-qet-xref-slave-position = slaves van masters van soort “{ $kind }” drukken de positie van hun master in QET naast het label af; ze staat onder het label
import-qet-xref-prefix-not-printed = masters van soort “{ $kind }”: het voorvoegsel “{ $text }” van het { $contact }-contact wordt niet afgedrukt
import-qet-xref-masters-format = masters tonen hun contacten in QET met “{ $master }”; ze drukken af met het foliorapportformaat “{ $report }”
import-qet-xref-folio-index = kruisverwijzingen gebruiken de foliovariabele `%f` van QET (“{ $value }”)
import-qet-element-bad-position = element overgeslagen: onjuiste x/y
import-qet-orientation-invalid = ongeldige richting “{ $value }”; 0 gebruikt
import-qet-segment-bad-length = segment weggelaten: onjuiste lengte
import-qet-collection-category-path-long = collectiecategorie overgeslagen: pad te lang
import-qet-collection-element-path-long = collectie-element overgeslagen: pad te lang
import-qet-collection-element-no-definition = collectie-element zonder definitie
import-qet-terminals-continue-strip = { $count } klemelementen zonder kop van de klemmenstrook op deze folio zetten klemmenstrook { $strip } van de vorige folio voort
import-qet-terminals-inferred-strip = { $count } klemelementen zonder kop van de klemmenstrook of labelvoorvoegsel zijn afgeleid als klemmenstrook X?{ $folio }
import-qet-strip-segments = klemmenstrook in { $count } stukken getekend met één aanduiding; samengevoegd tot één klemmenstrook
import-qet-terminals-numbered-by-sequence = { $count } klemmen van deze klemmenstrook hadden geen bruikbare aanduiding en zijn na de andere genummerd
import-qet-table-own-query = een tabel met een eigen query wordt niet geïmporteerd
import-qet-tables-as-report-blocks = de tabellen van QET worden geïmporteerd als rapportblokken: ze tonen de kolommen van ElektraWatt in de tabelstijl van ElektraWatt
import-qet-table-no-position = een tabel zonder bruikbare plaats en maat wordt niet geïmporteerd
import-qet-table-continues = deze tabel zet de tabel op folio { $folio } voort; alleen die wordt getekend
import-qet-table-orphan = een tabel die geen tabel van het project voortzet wordt niet geïmporteerd
import-qet-border-defaults = een rand met een aantal of maat dat de importer niet overneemt houdt de standaard van QET: 17 kolommen van 60 px en 8 rijen van 80 px
import-qet-title-block-below = een titelblok dat QET rechts van de rand tekent, wordt eronder getekend
import-qet-title-block-template-missing = het titelbloksjabloon “{ $name }” zit niet in het project; het standaardtitelblok van QET wordt getekend
import-qet-border-headers-shown = een rand die alleen zijn kolomkop of alleen zijn rijkop verbergt, toont beide
import-qet-title-block-path-variable = de titelblokvariabele “%{ $name }” noemt een lokaal bestandspad en drukt niets af
import-qet-title-block-grid-bad = het raster van titelbloksjabloon “{ $template }” is niet begrepen; het standaardtitelblok van QET wordt niet in zijn plaats getekend
import-qet-title-block-cell-outside = een cel buiten het raster van titelbloksjabloon “{ $template }” wordt niet getekend
import-qet-logo-not-imported = het titelbloklogo “{ $logo }” is niet geïmporteerd ({ $logo_reason }); zijn cel blijft leeg
import-qet-element-dropped = element weggelaten: { $drop_reason }
import-qet-folio-report-names-differ = namen van een foliorapportpaar verschillen: bron “{ $source }”, doel “{ $target }”; het paar heet “{ $pair }”
import-qet-folio-report-shares-name = foliorapport “{ $name }” is in QET aan geen ander rapport gekoppeld maar deelt zijn naam met andere rapporten; genoemd “{ $named }” zodat het ongekoppeld blijft
import-qet-ip-name-explicit-pairs = naam “{ $name }” van een onderbrekingspunt heeft { $count } uitdrukkelijke QET-paren: kettingvolgorde gezet (sort 2i, 2i + 1) en de paren van het project in kettingstand
import-qet-folio-report-terminals = foliorapport met { $count } klemmen; alleen de eerste is het aansluitpunt van het onderbrekingspunt
import-qet-folio-report-names-synthesised = { $count } foliorapportnamen bedacht als IP-{ $folio }-<n> (geen label of tekst aan een van beide uiteinden)
import-qet-conductor-dropped = draad weggelaten: uiteinde { $which }: { $end_reason }
import-qet-conductor-same-cp = draad weggelaten: beide uiteinden komen uit op hetzelfde aansluitpunt
import-qet-conductor-end-repeated = uiteinde { $which } van de draad: element-UUID komt op deze folio dubbel voor; gebonden aan de eerste kopie (de tekening beslist niet)
import-qet-wire-number-kept = draadnummer “{ $value }” bewaard als tekst
import-qet-conductor-field-kept = draad-{ $name } bewaard als tekst bij { $count } draden ({ $distinct } verschillende waarden); niet overgebracht naar draadeigenschappen
import-qet-junction-star = aftakkingsbedrading als ster aangenomen bij een QET-aftakkingselement
import-qet-wire-unrouted = draad zonder route gelaten: { $route_reason }
import-qet-wire-stored-path-not-kept = bewaard pad niet overgenomen ({ $route_reason }); het automatische pad van QET gebruikt
import-qet-collection-too-deep = { $path }: niet omgezet: meer dan { $depth } mappen diep: niet gelezen
import-qet-collection-too-large = { $path }: niet omgezet: groter dan { $limit }
import-qet-collection-not-utf8 = { $path }: niet omgezet: geen UTF-8-tekst
import-qet-collection-not-converted = { $path }: niet omgezet: { $reason }
import-qet-collection-element-twice = { $path }: hetzelfde element als in een eerder bestand: één keer bewaard

## EPLAN

import-eplan-terms-notice-shown = de voorwaardenmelding van de EPLAN Data Portal is voor deze EDZ-import getoond
import-eplan-fndef-not-mapped = de functiedefinitie “{ $definition }” van artikel “{ $part }” staat niet in de functiedefinitietabel: de pinnen zijn algemeen
import-eplan-pins-not-known = artikel “{ $part }” komt binnen als kader: het bestand zegt niet wat elk van zijn aansluitingen { $pins } voert; vul dat in Artikelen in, onder Voert
import-eplan-valve-coils-kept = ventielartikel “{ $part }” heeft { $coils ->
        [one] 1 spoel
       *[other] { $coils } spoelen
    } en { $pilots ->
        [one] 1 stuurpoort
       *[other] { $pilots } stuurpoorten
    }, die geen enkele ventielfunctie van zijn wegen alleen noemt: het houdt de functie van zijn regel, met zijn spoelnummers zover de spoelen reiken; kies in Artikelen zijn ventielfunctie, of noem die in een eigen regel
import-eplan-macro-read = de delen en poorten van artikel “{ $part }” zijn gelezen uit zijn schemamacro “{ $macro_file }”: het artikelbestand heeft geen functiesjabloon
import-eplan-macro-read-not-fluid = de delen en poorten van artikel “{ $part }” zijn gelezen uit de eerste variant van zijn schemamacro “{ $macro_file }”, die geen fluïdumvariant heeft: het artikelbestand bevat geen functiesjabloon; controleer ze in Artikelen
import-eplan-macro-absent = artikel “{ $part }” noemt zijn schemamacro “{ $macro_file }”, die het bestand niet bevat: het komt binnen zonder delen; kies in Artikelen wat het is
import-eplan-macro-unreadable = de schemamacro “{ $macro_file }” van artikel “{ $part }” kan niet worden gelezen: het komt binnen zonder delen; kies in Artikelen wat het is
import-eplan-sensor-mark-only = sensorartikel “{ $part }” komt binnen als zijn cilindersensormarkering, alleen ingestoken: het bestand zegt niet welk elektrisch deel zijn draden { $pins } zijn (PNP of NPN, maakcontact of verbreekcontact); kies in Artikelen zijn elektrische deel, dan neemt het die draden op hun naam over
import-eplan-left-as-made = artikel “{ $part }” houdt wat in Artikelen is gemaakt waar het bestand iets anders zegt: { $line }
import-part-piece-comes-in = Deel { $piece } komt erbij
import-part-piece-has-pins = Deel { $piece } heeft nu de aansluitingen { $pins }
import-part-piece-goes = Deel { $piece } vervalt: het bestand heeft het niet meer
import-part-typed-pin-goes = Aansluiting { $pin } vervalt, met wat erop was ingevuld ({ $fields })
import-part-pin-waits = Aansluiting { $pin } komt erbij en wacht, want geen deel heeft haar: geef haar in Artikelen aan een deel, of verwijder haar
import-part-piece-named = De aansluitingen van { $piece } krijgen hun namen uit het bestand: { $pins }
import-part-pins-described = Aansluitingen { $pins } krijgen hun beschrijving uit het bestand
import-part-piece-read-as = Deel { $piece } blijft zoals het in Artikelen is gemaakt; het bestand leest het als { $theirs }: kies dat bij Wat het is om het over te nemen
import-part-piece-read-pins = Deel { $piece } blijft zoals het in Artikelen is gemaakt; het bestand noemt de aansluitingen ervan { $pins }
import-part-piece-not-known = Deel { $piece } blijft zoals het in Artikelen is gemaakt; het bestand zegt niet wat het is en noemt de aansluitingen { $pins }
import-part-kind-stays = Het artikel blijft onder { $kind }, zoals de delen ervan in Artikelen zijn gemaakt; het bestand heeft het onder { $theirs }
import-part-piece-not-taken = Deel { $theirs } uit het bestand wordt niet overgenomen: de aansluitingen { $pins } ervan zitten in deel { $piece }, dat blijft zoals het in Artikelen is gemaakt
import-part-piece-stays-out = Deel { $theirs } uit het bestand blijft weg: het is in Artikelen uit dit artikel gehaald; voeg het daar toe om het terug te krijgen
import-part-pin-stays-out = Aansluiting { $pin } uit het bestand blijft weg: ze is in Artikelen uit dit artikel gehaald; voeg haar daar toe om haar terug te krijgen
import-part-piece-in-use = Deel { $piece } blijft in dit project zoals het is: { $device } heeft { $what } aan aansluiting { $pin }; maak dat eerst los om de wijziging over te nemen
import-part-pin-in-use = Aansluiting { $pin } blijft in dit project: { $device } heeft er { $what } aan; maak dat eerst los om de wijziging over te nemen
import-eplan-edz-is-zip = de EDZ is een ZIP-archief, geen 7-Zip-archief
import-eplan-edz-models-ignored =
    { $count ->
        [one] 1 3D-modelbestand (.e3d) genegeerd: het STEP-model van het artikel wordt gebruikt
       *[other] { $count } 3D-modelbestanden (.e3d) genegeerd: het STEP-model van het artikel wordt gebruikt
    }
import-eplan-edz-members-ignored =
    { $count ->
        [one] 1 ander onderdeel van de EDZ wordt niet gelezen (een afbeelding of dergelijke)
       *[other] { $count } andere onderdelen van de EDZ worden niet gelezen (afbeeldingen en dergelijke)
    }
import-eplan-length-unit-converted = lengten in “{ $file_unit }” worden omgerekend naar nanometers
import-eplan-part-pins-limit = artikel “{ $part }” heeft meer pinnen dan één artikel of één bestand mag hebben: { $skipped } pinnen weggelaten
import-eplan-part-ident-not-valid = het { $ident } “{ $value }” van artikel “{ $part }” is geen geldige identificatie: weggelaten
import-eplan-part-description-language = “{ $value }” in de omschrijving van artikel “{ $part }” is geen taal en tekst: weggelaten
import-eplan-part-length-bad = de { $dimension } “{ $value }” van artikel “{ $part }” is geen lengte: weggelaten
import-eplan-tube-colour = de kleur “{ $value }” van de slang “{ $part }” is geen kleurcode van ElektraWatt. Kies een kleur bij het artikel.
import-eplan-part-free-property-name = de vrije eigenschap “{ $name }” van artikel “{ $part }” heeft geen bruikbare naam: weggelaten
import-eplan-part-free-property-twice = de vrije eigenschap “{ $name }” van artikel “{ $part }” is twee keer gegeven: de laatste waarde blijft
import-eplan-part-variants = artikel “{ $part }” heeft { $count } varianten: de eerste geeft de pinnen, de andere blijven als tekst onder `eplan.variants`
import-eplan-part-drilling = artikel “{ $part }” heeft { $count } boorposities: nog niet geïmporteerd (een artikel heeft geen boorpatroon vóór het paneelwerk)
import-eplan-part-picture = de afbeelding van artikel “{ $part }” is niet geïmporteerd: een artikel heeft nog geen afbeelding
import-eplan-level-not-number = de etage “{ $level }” van “{ $end }” is geen getal: als 1 genomen
import-eplan-report-column-missing = de kolom “{ $header }” ({ $report_member }) staat niet in de tabel: de waarden worden niet geïmporteerd
import-eplan-report-column-unmapped = de kolom “{ $header }” is niet gekoppeld: de waarden worden niet geïmporteerd
import-eplan-not-designation = “{ $value }” is geen aanduiding: rij overgeslagen
import-eplan-listed-twice = “{ $value }” staat dubbel in de lijst: eenmaal bewaard
import-eplan-not-strip-and-terminal = “{ $value }” is geen klemmenstrook met klem: rij overgeslagen
import-eplan-pen-terminal = “{ $terminal }” komt binnen als gewone klem. Geef de potentiaal ervan het type PEN.
import-eplan-level-folded = “{ $terminal }” etage { $level } samengevoegd tot één etageklem
import-eplan-multi-level-terminal = “{ $terminal }” is één etageklem met de etages { $levels }
import-eplan-connection-end-not-terminal = “{ $from }” naar “{ $to }”: een uiteinde is geen klem van deze lijst (de aansluitpunten van een apparaat hebben zijn artikel nodig): verbinding weggelaten
import-eplan-connection-to-itself = “{ $value }” naar zichzelf: weggelaten
import-eplan-connection-sides-assumed = een verbinding verbindt de eerste kant van zijn eerste klem met de tweede kant van zijn andere: de kanten staan niet in de lijst
import-eplan-findings-capped = { $count } verdere bevindingen niet vermeld (hoogstens { $limit } per bestand)

## Artikelen uit een tabel

import-catalog-maker-aliased = fabrikant “{ $maker }” gekoppeld aan { $name } ({ $key }) via zijn aliassen
import-catalog-maker-new = fabrikant “{ $name }” staat niet in de hoofdlijst: vastgelegd als nieuwe fabrikant “{ $key }”; controleren
import-catalog-map-column-missing = de kolom “{ $header }” ({ $member }) van de koppeling staat niet in de tabel
import-catalog-column-unmapped = de kolom “{ $header }” is niet gekoppeld: de waarden worden niet geïmporteerd
import-catalog-rows-beyond-header = { $count } rijen hebben waarden voorbij de laatste kop: ze worden niet geïmporteerd
import-catalog-part-number-split = het artikelnummer “{ $number }” noemt { $count } artikelen: geïmporteerd als de kandidaten { $candidates }; controleren
import-catalog-row-repeats = rij herhaalt regel { $line } (zelfde fabrikant en artikelnummer): overgeslagen
import-catalog-cell-no-field = de kolom “{ $column }” ({ $member }): “{ $value }” is niet geïmporteerd, omdat een artikel van deze soort zo'n veld niet heeft
import-catalog-cell-same-field = de kolom “{ $column }” ({ $member }): “{ $value }” is niet geïmporteerd, omdat de kolom “{ $other }” hetzelfde veld vult
import-catalog-cell-tick-by-metre = de kolom “{ $column }”: “{ $value }” is niet geïmporteerd, omdat de kabel volgens de kolom “{ $other }” per meter wordt verkocht
# A refused row in a report: the reason below in its frame; the window names the row its own way.
import-refusal-row = rij geweigerd: { $why }
import-catalog-reject-no-part-number = geen artikelnummer
import-catalog-reject-no-manufacturer = geen fabrikant
import-catalog-reject-error-cell = kolom “{ $column }”: de cel bevat de fout { $error }
import-catalog-reject-maker-ambiguous = de fabrikant “{ $maker }” is dubbelzinnig: hij noemt { $keys }
import-catalog-reject-maker-no-letters = de fabrikant “{ $maker }” heeft geen letters of cijfers
import-catalog-reject-number-no-letters = het artikelnummer “{ $number }” heeft geen letters of cijfers
import-catalog-reject-repeats = zelfde fabrikant en artikelnummer als regel { $line }, met andere inhoud
import-catalog-reject-field-refused = kolom “{ $column }”: de waarde wordt geweigerd
import-catalog-reject-like-unknown = het artikel “{ $part }” dat de kolom Zoals noemt is niet bekend
import-catalog-reject-like-several = meer fabrikanten hebben het artikelnummer “{ $part }” dat de kolom Zoals noemt: { $makers }
import-catalog-reject-not-his = “{ $number }” hoort niet bij uw eigen artikelen
import-catalog-reject-same-as-readable = is gelijk aan een artikel dat al beschikbaar is
import-catalog-reject-no-next-version = de bewaarde versie “{ $version }” kan niet worden opgehoogd
import-catalog-reject-kind-unknown = kolom “{ $column }”: onbekende soort “{ $kind }”
import-catalog-reject-unit-unknown = kolom “{ $column }”: onbekende bestel-eenheid “{ $order_unit }” (piece, m, set)
import-catalog-reject-gtin = kolom “{ $column }”: “{ $value }” is geen GTIN (8, 12, 13 of 14 cijfers)
import-catalog-reject-tech-unit = kolom “{ $column }”: “{ $value }”: “{ $symbol }” is geen eenheid van het formaat
import-catalog-reject-tech-value = kolom “{ $column }”: “{ $value }” is geen technische waarde: { $reason }
import-catalog-reject-tech-number = kolom “{ $column }”: het getal van “{ $value }” is niet te lezen: { $number_why }
import-catalog-reject-not-ident = kolom “{ $column }”: “{ $value }” is geen identificatie: { $ident_why }
import-catalog-reject-number-not-ident = het artikelnummer “{ $number }” is geen identificatie: { $ident_why }
import-catalog-reject-maker-not-ident = de fabrikant “{ $maker }” kan niet worden vastgelegd: { $ident_why }
import-catalog-reject-maker-unrecordable = de fabrikant “{ $maker }” kan niet worden vastgelegd: { $reason }
import-catalog-reject-value-unparsed = een waarde wordt niet gelezen: { $reason }

## DXF en DWG

import-dxf-unit-chosen = De tekening noemt geen eenheid; ze is gelezen in { $unit }, zoals gekozen.
import-dxf-item-not-number = Een item heeft een coördinaat die geen getal is en is niet geïmporteerd.
import-dxf-item-out-of-range = Een item ligt buiten het coördinatenbereik van een pagina en is niet geïmporteerd.
import-dxf-spline-too-large = Een item is niet geïmporteerd: de spline heeft meer dan { $limit } stuurpunten.
import-dxf-block-too-deep = Een item is niet geïmporteerd: het blok { $block } is dieper genest dan { $limit } niveaus.
import-dxf-layer-hidden =
    { $count ->
        [one] 1 item op de laag { $layer }, die uit of bevroren is, is niet geïmporteerd.
       *[other] { $count } items op de laag { $layer }, die uit of bevroren is, zijn niet geïmporteerd.
    }
import-dxf-shx-substituted = Teksten in het SHX-lettertype { $font } worden in { $family } getekend; hun breedtes kunnen verschillen.
import-dxf-entities-unsupported =
    { $count ->
        [one] 1 object van het type { $entity } is niet geïmporteerd.
       *[other] { $count } objecten van het type { $entity } zijn niet geïmporteerd.
    }
import-dxf-external-file = Het externe bestand { $name } is niet geopend; een kader staat in zijn plaats.
import-dxf-hatch-pattern =
    { $count ->
        [one] 1 arcering met het patroon { $pattern } is teruggebracht tot de omtrek.
       *[other] { $count } arceringen met het patroon { $pattern } zijn teruggebracht tot hun omtrek.
    }
import-dxf-dwg-converted = { $name } is voor de import door de ODA File Converter naar DXF omgezet.
import-dxf-block-no-pins = Het blok { $block } noemt geen aansluitpunten; zet ze met het aansluitpuntgereedschap.
import-dxf-pins-snapped = Aansluitpunten van het blok { $block } zijn tot { DECIMAL($moved) } mm op het aansluitraster verschoven.
import-dxf-pins-snapped-scalable = Aansluitpunten van het blok { $block } zijn tot { DECIMAL($moved) } mm op het aansluitraster verschoven. De tekening schalen met { DECIMAL($factor) } zou hun onderlinge afstand op het raster leggen.

## De weigeringen van een heel bestand: `import-refused-<soort>`; de woorden eromheen: `import-refusal-<categorie>`

import-refusal-malformed-at = onjuiste invoer op regel { $line }: { $why }
import-refusal-malformed = onjuiste invoer: { $why }
import-refusal-unsupported = niet-ondersteunde invoer: { $why }
import-refusal-said = { $file }{ $row }{ $line }: { $why }
import-refusal-said-row = , rij “{ $row }”
import-refusal-said-line = , regel { $line }
import-refusal-unreadable = het bestand kan niet worden gelezen: { $why }

import-refused-limit = de invoer overschrijdt de grens voor { $limit_what }: { $limit }
import-refused-limit-of = de invoer overschrijdt de grens voor { $limit_what } van { $file }: { $limit }
import-refused-limit-cell = de invoer overschrijdt de grens voor de celgrootte op regel { $line }: { $limit }
import-refused-xml-reader = de XML-lezer meldt: { $reason }
import-refused-doctype = een DOCTYPE wordt niet geaccepteerd
import-refused-not-utf8-at = geen UTF-8 vanaf byte { $byte }
import-refused-not-utf8 = het bestand is geen UTF-8
import-refused-parser-thread = de thread van de XML-lezer kan niet worden gestart: { $reason }
import-refused-unknown-entity = een onbekende entiteit “&{ $entity };”
import-refused-input-name-empty = de bestandsnaam is leeg
import-refused-input-name-path = geen bestandsnaam (bevat een padscheiding, ':' of NUL)
import-refused-qet-root-not-definition = het hoofdelement <{ $root }> is geen elementdefinitie <definition type="element">
import-refused-qet-root-not-project = het hoofdelement is <{ $root }>, niet <project>
import-refused-qet-fndef-duplicate-cps = de gemaakte functiedefinitie heeft aansluitpunten dubbel
import-refused-qet-symbol-duplicate-cps = het gemaakte symbool heeft aansluitpunten dubbel
import-refused-qet-map-cps-count = symbol-map.csv, regel { $line }: { $name } heeft { $terminals ->
        [one] 1 aansluiting
       *[other] { $terminals } aansluitingen
    }; de rij noemt { $count ->
        [one] 1 aansluitpunt
       *[other] { $count } aansluitpunten
    }
import-refused-qet-map-cps-fewer = symbol-map.csv, regel { $line }: { $name } heeft { $terminals ->
        [one] 1 aansluiting
       *[other] { $terminals } aansluitingen
    }, maar “{ $key }” noemt er { $count }: noem ze alle in `cps`
import-refused-qet-map-cps-duplicate = symbol-map.csv, regel { $line }: de rij geeft het symbool dubbele aansluitpunten
import-refused-eplan-archive-method = het archief gebruikt versleuteling of een compressiemethode die deze lezer niet leest
import-refused-eplan-archive-entry-name = { $name_why }: “{ $name }”
import-refused-eplan-archive-entry-twice = het archief bevat het archiefonderdeel “{ $name }” twee keer
import-refused-eplan-binary-part = een artikelbestand is geen XML-tekst
import-refused-eplan-archive-damaged = het archief is beschadigd
import-refused-eplan-no-part-data = de EDZ bevat geen *.part.xml-artikelgegevens
import-refused-eplan-unknown-unit = de lengte-eenheid “{ $unit }” is niet bekend (mm, cm, dm, m, um, in, ft)
import-refused-eplan-nested-part = regel { $line }: een artikel in een artikel: een artikelbestand nest zijn artikelen niet
import-refused-eplan-member-no-part = { $member } bevat geen artikel
import-refused-eplan-file-no-part = het bestand bevat geen artikel
import-refused-map-column-missing = de kolom “{ $header }” ({ $member }) van de koppeling staat niet in de tabel
import-refused-report-column-missing = de kolom “{ $header }” ({ $report_member }) van de koppeling staat niet in de tabel
import-refused-eplan-fndef-missing = de functiedefinitie “{ $key }” ontbreekt
import-refused-map-key-not-name = de sleutel van de koppeling is geen naam
import-refused-workbook-no-sheet = de werkmap heeft geen blad
import-refused-no-header-row = geen kopregel gevonden in de tabel
import-refused-dxf-no-unit = de tekening noemt geen eenheid; kies er een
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
import-refused-tables-project-mismatch = EW-IMP-002: de importcontext heeft project { $context } als doel, maar de sleutel “{ $key }” van project.csv geeft project { $project }; de opstart maakt zijn eigen project
import-refused-tables-project-unusable = de projectrij van project.csv is onbruikbaar (zie het rapport)
import-refused-header-row-empty = de kopregel is leeg
import-refused-table-not-utf8 = de tabel is geen UTF-8-tekst
import-refused-quote-not-closed = een veld tussen aanhalingstekens is niet gesloten
import-refused-text-after-quote = tekst na een sluitend aanhalingsteken: “{ $text }”
import-refused-column-twice = de kolom “{ $header }” komt meer dan eens voor
import-refused-map-member-needs-fields = de kolom voor { $member } wordt alleen gelezen waar de velden van het artikel bekend zijn (Artikelen in het venster)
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
import-refused-zip-entry-size = geen leesbare XLSX-werkmap: het onderdeel { $name } pakt uit tot { $actual } bytes, niet de { $stated } die de inhoudsopgave noemt
import-refused-zip-entry-not-utf8 = geen leesbare XLSX-werkmap: { $name } is geen UTF-8
import-refused-xlsx-doctype = geen leesbare XLSX-werkmap: een deel declareert een DOCTYPE, en DTD's worden geweigerd
import-refused-xlsx-target-leaves = geen leesbare XLSX-werkmap: het doel { $target } verlaat het archief
import-refused-xlsx-shared-index = geen leesbare XLSX-werkmap: een index “{ $value }” van gedeelde tekenreeksen
import-refused-xlsx-shared-missing = geen leesbare XLSX-werkmap: de gedeelde tekenreeks { $index } bestaat niet
import-refused-xlsx-no-workbook-part = geen leesbare XLSX-werkmap: geen werkmapdeel { $part }
import-refused-xlsx-sheet-relationship = geen leesbare XLSX-werkmap: de bladrelatie { $rid } ontbreekt
import-refused-xlsx-no-sheet-part = geen leesbare XLSX-werkmap: geen bladdeel { $path }
import-refused-xlsx-row-number = geen leesbare XLSX-werkmap: een rijnummer “{ $value }”
import-refused-xlsx-cell-reference = geen leesbare XLSX-werkmap: een celverwijzing “{ $value }”
import-refused-caex-root = het hoofdelement is “{ $root }”, niet `CAEXFile`: dit is geen AutomationML-bestand
import-refused-caex-version = het bestand is CAEX “{ $version }”; CAEX 2.15 en 3.0 worden gelezen
import-refused-caex-no-project = het bestand bevat geen AR APC-project (een element met de rol `AutomationProject`)
import-refused-caex-attribute-not-number = het attribuut “{ $name }” van “{ $element }” is “{ $value }”, geen geheel getal
import-refused-file-ends-in-element = het bestand eindigt midden in een element
import-refused-file-no-element = het bestand bevat geen element
import-refused-file-many-roots = het bestand bevat meer dan één hoofdelement

import-word-name_why-empty = de naam van het archiefonderdeel is leeg
import-word-name_why-parent-segment = de naam van het archiefonderdeel leidt uit het archief (“..”)
import-word-name_why-absolute = de naam van het archiefonderdeel is een absoluut pad
import-word-name_why-backslash = de naam van het archiefonderdeel bevat een backslash
import-word-name_why-colon = de naam van het archiefonderdeel bevat “:” (een pad met een stationsletter)
import-word-name_why-control = de naam van het archiefonderdeel bevat NUL of een stuurteken
import-word-name_why-empty-segment = de naam van het archiefonderdeel heeft een leeg deel of een deel “.”
import-word-name_why-too-long = de naam van het archiefonderdeel is te lang
import-word-name_why-directory = het archiefonderdeel is een map waar een bestand hoort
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
import-word-limit_what-xml-attribute-work = het werk van de XML-attributen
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
import-word-limit_what-collection-size = de grootte van de verzameling
import-word-limit_what-collection-files = het aantal bestanden van de verzameling
import-word-limit_what-symbol-graphics = het aantal tekenelementen per symbool
import-word-limit_what-read-graphics = het aantal tekenelementen per import
import-word-limit_what-symbols = het aantal symbolen

import-refused-dwg-no-converter = DWG-bestanden worden gelezen met de ODA File Converter, die ElektraWatt niet meelevert. Installeer hem van de Open Design Alliance en geef dan zijn programma op: met --converter, of in het venster wanneer erom wordt gevraagd.
import-refused-dwg-failed = De ODA File Converter is mislukt: { $why }.
import-refused-dwg-exited = De ODA File Converter eindigde met afsluitcode { $code }, niet met succes.
import-refused-dwg-timed-out = De ODA File Converter was niet klaar binnen { $seconds } seconden en is gestopt.
import-refused-dwg-no-output = De ODA File Converter schreef geen DXF voor de tekening.
import-refused-dwg-no-work-folder = Er kon geen werkmap voor de DWG-omzetting worden gemaakt.
import-refused-dwg-output-too-large = De DXF die de ODA File Converter schreef is groter dan de { $limit } die een import leest.
import-refused-dwg-cancelled = De omzetting is geannuleerd.

import-refused-importer-panicked = De importfunctie is gestopt door een interne fout bij het lezen van { $file }; er is niets geïmporteerd.
import-refused-import-contract = De import van { $file } is geweigerd omdat { $breach }; er is niets geïmporteerd.
import-word-breach-shared-identity = twee records dezelfde identiteit delen
import-word-breach-identity-not-from-key = de identiteit van een record niet uit zijn bronsleutel volgt
import-word-breach-other-lineage = een record een andere import noemt
import-word-breach-out-of-order = de records in de verkeerde volgorde staan

import-refused-pdf-unreadable = het bestand is geen PDF die gelezen kan worden (beschadigd of versleuteld)
import-refused-pdf-too-many-pages = de PDF heeft { $pages } pagina's, meer dan de { $max } die worden gelezen
import-refused-pdf-no-page = de PDF heeft geen pagina { $page }; hij heeft er { $pages }
import-word-property_set-title-block = het titelblok
import-word-property_set-folio-property = de folio-eigenschappen
import-refused-map-syntax = de koppeling kan niet worden gelezen: { $reason }
import-refused-map-unknown-member = “{ $member }” is geen veld van een artikel (manufacturer, part_number, type_designation, order_number, gtin, description[.<taal>], kind, unit, tech_data.<sleutel>, free_props.<sleutel>, like, of het pad van een veld)
import-refused-map-read-only-member = { $member } wordt niet als één waarde in het blad van een artikel getypt, dus geen kolom kan het vullen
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
import-word-number_why-malformed = het is geen goed gevormd decimaal getal
import-word-number_why-not-canonical = het staat niet in de canonieke vorm (hoogstens 3 decimalen, geen nullen aan het eind, geen '+', geen '-0', geen voorloopnullen)
import-word-number_why-out-of-range = het ligt buiten het bereik
import-word-number_why-other = het is geen geldig decimaal getal
import-word-colour_why-count = een kleur heeft een of twee codes
import-word-colour_why-company-code-is-iec = een bedrijfskleurcode mag geen IEC 60757-code zijn
import-word-colour_why-other = het is geen geldige kleur
import-word-image_why-unknown-format = geen SVG-, PNG- of JPEG-bestand
import-word-image_why-too-large = het bestand is groter dan een afbeelding mag zijn
import-word-image_why-too-many-nodes = het SVG-bestand heeft meer elementen dan worden gelezen
import-word-image_why-too-many-pixels = de afbeelding heeft meer pixels dan een tekening kan tonen; verklein hem in het bronbestand en voeg hem opnieuw toe
import-word-image_why-damaged = de kop van de afbeelding is beschadigd of afgekapt
import-word-image_why-not-base64 = de afbeelding is geen base64-tekst
import-word-image_why-unsafe-svg = het SVG-bestand bevat inhoud die het programma niet leest
import-refused-source-key-bad = “{ $key }” is geen bronsleutel (1 tot 64 van a-z, 0-9, `-`, `_`, `.`; niet beginnend met `.`)
