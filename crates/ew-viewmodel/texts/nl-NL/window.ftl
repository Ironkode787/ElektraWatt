# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in nl-NL: the window's frame: the command bar, the rail, the panes and tabs, the status bar,
# the bars of the panes, the View settings and the messages of a script. Every key of the en-GB file of the same name,
# with the same arguments; a message missing here falls back to en-GB. Product and file names, rule IDs, command
# names, key caps, identifiers and units are not translated.

# A UI scale in per cent.
scale = { $p0 } %
min-font-off = Uit
min-font-pt = { $p0 } pt
status-handle-moves-up-down = Deze greep gaat alleen omhoog en omlaag. Druk op ↑ of ↓.
status-handle-moves-sideways = Deze greep gaat alleen naar links en rechts. Druk op ← of →.
status-handle-cannot-move = De greep kan niet in die richting bewegen. De uiteinden van de draad blijven op hun aansluitpunten en de hoeken blijven haaks.
status-drawing = { $p0 } · { $p1 }
status-box = { $p0 } · { $p1 } · de kast: { $p2 ->
    [one] { $p2 } aansluiting
   *[other] { $p2 } aansluitingen
    }
status-part-changed = gewijzigd, niet opgeslagen
status-part-saved = opgeslagen
status-handle-refused = De greep is niet verschoven: { $p0 }
bar-supply = Voeding
status-cursor = x { $p0 } y { $p1 } mm
status-zoom = { $p0 } %

status-grid-mm = { $p0 } mm
status-grid-off = Raster uit
message-no-canvas = De pagina kan niet worden getoond: { $p0 }
bar-properties = Eigenschappen
bar-structure = Structuur

bar-move-up = Omhoog
bar-move-down = Omlaag
bar-go-to = Ga naar
bar-follow-reference = Verwijzing volgen
bar-device = Apparaat
bar-new-symbol = Nieuw symbool
new-symbol-like-last = Zoals het vorige · { $p0 }
new-symbol-like-last-none = Zoals het vorige
new-symbol-like-selected = Zoals het geselecteerde · { $p0 }
new-symbol-like-selected-none = Zoals het geselecteerde
new-symbol-in-hand = Verder met de tekening onder handen · { $p0 }
new-symbol-in-hand-none = Verder met de tekening onder handen
bar-parts = Artikelen
bar-terminal = Klem
bar-marker = Aanduiding
bar-wire = Draad
bar-interruption = Onderbreking
bar-rotate = Draaien
bar-mirror = Spiegelen
bar-renumber = Hernummeren
renumber-menu-devices = Apparaten…
renumber-menu-wires = Draden…
bar-navigators = Navigators
bar-workspaces = Werkruimten
commandbar-name = Opdrachtbalk
commandbar-tabs = Opdrachttabs
commandbar-app = ElektraWatt
commandbar-menu = Menu
commandbar-search = Opdracht of apparaat zoeken
commandbar-search-key = Ctrl K
commandbar-more = Meer
commandbar-variants = Varianten
zoom-control = Zoom
message-no-snapshot = De momentopname heeft de paginarenderer nodig, maar deze uitvoerder heeft die niet.
message-expected-refusal = een weigering verwacht, maar de stap is geaccepteerd
message-expect-refused-inner = script.expect_refused heeft `action` nodig, een actie-ID, en `params` als object
message-expected-failure = een mislukking verwacht, maar de stap is niet mislukt
message-expect-failed-inner = script.expect_failed heeft `action` nodig, een actie-ID anders dan script.expect_refused en script.expect_failed, en `params` als object
window-title = { $p0 } - ElektraWatt
window-title-start = ElektraWatt
status-hint-start = Geen project open
status-page = { $p0 } ({ $p1 } van { $p2 })
status-saved = opgeslagen
status-unsaved = *
status-read-only = alleen-lezen: { $p0 }
status-language = NL
workspace-schematic = Schema
workspace-plc = PLC
workspace-fluid = Fluïdtechniek
language-en = English
language-nl = Nederlands
theme-system = Systeem volgen
theme-light = Licht
theme-dark = Donker
theme-hc-dark = Hoog contrast, donker
theme-hc-light = Hoog contrast, licht
density-comfortable = Ruim
density-compact = Compact
pane-pages = Pagina's
pane-page-view = Paginaweergave
pane-start-side = Startpagina, zijkolom
pane-flow = Deze stap
pane-status-bar = Statusbalk
pane-parts-list = Lijst van artikelen
pane-parts-sheet = Blad van het artikel
pane-editor-outline = Overzicht van het symbool
pane-editor-drawing = Symbooltekening
pane-editor-properties = Symbooleigenschappen
pane-properties = Eigenschappen
bar-lists-parts = Stuklijst
bar-lists-order = Bestellijst
bar-lists-wire-table = Aderkleuren en doorsneden
bar-lists-wires = Draadlijst
bar-package = Pakket
bar-lists-assembly = Montagelijsten
bar-lists-cut = Afkortlijst
bar-lists-consumables = Verbruiksmaterialen
pane-jobs = Taken
status-notifications = Notificaties { $p0 }
status-job = { $p0 } { $p1 } %
status-job-phase = { $p0 }: { $p1 }
filter-clear = Het filter wissen
pane-find = Zoeken en vervangen
status-tip-zoom = Het wiel zoomt rond de aanwijzer. Shift+wiel schuift opzij. Sleep met de middelste knop, of met Spatie ingedrukt, om te schuiven. { $p0 } toont de hele pagina. Gebruik Beeld ▸ Muiswiel schuift het tekenvlak om met het wiel te schuiven.
status-tip-zoom-scrolls = Het wiel schuift. Ctrl+wiel zoomt rond de aanwijzer. Sleep met de middelste knop, of met Spatie ingedrukt, om te schuiven. { $p0 } toont de hele pagina.
bar-draw-plug = Stekker tekenen
bar-plug-ports = Poorten afdoppen
bar-add-sensors = Sensoren
bar-actuators = Actuatoren
dock-all-tabs = Alle tabbladen
dock-close = Het onderste dok sluiten
dock-heading-drag = Sleep om dit paneel te verplaatsen
chips-label = Niet op deze pagina:
tab-title = { $p0 } { $p1 }
tab-close-name = { $p0 } sluiten
status-cursor-cell = { $p0 } · x { $p1 } y { $p2 } mm
status-hint-link = Klik om naar { $p0 } te gaan
status-hint-follow = Klik of druk op { $p1 } om naar { $p0 } te gaan
status-hint-draw = Klik of { $p0 }: tekenen
status-hint-follow-none = Klik of gebruik Pagina ▸ Kruisverwijzing volgen om naar { $p0 } te gaan
status-hint-link-external = Koppeling naar een ander project
pane-preview = Voorbeeld
pane-history = Geschiedenis
status-put-away-undo = Ongedaan maken heeft alleen verwijderd wat aan de aanwijzer hing. Gebruik nogmaals Ongedaan maken om de laatste stap ongedaan te maken.
status-put-away-redo = Opnieuw heeft alleen verwijderd wat aan de aanwijzer hing. Gebruik nogmaals Opnieuw om de volgende stap opnieuw uit te voeren.
rail-project = Project
rail-symbols = Symboolkiezer
rail-parts = Apparaatkiezer
rail-pages = Pagina's
rail-devices = Apparaten
rail-views = Pagina's of apparaten
rail-badge-updates = { $p0 ->
        [one] { $p1 }, 1 update beschikbaar
       *[other] { $p1 }, { $p0 } updates beschikbaar
    }
status-ready = Gereed
# The state field after Help ▸ Tutorials without an installed guide.
status-guide-missing = De handleiding is niet met deze kopie van het programma geïnstalleerd
status-selected = { $p0 } geselecteerd
status-findings-errors = { $p0 ->
        [one] 1 fout
       *[other] { $p0 } fouten
    }
status-findings-warnings = { $p0 ->
        [one] 1 waarschuwing
       *[other] { $p0 } waarschuwingen
    }
status-findings-infos = { $p0 ->
        [one] 1 info
       *[other] { $p0 } info's
    }
status-findings-pending = { $p0 ->
        [one] 1 nog niet geteld op deze pagina
       *[other] { $p0 } nog niet geteld op deze pagina
    }
status-renderer-why = Het tekenvlak wordt door de CPU getekend
status-bar-saved = Opgeslagen
status-bar-unsaved = Niet-opgeslagen wijzigingen
status-bar-not-taken = { $p0 ->
        [one] 1 tekst niet overgenomen
       *[other] { $p0 } teksten niet overgenomen
    }
status-revision-released = { $p0 } vrijgegeven { $p1 }
status-revision-released-undated = { $p0 } vrijgegeven
status-revision-open = { $p0 } open
status-revision-approved = { $p0 } goedgekeurd
status-revision-unknown = { $p0 } · een status uit een nieuwere versie
status-revision-unchanged = { $p0 } · geen pagina gewijzigd sinds { $p1 }
status-revision-changed = { $p0 ->
        [one] { $p1 } · 1 pagina gewijzigd sinds { $p2 }
       *[other] { $p1 } · { $p0 } pagina's gewijzigd sinds { $p2 }
    }
status-revision-tip = De projectrevisie. Klik om alle revisies met datum en wijzigingen te tonen.
splitter-name = { $p0 } en { $p1 } van grootte veranderen
bar-rail = Rail
bar-duct = Kabelgoot
bar-auto-fill = Rail vullen
tab-title-list-page = { $p0 } · pagina { $p1 } van { $p2 }
bar-enclosure = Kast
language-name = Nederlands
pane-glossary = Woordenlijst
status-driver-missing = Samenvoegdriver niet ingesteld
status-driver-tip = Stel de samenvoegdriver in, zodat git de projectbestanden per record samenvoegt
bar-cable = Kabel
bar-wire-numbers = Draadnummers
bar-report = Rapport
bar-revision-set-author = Auteur instellen
bar-revision-approve = Goedkeuren
bar-revision-release = Vrijgeven

# A card that waits for Apply, in the status bar and on the Preview tab.
status-waiting = { $p0 ->
        [one] 1 wijziging nog niet toegepast
       *[other] { $p0 } wijzigingen nog niet toegepast
    }
status-waiting-open = Er staat een voorbeeld open
status-waiting-tip = Toon het voorbeeld om de wijzigingen toe te passen
bar-new-station = Nieuw station
bar-rack = Rek
bar-attach-cards = Modules bevestigen
bar-plc-export = Export naar PLC
bar-plc-import = Import uit PLC
bar-addresses = Adressen
bar-addresses-at-terminals = Adressen bij klemmen
bar-instrument-list = Instrumentenlijst
bar-bus-page = Nieuwe buspagina
bar-fluid-page = Fluïdumpagina
bar-fluid-symbol = Fluïdumsymbool
bar-fluid-part-new = Nieuw artikel
bar-guide = Handleiding
commandbar-workspaces = Werkruimte
status-panel-front = Het paneel { $p0 } stond al open. Het staat nu vooraan.
bar-plc-module-replace = Vervangen
bar-plc-module-remove = Verwijderen
bar-plc-module-draw = Op pagina tekenen
bar-plc-module-move = Naar andere pagina
bar-plc-module-goto = Naar pagina
bar-plc-module-place = Hier plaatsen
bar-plc-module-left = Naar links
bar-plc-module-right = Naar rechts

# New project, the templates and the check level.
window-title-template = Bedrijfsstandaard: { $p0 } - ElektraWatt
bar-templates = Bedrijfsstandaarden
bar-save-as-template = Opslaan als bedrijfsstandaard
bar-check-level = Controleniveau

# Tekststijlen (Project ▸ Tekststijlen…).
bar-text-styles = Tekststijlen

# F1 opent de uitleg bij wat onder de hand ligt; de statusbalk zegt wat het opent.
status-help = F1: { $p0 }

# Een naam met zijn sneltoets, in een tooltip ("Terug (Alt+Links)").
name-with-key = { $p0 } ({ $p1 })
# Een knop die niet kan, in zijn tooltip: zijn naam, dan waarom.
name-refused = { $p0 }: { $p1 }
# Een naam met hoeveel hij bevat ("Tags (11)").
name-with-count = { $p0 } ({ $p1 })
# Een uitgeschakelde regel van het palet zoals een voorlezer hem noemt: het label, dan waarom.
palette-entry-refused = { $p0 }. { $p1 }
# De toegankelijke naam van de punt naast een opdracht.
commandbar-variants-of = Varianten van { $p0 }
# De regel van een stap bij de eerste start: het nummer, hoeveel er zijn, en de titel.
firstrun-step = { $p0 } / { $p1 }: { $p2 }
# De toegankelijke naam van het naamveld van een rij in een navigator.
navigator-rename-row = { $p0 } hernoemen
# De kop van een taak: wat voor taak, en wat hij maakt.
job-name = { $p0 } { $p1 }
# De cel "waar" van de sneltoetsen met wat ze opmerkt ("Tekenblad · Gewijzigd").
keymap-where-note = { $p0 } · { $p1 }
# Een geweigerde toets: de toets, dan de actie waarvoor hij was.
keymap-chord-action = { $p0 } ({ $p1 })
# De toegankelijke naam van een ongedaan gemaakte stap in de geschiedenis.
history-entry-redo = { $p0 }, { $p1 }
# De regel van een gewijzigd record: het woord van de wijziging, de soort, het label en de gewijzigde velden tussen haakjes.
preview-change-line = { $p0 } { $p1 } { $p2 }{ $p3 }
# De toegankelijke naam van een tabelcel: de kolom en de tekst; bij een handmatig adres dat het handmatig is.
table-cell-name = { $p0 } { $p1 }
table-cell-manual = { $p0 }, { $p1 }
# De strook van een kaart in de lijst: de titel en de samenvatting.
card-strip = { $p0 } · { $p1 }

## The file dialogs of Rework list…

prompt-open-archive-title = Vergelijken met een archief
prompt-save-rework-title = De wijzigingslijst exporteren
prompt-rework-name = wijzigingslijst.xlsx
prompt-label-folder-title = De map voor de labelbestanden
prompt-package-title = Het pakket voor de werkplaats
