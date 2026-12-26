# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in nl-NL: the navigators, their columns, chips and badges, tables and the find pane. Every
# key of the en-GB file of the same name, with the same arguments; a message missing here falls back to en-GB. Product
# and file names, rule IDs, command names, key caps, identifiers and units are not translated.

nav-badge-unplaced = niet getekend
# Wat een badgewoord betekent, de zweeftekst.
nav-badge-unplaced-tip = Nog niet op een pagina getekend. Er is geen symbool of kaderaansluiting voor.
nav-badge-spare-tip = Een reserve. Er is geen draad op aangesloten. Sluit er een draad op aan, of wijzig de toestand in Eigenschappen.
nav-badge-frozen = vastgezet
nav-badge-spare = reserve
nav-badge-main = hoofdfunctie
nav-badge-aux = hulpfunctie
nav-badge-external = extern
nav-badge-strip = klemmenstrook
nav-badge-assembly = samenstelling
nav-badge-unknown-size = onbekende maat
nav-badge-waived = vrijgesteld
nav-badge-fix = oplossing
nav-badge-error = fout
nav-badge-warning = waarschuwing
nav-badge-info = info
nav-badge-generated = gegenereerd
nav-badge-not-printed = niet afgedrukt
nav-badge-no-rows-yet = nog geen rijen
nav-badge-qet-grid = 2,65 mm
nav-badge-spares = { $p0 } reserve
nav-badge-pending = nog niet geteld
nav-badge-end = einde
nav-badge-terminated = afgesloten
nav-badge-not-terminated = niet afgesloten
nav-badge-master = master
nav-badge-node = Knooppunt { $p0 }
nav-badge-passes-through = geeft het net door
nav-badge-not-drawn = niet getekend
nav-badge-earth-connection = aardverbinding
list-none = geen
list-joined-comma = {", "}
list-joined-and = {" en "}
badge-stale = Verouderd
badge-failed = Mislukt
badge-done = Klaar
badge-cancelled = Geannuleerd
empty-jobs = Nog geen taken
empty-jobs-text = Exporten die u start verschijnen hier met hun voortgang.
empty-preview-text = De wijzigingen van een hernummering, een snelle oplossing of een import staan hier voordat u ze toepast.
empty-history-text = Uw wijzigingen verschijnen hier. Met Ongedaan maken gaat u er stap voor stap door terug.
empty-find-text = Probeer andere woorden, of zoek in meer velden en folio's.
empty-find-start = Zoeken in het project
empty-find-start-text = Typ wat u zoekt. De resultaten verschijnen hier.
empty-notifications-text = Meldingen over exporten, herstel en bewerkingen van veel objecten verschijnen hier.
empty-messages = Geen bevindingen
empty-messages-text = Project controleren toont hier de fouten en waarschuwingen van het project.
empty-nav-text = Wat u op de pagina's tekent, staat hier.
empty-nav-pages-text = Gebruik Nieuwe pagina om de eerste pagina van het project toe te voegen.
empty-nav-filter = Niets komt overeen met “{ $p0 }”
empty-nav-filter-text = Wijzig of wis het filter om elke rij te zien.
empty-nav-clear = Filter wissen
nav-no-row-starts = Geen rij van deze lijst begint met “{ $p0 }”. Klik eerst op de pagina om de toets daar te gebruiken.
empty-nav-pages = Nog geen pagina's
empty-nav-devices = Nog geen apparaten
empty-nav-connections = Nog geen verbindingen
empty-nav-strips = Nog geen klemmenstroken
empty-nav-cables = Nog geen kabels
empty-nav-cables-text = Selecteer de draden op een pagina en kies daarna Kabel.
empty-nav-plc-no-cpu = Nog geen CPU
empty-nav-plc-no-cpu-text = Er is geen CPU voor { $p0 }. Een PLC-module staat hier onder zijn station, dat ook de adressen bepaalt. Maak een station met Nieuw station…, of plaats een CPU met Tekenen ▸ Apparaat (zoek op CPU). De modules worden er dan aan toegevoegd.
empty-nav-plc = Nog geen PLC-stations of -modules
empty-nav-bus = Nog geen buspoorten
empty-nav-fluid = Nog geen slangen
empty-nav-tubes = Nog geen slangen
empty-nav-media = Nog geen media
empty-nav-air = Nog geen cilinders, grijpers of aandrijvingen
empty-nav-air-text = Teken op een fluïdumpagina een persluchtaansluiting en de cilinders die erdoor worden gevoed.
empty-nav-actuators = Nog geen cilinders, grijpers of aandrijvingen
empty-nav-potentials = Nog geen potentialen
empty-nav-ips = Nog geen onderbrekingspunten
empty-nav-structure = Nog geen structuuraanduidingen
empty-nav-parts = Nog geen artikelen in gebruik
empty-nav-blocks = Nog geen rapportblokken
badge-pending = Nog niet geteld
badge-waived = Vrijgesteld
badge-fix = Oplossen
badge-not-undoable = Niet ongedaan te maken
find-field-text = Tekst
find-text = Zoeken
find-replacement = Vervangen door
find-regex = Reguliere expressie
find-match-case = Hoofdlettergevoelig
find-whole-word = Heel woord
find-in-selection = In selectie
find-folios = Folio's (gescheiden door komma's)
find-run = Zoeken
find-replace-all = Alles vervangen
find-close = Sluiten
find-results = { $p0 ->
        [one] 1 resultaat
       *[other] { $p0 } resultaten
    }
find-no-results = Geen resultaten
find-truncated = Meer dan 10.000 resultaten. Verfijn de zoekopdracht.
find-stale = verouderd
find-replaced = { $p0 } vervangen. Zoek opnieuw om te vernieuwen.
find-updated-fewer = { $p0 ->
        [one] Voorbeeld bijgewerkt: 1 resultaat minder
       *[other] Voorbeeld bijgewerkt: { $p0 } resultaten minder
    }
find-updated-more = { $p0 ->
        [one] Voorbeeld bijgewerkt: 1 resultaat meer
       *[other] Voorbeeld bijgewerkt: { $p0 } resultaten meer
    }
find-updated-same = Voorbeeld bijgewerkt: dezelfde resultaten
find-not-replaced = niet vervangen: { $p0 }
# Een resultaatregel: het onderwerp, het veld en de tekst; ervoor de pagina en de cel, erna de vervanging of waarom
# niet vervangen.
find-hit = { $p0 } · { $p1 } · { $p2 }
find-hit-at = { $p0 } · { $p1 }
find-hit-replaced = { $p0 } -> { $p1 }
find-hit-not-replaced = { $p0 } ({ $p1 })
find-card-line = { $p0 } { $p0 ->
        [one] resultaat
       *[other] resultaten
    } op { $p1 } { $p1 ->
        [one] item
       *[other] items
    } · { $p2 } { $p2 ->
        [one] kenmerk
       *[other] kenmerken
    }, { $p3 } { $p3 ->
        [one] kruisverwijzingstekst
       *[other] kruisverwijzingsteksten
    }
chip-authored = ingevoerd
chip-inherited = overgenomen · { $p0 }
chip-derived = berekend · { $p0 }
chip-overridden = overschreven · { $p0 }
chip-frozen = vastgezet · { $p0 }
chip-library = bibliotheek · { $p0 }
chip-generated = gegenereerd door blok “{ $p0 }”
chip-varies = verschilt ({ $p0 })
chip-word-page = pagina
chip-word-inherited = overgenomen
chip-word-derived = berekend
chip-word-override = overschrijving
chip-word-frozen = vastgezet
chip-word-library = bibliotheek
chip-word-generated = gegenereerd
chip-word-varies = verschilt
chip-word-profile = profiel
chip-word-no-supply = geen voeding
chip-word-no-protection = geen beveiliging
chip-word-no-type = geen type
chip-word-potential = potentiaal
chip-word-pin = aansluiting
chip-word-output = uitgang
chip-word-supply = voeding
chip-word-point = punt
chip-word-cable = kabel
chip-word-default = standaard
nav-show-solenoid = { $p0 }, magneetspoel { $p1 }
table-nothing = Er kan geen cel worden toegepast.
table-no-row = geen rij
table-no-column = geen kolom
table-not-clearable = kan niet worden gewist
table-paste-too-large = te groot. Plak maximaal { $p0 } cellen van maximaal { $p1 } tekens.
table-paste-unclosed-quote = niet gesloten aanhalingsteken in rij { $p0 }
table-pattern-unclosed = niet gesloten accolade: een `{"{"}` heeft geen `{"}"}` (schrijf `{"{{"}` voor een letterlijke accolade)
table-pattern-stray-close = een `{"}"}` heeft geen openingsaccolade (schrijf `{"}}"}` voor een letterlijke accolade)
table-pattern-unknown = onbekende uitdrukking {"{"}{ $p0 }{"}"}: gebruik {"{"}n{"}"}, {"{"}n*2+1{"}"}, {"{"}n:02{"}"}, {"{"}col:<kolom>{"}"} of {"{"}prev{"}"}
table-pattern-number = het getal in {"{"}{ $p0 }{"}"} is te groot
table-pattern-column = onbekende kolom { $p0 } in {"{"}col:{ $p0 }{"}"}
table-row-overflow = de teller loopt over
table-row-negative = de teller is negatief
table-row-too-long = de tekst is langer dan 10000 tekens
table-preview-title = Voorbeeld: { $p0 } { $p1 } { $p2 } op { $p3 } { $p4 }
table-preview-invalid = { $p0 } · { $p1 } ongeldig
table-cell = cel
table-cells = cellen
table-import-title = { $p0 } importeren
table-import-nothing = Niets te importeren: het bestand komt overeen met het project.
table-import-counts = { $p0 }, { $p1 }, { $p2 }, { $p3 }, { $p4 }, { $p5 }
table-import-changed = { $p0 ->
        [one] 1 cel gewijzigd
       *[other] { $p0 } cellen gewijzigd
    }
table-import-kept = { $p0 ->
        [one] 1 cel behouden
       *[other] { $p0 } cellen behouden
    }
table-import-refused = { $p0 ->
        [one] 1 cel niet geaccepteerd
       *[other] { $p0 } cellen niet geaccepteerd
    }
table-import-unknown = { $p0 ->
        [one] 1 onbekende rij
       *[other] { $p0 } onbekende rijen
    }
table-import-missing = { $p0 ->
        [one] 1 rij niet in het bestand
       *[other] { $p0 } rijen niet in het bestand
    }
table-import-conflicts = { $p0 } conflicten
table-import-conflict-kept = 1 conflict: de waarde van het project blijft behouden
table-import-conflicts-kept = { $p0 } conflicten: de waarden van het project blijven behouden
table-import-conflict-taken = 1 conflict: de waarde uit het bestand wordt overgenomen
table-import-conflicts-taken = { $p0 } conflicten: de waarden uit het bestand worden overgenomen
table-import-cell = { $p0 } · { $p1 } · “{ $p2 }” → “{ $p3 }” · { $p4 }
table-import-cell-applied = Toepassen neemt de waarde uit het bestand over
table-import-cell-kept = behouden: alleen in het project gewijzigd
table-import-cell-conflict = conflict: de waarde van het project blijft behouden
table-import-cell-conflict-taken = conflict: Toepassen neemt de waarde uit het bestand over
table-import-cell-read-only = alleen-lezen
table-import-cell-refused = niet geaccepteerd
table-import-cells = Cellen
table-import-missing-rows = Rijen die niet in het bestand staan
table-toggle = Tabel
table-add-terminal = + Klem
table-add-terminal-tip = Voeg een klem in vóór de gekozen rij (Insert)
table-name = Tabel { $p0 }
table-columns = Kolommen
table-move-left-name = { $p0 } naar links
table-move-right-name = { $p0 } naar rechts
table-column-first = De kolom staat al vooraan
table-column-last = De kolom staat al achteraan
table-sort-by = Sorteren op { $p0 }
table-derived = Berekend, alleen-lezen
table-cell-row = , rij { $p0 } van { $p1 }
table-cell-read-only = , alleen-lezen
table-pattern-title = Patroon vullen
table-pattern-hint = Patroon
table-commit-all-hint = Ctrl+Enter vult alle { $p0 } gemarkeerde rijen.
table-pattern-values = Waarden: { $p0 }
table-resize = Kolom { $p0 } van breedte veranderen
# A soft hyphen (U+00AD, unseen) in a pane's name marks where the left rail may break it across two lines.
nav-title-devices = Apparaten
nav-title-connections = Verbindingen
nav-title-strips = Klemmen­stroken
nav-title-cables = Kabels
nav-title-plc = PLC
nav-title-plc-grid = PLC-tabel
nav-title-bus = Bus
nav-title-fluid = Fluïdum
nav-title-tubes = Slangentabel
nav-title-media = Mediumtabel
nav-title-air = Luchtverbruik en kracht
# A header of the Air consumption and force tab, which keeps the report's order (doc 11 §5.7).
table-air-order = In de volgorde van het rapport
# The line under the Air consumption and force tab's and the Tube table's grid: the first of the report's notes, every note in its tooltip.
table-notes = Opmerkingen ({ $p0 }): { $p1 }
nav-title-actuators = Actuatorentabel
nav-title-potentials = Potentialen
nav-title-ips = Onderbrekings­punten
nav-title-structure = Projectstructuur
nav-title-parts = Artikelen
nav-title-blocks = Rapport­blokken
nav-title-messages = Meldingen
nav-tree-name = Navigator { $p0 }
nav-mode-flat = Platte lijst
nav-mode-section = Per sectie
nav-sort-folio = Sorteren op folio
nav-sort-type = Sorteren op type
nav-badge-consumers = { $p0 ->
        [one] 1 verbruiker
       *[other] { $p0 } verbruikers
    }
nav-badge-cpu = CPU
nav-badge-head-station = kopstation
nav-badge-io-device = I/O-apparaat
nav-badge-valve-terminal = ventieleiland
nav-badge-io-link-master = IO-Link-master
nav-badge-drive = aandrijving
nav-badge-external-partner = externe partner
nav-badge-station = station
nav-filter-hint = Filter
badge-generated = gegenereerd
badge-not-printed = niet afgedrukt
badge-qet-grid = 2,65 mm
badge-current = huidig
nav-page-name = { $p0 } { $p1 }, pagina{ $p2 }
nav-node-name = { $p0 }, { $p1 }
table-sorted-ascending = { $p0 }, oplopend gesorteerd
table-sorted-descending = { $p0 }, aflopend gesorteerd
nav-title-macros = Macro's
nav-title-libraries = Bibliotheken
empty-nav-macros = Nog geen macro's
empty-nav-macros-text = Gebruik Opslaan als macro… in het menu Bewerken om een selectie in een bibliotheek te bewaren. De macro's in de bibliotheek staan hier.
empty-nav-libraries = Nog geen bibliotheken
nav-parts-lead = De artikelen die dit project gebruikt. Open Artikelen om artikelen te maken, te wijzigen en te beheren.
nav-libraries-lead = De bibliotheken en de kopieën in dit project. Open Artikelen om artikelen te maken, te wijzigen en te beheren.
nav-open-parts = Artikelen openen
badge-update-available = Update beschikbaar
badge-index-failed = Index mislukt
badge-profile-unreadable = PLC-profiel onleesbaar
badge-fits-function = Past bij de functie van { $p0 }
badge-same-category = Zelfde categorie
badge-clamps-unsized = klemmaten niet opgegeven
nav-badge-inherited = overgenomen
nav-badge-override = overschreven
pages-mode-section = Secties
pages-mode-flat = Platte lijst
structure-tb-new-function = + Functie (=)
structure-tb-new-location = + Locatie (+)
structure-tb-more-aspects = Meer aspecten
nav-title-unplaced = Ongeplaatste apparaten
empty-nav-unplaced = Nog geen paneellayout
empty-nav-unplaced-text = Apparaten staan hier zodra de locatie een kast heeft.
empty-nav-unplaced-done = Alle apparaten geplaatst
empty-nav-unplaced-done-text = Elk apparaat van { $p0 } is geplaatst.
list-continues-row = De lijst gaat verder op pagina { $p0 } ›
divider-place-note = Wordt afgedrukt zodra sectie { $p0 } een pagina bevat die wordt afgedrukt.
section-choice = { $p0 } – { $p1 }
toast-moved-pages = { $p0 } { $p0 ->
        [one] pagina
       *[other] pagina's
    } verplaatst. { $p1 } { $p1 ->
        [one] pagina kreeg een nieuw nummer
       *[other] pagina's kregen een nieuw nummer
    }.
toast-moved-sections = { $p0 } { $p0 ->
        [one] sectie
       *[other] secties
    } verplaatst. { $p1 } { $p1 ->
        [one] pagina kreeg een nieuw nummer
       *[other] pagina's kregen een nieuw nummer
    }.
empty-nav-terminals = Nog geen klemmen
empty-nav-terminals-text = Gebruik Tekenen ▸ Klem… om een klem te plaatsen. De klem komt in de klemmenstrook die u daar kiest.

# The strip editor's scope in the filter row.
nav-scope-strip = Strook: { $p0 }
nav-scope-clear = Alle klemmenstroken tonen
nav-plc-addresses = Adressen
nav-badge-manual = handmatig
nav-station-view = Stationweergave
nav-badge-not-drawn-tip = Nog niet op een pagina getekend, dus het kenmerk toont ? in plaats van het paginanummer. Teken het op een pagina om het kenmerk compleet te maken.
nav-guide = Handleiding openen
nav-badge-in-no-plc = in geen PLC
nav-badge-fix-all = Alles oplossen
chip-go-page = Naar pagina { $p0 }
chip-go-page-cell = Naar pagina { $p0 }, { $p1 }
chip-put-here = Hier zetten
list-columns-title = Lijstkolommen
list-rows-title = Eigen rijen
list-columns-table = Kolommen
list-columns-column = Kolom
list-columns-print = Afdrukken
list-columns-heading = Kop
list-columns-width = Breedte
list-columns-order = Volgorde
list-columns-kept = De keuze wordt bij deze lijst bewaard, en Lijst exporteren… gebruikt dezelfde kolommen. Nieuwe projecten krijgen de lijsten van hun bedrijfsstandaard.
list-rows-table = Rijen die niet in de projectgegevens staan, toegevoegd aan de rijen van de lijst. Lege rijen worden weggelaten.
list-rows-row = Rij
nav-badge-estimate = schatting
