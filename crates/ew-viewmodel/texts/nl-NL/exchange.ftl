# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in nl-NL: import, export, print, external changes and the exchange with other programs.
# Every key of the en-GB file of the same name, with the same arguments; a message missing here falls
# back to en-GB. Product and file names, rule IDs, command names, key caps, identifiers and units are not translated.

external-none = geen (maak er een met Project ▸ Inrichting ▸ Externe verwijzing…)
external-none-key = geen (maak er een met Project ▸ Inrichting ▸ Externe verwijzing…, { $p0 })
report-source-sql = SQL-rapport { $p0 }
# The export toast names its pages by kind.
export-pages-drawing = { $p0 ->
        [one] 1 tekeningpagina
       *[other] { $p0 } tekeningpagina's
    }
export-pages-divider = { $p0 ->
        [one] 1 scheidingspagina
       *[other] { $p0 } scheidingspagina's
    }
export-pages-report = { $p0 ->
        [one] 1 rapportpagina
       *[other] { $p0 } rapportpagina's
    }
print-title = Afdrukken
print-range = Bereik
print-range-all = Alles
print-range-current = Huidige pagina
print-range-selected = De geselecteerde pagina's
export-pdf-button = Exporteren…
print-range-sections = Secties
print-range-pages = Pagina's
print-section-row = Sectie { $p0 }: { $p1 }
print-paper = Papier
print-paper-sheet = Bladformaat
print-fit = Passend schalen
print-mono = Zwart-wit
print-preview = Voorbeeld
print-page-of = { $p0 } van { $p1 }
print-previous = Vorige
print-next = Volgende
print-first-page = Dit is de eerste pagina. Gebruik Volgende om verder te gaan.
print-last-page = Dit is de laatste pagina. Gebruik Vorige om terug te gaan.
print-button = Afdrukken…
print-viewer-button = In PDF-viewer openen
print-empty-title = Geen pagina's om af te drukken
print-empty-text = Vink een sectie aan of typ de pagina's die u wilt afdrukken
print-building = Afdrukset wordt opgebouwd… { $p0 } %
print-writing = Afdrukset wordt geschreven…
print-failed = De afdrukset kon niet worden opgebouwd: { $p0 }
print-pages-error = De pagina's konden niet worden gelezen. Typ folio's of bereiken, gescheiden door komma's.
print-pages-place = { $p0 } wordt niet afgedrukt omdat het rapport nog geen rijen heeft.
print-pages-divider-place = { $p0 } wordt niet afgedrukt omdat sectie { $p1 } nog geen pagina's heeft die worden afgedrukt.
print-unavailable = Afdrukken is in dit venster niet beschikbaar. Exporteer een PDF en druk die af vanuit uw PDF-viewer.
plc-export-title = Naar PLC-software exporteren
plc-count-stations = { $p0 ->
        [one] 1 station
       *[other] { $p0 } stations
    }
plc-count-modules = { $p0 ->
        [one] 1 module
       *[other] { $p0 } modules
    }
plc-count-channels = { $p0 ->
        [one] 1 kanaal
       *[other] { $p0 } kanalen
    }
plc-count-tags = { $p0 ->
        [one] 1 kenmerk
       *[other] { $p0 } kenmerken
    }
plc-count-by-address = { $p0 ->
        [one] 1 genoemd naar zijn adres
       *[other] { $p0 } genoemd naar hun adres
    }
plc-import-title = { $p0 } importeren
plc-import-summary = { $p0 } gewijzigd, { $p1 } in conflict, { $p2 } verwijderd, { $p3 } geparkeerd. Er verandert niets tot u toepast.
plc-import-tab-changed = Gewijzigd ({ $p0 })
plc-import-tab-conflicts = Conflicten ({ $p0 })
plc-import-tab-removed = Verwijderd ({ $p0 })
plc-import-tab-parking = Geparkeerd ({ $p0 })
plc-import-keep-ours = Waarde van het project houden
plc-import-take-theirs = Waarde uit het bestand gebruiken
plc-import-ambiguous = meerdere objecten passen
plc-import-unmatched = geen object past
plc-import-create = Ongeplaatst aanmaken
plc-import-complete = Het bestand is volledig. Verwijder wat er niet in staat
plc-import-sides = project: { $p0 } → bestand: { $p1 }
plc-import-no-value = niets
plc-import-empty = Niets op dit tabblad.
plc-import-row = { $p0 } · { $p1 }
plc-import-object = { $p0 } { $p1 }
external-records = { $p0 ->
        [one] 1 item
       *[other] { $p0 } items
    }
external-changes = { $p0 ->
        [one] 1 wijziging
       *[other] { $p0 } wijzigingen
    }
external-absent = (geen)
external-whole-record = Het hele item
external-deleted = verwijderd
external-changed = gewijzigd
external-present = aanwezig
external-title = Uw wijzigingen of die op schijf behouden?
external-text = { $p0 ->
        [one] Hier en op schijf gewijzigd: { $p1 }. Kies uw versie of die op schijf voordat u kunt opslaan
       *[other] Hier en op schijf gewijzigd: { $p1 }. Kies voor elk uw versie of die op schijf voordat u kunt opslaan
    }.
external-fields = { $p0 ->
        [one] 1 veld
       *[other] { $p0 } velden
    }
external-apply = Toepassen
external-all-mine = Alles van mij
external-all-theirs = Alles van schijf
external-later = Later beslissen
external-base = Basis
external-mine = Mijn versie
external-theirs = Versie op schijf
external-row = { $p0 } · { $p1 }
external-side = { $p0 }: { $p1 }

# The QElectroTech import card, its checkpoint confirmation and the front door's refusals.
import-card-title = { $p0 } importeren
import-card-does = Kies Project maken om een nieuw project te maken in de map { $p0 }, met { $p1 }, { $p2 } en { $p3 }.
import-card-verdict-clean = Alles in het bestand is geïmporteerd.
import-card-verdict-warnings = { $p0 ->
        [one] Het bestand is geïmporteerd. Controleer 1 punt. U kunt intussen doorwerken.
       *[other] Het bestand is geïmporteerd. Controleer { $p0 } punten. U kunt intussen doorwerken.
    }
import-card-verdict-errors = { $p0 ->
        [one] Het bestand is geïmporteerd, maar 1 punt moet worden hersteld voordat de tekeningen kloppen.
       *[other] Het bestand is geïmporteerd, maar { $p0 } punten moeten worden hersteld voordat de tekeningen kloppen.
    }
import-card-group-errors = Te herstellen
import-card-group-warnings = Te controleren
import-card-group-infos = Ter informatie
import-card-row = { $p0 } × { $p1 }
import-card-more-kinds = { $p0 ->
        [one] en nog 1 soort
       *[other] en nog { $p0 } soorten
    }
import-card-where = Als het nieuwe project wordt geopend, staat deze lijst in Controle ▸ Meldingen onder Migratierapport.
import-card-pages = { $p0 ->
        [one] 1 pagina
       *[other] { $p0 } pagina's
    }
import-map-rows = { $p0 ->
        [one] 1 rij
       *[other] { $p0 } rijen
    }
import-card-devices = { $p0 ->
        [one] 1 apparaat
       *[other] { $p0 } apparaten
    }
import-card-connections = { $p0 ->
        [one] 1 verbinding
       *[other] { $p0 } verbindingen
    }
# The import banner's count of the migration report's findings.
import-card-findings = { $p0 ->
        [one] 1 bevinding
       *[other] { $p0 } bevindingen
    }
import-confirm-create = Project maken
reimport-match-title = Opnieuw importeren in de eerdere import?
reimport-match-text = { $p0 } komt overeen met de eerdere import van { $p1 } ({ $p2 } % van de items).
reimport-match-accept = Opnieuw importeren
reimport-card-title = { $p0 } opnieuw importeren
reimport-card-summary = Herimport van { $p0 }: { $p1 } toegevoegd, { $p2 } gewijzigd in de bron, { $p3 } behouden met uw wijzigingen, { $p4 } aan beide kanten gewijzigd en behouden, { $p5 } verwijderd in de bron en behouden, { $p6 } ongewijzigd.
reimport-card-nothing = Niets opnieuw te importeren. Het bestand is niet gewijzigd sinds de laatste import.
reimport-card-nothing-kept = Niets opnieuw te importeren. Het bestand is niet gewijzigd sinds de laatste import. { $p0 } behouden met uw wijzigingen.
reimport-card-more = en nog { $p0 } wijzigingen
reimport-card-apply = Toepassen
reimport-row-added = Toegevoegd: { $p0 }
reimport-row-source = Gewijzigd in de bron: { $p0 }
reimport-row-both = Aan beide kanten gewijzigd, behouden: { $p0 }
reimport-row-removed = Verwijderd in de bron, behouden: { $p0 }
reimport-row-member = { $p0 }: hier “{ $p1 }”, in { $p2 } “{ $p3 }”
report-block-new-title = Nieuw rapportblok
eplan-macro-incomplete = Sommige macrorecords konden niet worden geconverteerd. Controleer de geometrie en wijs elke verbindingsrichting toe.
eplan-styles-review = Vergelijk de lijn- en tekststijlen met de oorspronkelijke macro.
eplan-generated-body = Deze omtrek is gegenereerd uit artikelverbindingen. Het is niet de oorspronkelijke EPLAN-tekening.
eplan-function-review = Controleer de gegenereerde functiedefinitie en aansluitingstoewijzing vóór gebruik.
eplan-archive-skipped = Sommige bestanden in het archief bevatten geen ondersteunde symbooltekening en zijn niet geïmporteerd.
eplan-slk-subset = Variant A is uit een SLK-bibliotheek geïmporteerd. ElektraWatt genereert de andere oriëntaties. Controleer de tekening voor gebruik.
eplan-slk-pins-review = De aansluitpunten konden niet worden gelezen. Voeg alle elektrische verbindingen toe en controleer ze voor gebruik.
eplan-style-review = Tekenstijlen zijn naar de standaardlijnstijl omgezet. Controleer lijndiktes, vullingen en tekst.

eplan-slk-graphics-incomplete = Sommige bibliotheekelementen konden niet worden omgezet. Vergelijk de tekening voor gebruik met de bron.
eplan-title = { $p0 } importeren
eplan-terms-title = Voorwaarden van het EPLAN Data Portal
eplan-terms-text = De voorwaarden van het EPLAN Data Portal beperken het gebruik van daar gedownloade gegevens tot EPLAN-producten. Controleer of uw voorwaarden dit gebruik toestaan. De download van de fabrikant zelf is de betere bron.
eplan-terms-local = ElektraWatt leest het bestand alleen van uw schijf. Het downloadt of deelt nooit artikelgegevens. Bij elk artikel worden het bestand en de SHA-256 ervan vastgelegd.
eplan-continue = Doorgaan
eplan-report-text = { $p0 } is een EPLAN-rapport. Het wordt geïmporteerd als een nieuw project zonder tekeningen.
eplan-report-none = Geen koppeling past bij de kolommen van dit bestand. Koppel de kolommen zelf, of importeer het bestand als artikeltabel.
eplan-report-devices = Importeren als apparatenlijst
eplan-report-terminals = Importeren als klemmenschema
eplan-report-connections = Importeren als verbindingenlijst
eplan-report-saved = { $p0 }, met uw opgeslagen koppeling
eplan-report-map = De kolommen koppelen…
eplan-report-parts = Importeren als artikeltabel
eplan-map-intro = Kies wat elke kolom van { $p0 } in het EPLAN-rapport is. De koppeling wordt bewaard voor het volgende bestand van dit rapport.
eplan-map-list = Rapport
eplan-target-devices = Apparatenlijst
eplan-target-terminals = Klemmenschema
eplan-target-connections = Verbindingenlijst
plc-count-addresses = { $p0 ->
        [one] 1 kanaaladres
       *[other] { $p0 } kanaaladressen
    }
