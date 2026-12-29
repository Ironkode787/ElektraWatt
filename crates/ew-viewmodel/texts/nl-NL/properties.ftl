# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in nl-NL: the Properties pane, text styles and the title block. Every key of the en-GB file
# of the same name, with the same arguments; a message missing here falls back to en-GB. Product and file names, rule
# IDs, command names, key caps, identifiers and units are not translated.

props-refused-read-only = Deze rij kan niet worden bewerkt: { $p0 }.
props-refused-identity = Deze rij identificeert het item en kan dus niet worden bewerkt.
props-refused-action = Deze rij wordt gewijzigd met { $p0 }.
props-refused-command = Deze rij wordt gewijzigd door { $p0 }.
props-refused-no-command = Deze waarde wordt automatisch ingesteld als het item wordt gemaakt, getekend of geïmporteerd. U kunt de waarde hier niet bewerken.
props-filter-hint = Eigenschappen filteren
props-finding-tip = { $p0 }: { $p1 }
props-shared-name = { $p0 } ({ $p1 })
props-findings-count = { $p0 } { $p1 }
props-findings-pending = { $p0 ->
        [one] 1 bevinding, nog niet geteld
       *[other] { $p0 } bevindingen, nog niet geteld
    }
props-findings-chip = { $p0 }: { $p1 }
props-action-edit = Bewerken
props-action-clear = Wissen
props-action-override = Overschrijven
props-action-reset = Terug naar berekend
props-action-freeze = Vastzetten
props-action-unfreeze = Losmaken
props-action-make-variable = Variabel maken
props-action-next-free-address = Volgende vrije adres
props-action-go-to-source = Naar de bron
props-set-by-cable = Dit wordt bepaald door het artikel of type van kabel { $p0 }. Wijzig het bij de kabel.
props-change-at-cable = Wijzigen bij kabel { $p0 }
props-action-cp-used = Markeren als gebruikt
props-action-choose-plug = Blindstop kiezen…
props-action-open-port = Poort openen
props-cp-unused = { $p0 } · niet gebruikt
props-part-row-empty = Artikel toewijzen…
props-cp-rename-title = Aansluitpunt { $p0 } hernoemen
props-cp-rename-field = Aanduiding
props-cp-rename-hint = Laat leeg om terug te zetten naar de standaardaanduiding.
props-ro-generated = { $p0 } wordt gegenereerd door het rapportblok
props-ro-identity = identiteit
props-ro-action = gewijzigd met { $p0 }
props-ro-command = gewijzigd door { $p0 }
props-ro-human-only = heeft invloed op de controleresultaten, alleen te wijzigen in { $p0 }
props-ro-no-command = automatisch ingesteld als het item wordt gemaakt, getekend of geïmporteerd
props-refused-on = op { $p0 }: { $p1 }
props-target-n = doel { $p0 }
props-gone = Het item bestaat niet meer
props-a-record = een item
props-options = Opties van { $p0 }
props-gone-title = Object bestaat niet meer
props-none = Geen gemeenschappelijke velden. De selectie bevat { $p0 }.
props-header-many = { $p0 } { $p1 }
props-section-network-port = Netwerkpoort { $p0 }
# The topics of the Properties faces (doc 16 §6.1): each one line, open or closed; closed, it shows its values.
props-topic-sensors = Sensoren
props-topic-duty = Bedrijfsgegevens
props-topic-network-port = Netwerkpoort
props-topic-parts = Artikelgebruik
props-topic-technical = Technische gegevens
props-topic-on-page = Op de pagina
# The potential a wire or an interruption point lies on, by its name ("Potential L1").
props-topic-potential = Potentiaal { $p0 }
# Onder de Spanning van een potentiaal zolang die de focus heeft: voor L1, L2 en L3, en voor elk ander type.
props-example-voltage-phases = Tussen de fasen, zoals 400 V AC.
props-example-voltage = Zoals 230 V AC of 24 V DC.
props-topic-medium = Medium { $p0 }
props-topic-ends = Uiteinden
props-topic-wire-type = Draadsoort
props-topic-way = Route
props-topic-sheet = Blad
props-topic-sorting = Sorteren en groeperen
props-topic-added-rows = Eigen rijen
props-topic-people = Personen en data
props-topic-drawing = Tekening
props-topic-standards = Normen
props-topic-supply = Voeding
props-topic-workshop = Werkplaats
props-topic-fill = Vulling
props-topic-fixing-holes = Bevestigingsgaten
props-topic-holes = Gaten
props-topic-ways = Routes
props-topic-advanced = Geavanceerd
# A closed topic that names no values for its line: how many rows it holds.
props-topic-rows = { $p0 ->
        [one] 1 rij
       *[other] { $p0 } rijen
    }
# A closed topic whose summary rows are all empty.
props-topic-not-set = niet ingesteld
# The header's filter icon and its field, which stands in place of the fact line.
props-filter-show = Eigenschappen filteren (Ctrl+F)
# The header's menu of further actions.
props-header-menu = Meer acties
props-empty = Niets te tonen
props-member-varies = Dit veld verschilt tussen de geselecteerde items. Stel eerst de hele waarde in.
props-cannot-compose = Deze waarde kan hier niet worden ingesteld
props-cannot-freeze = Er is geen nummer om vast te zetten
props-changed-meanwhile = intussen gewijzigd. Bewerk het opnieuw.
props-varies = ‹verschilt› ({ $p0 })
props-position = x { $p0 } y { $p1 } mm
props-position-cell = { $p0 } · x { $p1 } y { $p2 } mm
props-notes = Opmerking: { $p0 }
props-items = { $p0 ->
        [one] 1 item
       *[other] { $p0 } items
    }
props-yes = ja
props-no = nee
props-fluid-line = Slang ({ $p0 })
props-wire-unnumbered = Draad zonder nummer
props-neutral = Neutraal
props-tag-proposal = { $p0 }. Gebruik { $p1 } om het te accepteren.
props-use-tag = { $p0 } gebruiken
props-join-tag = Bij { $p0 } voegen
props-join-proposal = { $p0 } bestaat. Als hulpcontact erbij voegen?
props-join-slot-proposal = { $p0 } heeft een niet getekende { $p1 }. Dit symbool daarvoor gebruiken?
props-join-misfit = { $p0 } heeft geen vrije functie die bij dit symbool past. Vrij op { $p0 }: { $p1 }. Dit symbool: { $p2 }.
props-join-misfit-none = niets
props-solenoid-not-drawn = niet getekend: tekenen…
props-solenoid-of = Magneetspoel { $p0 } van { $p1 }
props-solenoid-terminal = aangestuurd door uitgang { $p0 } van { $p1 } in het ventieleiland, geen bedrading nodig
props-solenoid-terminal-unbound = aangestuurd door een uitgang van { $p0 } in het ventieleiland, geen bedrading nodig. Er is nog geen uitgang toegewezen.
props-solenoid-pin = pen { $p0 } van de stekker van { $p1 } op { $p2 }
props-solenoid-pin-undrawn = pen { $p0 } van de stekker van { $p1 }. De stekker is nog niet getekend: tekenen…
props-plug-not-drawn = niet getekend: tekenen…
titleblock-title = Titelblokvelden
titleblock-project-description = Projectomschrijving
titleblock-revision = Revisie
titleblock-checked = Gecontroleerd
titleblock-author = Getekend
titleblock-note-fixed = Vaste teksten in het titelbloksjabloon van deze pagina worden afgedrukt zoals ze in het sjabloon staan. U kunt ze hier niet bewerken.
titleblock-note-checked = Gecontroleerd toont wie de huidige revisie goedkeurt. Gebruik { $p0 } op het tabblad { $p1 }.
titleblock-note-author-person = Getekend staat niet in dit formulier. De auteur van de revisie wordt in het venster ingesteld. Tot dan wordt de naam bij Getekend in Projecteigenschappen afgedrukt.
titleblock-revision-note = Voer een label in de notatie van het project in, zoals { $p0 }, of een eigen woord. Stel de notatie in bij { $p1 } ▸ { $p2 }.
props-show-advanced = Geavanceerd tonen ({ $p0 })
props-hide-advanced = Geavanceerd verbergen ({ $p0 })
props-row-menu = Acties van { $p0 }
props-empty-value = —
props-offer-lists-frame = Het kader van elke lijst wijzigen in Projecteigenschappen
props-offer-on-output = { $p0 } op het tabblad Uitvoer

# The project's edited date is set by the save.
props-ro-on-save = wordt ingevuld wanneer het project wordt opgeslagen
titleblock-note-edited = { $p0 }: { $p1 }. Wordt ingevuld wanneer het project wordt opgeslagen.
titleblock-note-edited-none = { $p0 }: wordt ingevuld wanneer het project wordt opgeslagen.
props-tip-make-variable = Maakt van deze waarde een variabele van een macro. Elke waardeset van de macro heeft een eigen waarde, die wordt gebruikt als de macro wordt geplaatst (Opslaan als macro…). Gebruik voor een tijdelijk artikel Type nog onbekend….

# Wat een apparaat is, onder de titel van Eigenschappen.
props-what = { $p0 } · { $p1 }
props-port-no-medium = geen medium
props-plc-none = niet in een PLC: aan PLC toevoegen…
props-plc-new = Nieuwe PLC…
props-plc-unknown = Er is geen PLC met de naam { $p0 }. Kies er een uit de lijst.
props-section-unknown = Er is geen sectie { $p0 }. Kies het voorwerk of een sectie uit de lijst.
text-styles-sample-data = Motor 1,5 kW
text-styles-sample-title = Schakelkast
text-styles-sample-text = Tekst 123
text-styles-typeface-title = Standaardlettertype
text-styles-typeface-bundled = Noto Sans, ingebouwd
text-styles-typeface-loaded = { $p0 } ({ $p1 }), een lettertypebestand in het project
text-styles-typeface-missing = Noto Sans: het lettertypebestand { $p0 } ontbreekt in het project. Kies het bestand opnieuw.
text-styles-typeface-unusable = Noto Sans: het lettertypebestand { $p0 } kan niet worden gelezen. Kies een ander bestand.
text-styles-typeface-note = Uw eigen lettertypebestand wordt gebruikt voor alle teksten in het standaardlettertype, in de PDF, de DXF en op het scherm. Het project bevat het hele bestand. Deel het project dus alleen met wie dat volgens de licentie van het lettertype mag gebruiken.
text-styles-typeface-choose = Lettertypebestand kiezen…
text-styles-typeface-clear = Noto Sans gebruiken
text-styles-typeface-standard = Het project gebruikt al Noto Sans
text-styles-link = Stijl: { $p0 } · Stijlen wijzigen…
text-styles-title = Tekststijlen
text-styles-text = De hoogte is de hoogte van een hoofdletter op papier. Een wijziging is meteen zichtbaar in de tekening en is één stap in Ongedaan maken. Een bussymbool dat uit een artikel is getekend, wordt met de teksten groter of kleiner, en de buslijnen schuiven mee.
text-styles-faces-note = Alleen de ingebouwde lettertypen zijn beschikbaar, niet de lettertypen op uw computer. Zo ziet een tekening er op elke computer hetzelfde uit. Voor het standaardlettertype kunt u hierboven een eigen lettertypebestand kiezen.
text-styles-standard = Standaardhoogten
text-styles-reset-all = Alles terugzetten
text-styles-reset = Terugzetten
text-styles-reset-tip = De hoogte, het lettertype en de dikte terugzetten op de standaard van een nieuw project
text-styles-reset-new = De stijl heeft al de standaardwaarden van een nieuw project
text-styles-bold-letter = V
text-styles-bold = Vet
text-styles-typeface = Lettertype
text-styles-height = De hoogte van een hoofdletter in mm. Voer een waarde in, of kies ernaast een standaardhoogte.
text-styles-standard-heights = Standaardhoogten
text-styles-group-devices = Apparaten
text-styles-group-wires = Draden en kabels
text-styles-group-terminals = Klemmen
text-styles-group-page = Pagina
text-styles-group-cover = Voorblad en secties
text-styles-bold-none = Dit lettertype heeft geen vette letters. De stijl wordt normaal afgedrukt.
text-styles-small = Wordt { $p0 } mm hoog afgedrukt. Dat is te klein om op papier te lezen. Het minimum is { $p1 } mm.
text-styles-prints-tag-main = Kenmerken van apparaten bij symbolen, kabelkenmerken, bijschriften van apparaatkaders
text-styles-prints-data-small = Functieteksten, artikelnummers, PLC-adressen, het type van een kabel
text-styles-prints-cp-small = De nummers bij de aansluitpunten van een symbool, zoals 13 en A1
text-styles-prints-pin = Stekkerpennen, de datums in het titelblok
text-styles-prints-xref-device = Contactbeelden, paginaverwijzingen, de mededeling in een ouder titelblok
text-styles-prints-marker = Draadnummers, de aders naast de markering van een kabel
text-styles-prints-terminal = Het nummer naast elke klem van een klemmenstrook
text-styles-prints-titleblock-notice = De mededeling in het titelblok en op het voorblad
text-styles-prints-text-normal = Vrije teksten, tabelregels, de waarden van het titelblok
text-styles-prints-field-label = Teksten in uw eigen kaders en symbolen die deze stijl gebruiken
text-styles-prints-box-title = De titelbalk van een tabel op een pagina, zoals Artikelgegevens
text-styles-prints-cover-table = De titels van de tabellen op het voorblad
text-styles-prints-cover-title = De titel van het project op het voorblad
text-styles-prints-cover-subtitle = De regel onder de titel op het voorblad
text-styles-prints-section-id = Grote vette teksten van uw eigen kaders, zoals het nummer van een sectiepagina
text-styles-prints-section-subtitle = Grote teksten van uw eigen kaders, zoals de titel van een sectiepagina
text-styles-prints-own = Teksten die deze stijl gebruiken, uit een import of uit uw eigen symbolen
text-styles-note-set = { $p0 }: { $p1 } mm, { $p2 }.
text-styles-note-reset = { $p0 } is teruggezet op de standaard van een nieuw project.
text-styles-note-reset-all = Alle stijlen zijn teruggezet op de standaard van een nieuw project.
text-styles-note-standard = Alle hoogten zijn teruggezet op die van een nieuw project. De lettertypen en vet zijn niet gewijzigd.
props-template-not-listed = een bedrijfsstandaard die niet in uw lijst staat
props-designer = Getekend
titleblock-prints-in = Wordt afgedrukt in het vak “{ $p0 }”.
props-frames-default = Standaard: { $p0 }
props-frames-type = { $p0 }: { $p1 }
titleblock-own-field = Eigen veld
titleblock-own-page = Eigen veld, één waarde per pagina.
titleblock-own-project = Eigen veld, één waarde voor het project.
