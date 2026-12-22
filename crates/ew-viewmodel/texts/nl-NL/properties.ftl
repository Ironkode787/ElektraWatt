# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in nl-NL: the Properties pane, text styles and the title block. Every key of the en-GB file
# of the same name, with the same arguments; a message missing here falls back to en-GB. Product and file names, rule
# IDs, command names, key caps, identifiers and units are not translated.

props-refused-read-only = Deze rij kan niet worden bewerkt: { $p0 }.
props-refused-identity = Deze rij identificeert het element en kan dus niet worden bewerkt.
props-refused-action = Deze rij wordt gewijzigd met { $p0 }.
props-refused-command = Deze rij wordt gewijzigd door { $p0 }.
props-refused-no-command = Deze waarde zet het programma zoals het element is gemaakt, getekend of geïmporteerd; u typt haar hier niet.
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
props-set-by-cable = De kabel { $p0 } bepaalt dit met zijn artikel of type; wijzig het bij de kabel.
props-change-at-cable = Wijzigen bij kabel { $p0 }
props-action-cp-used = Markeren als gebruikt
props-action-choose-plug = Blindstop kiezen…
props-action-open-port = Poort openen
props-cp-unused = { $p0 } · niet gebruikt
props-part-row-empty = Artikel toewijzen…
props-cp-rename-title = Aansluitpunt { $p0 } hernoemen
props-cp-rename-field = Codering
props-cp-rename-hint = Laat leeg om terug te zetten naar de standaardcodering.
props-ro-generated = { $p0 } wordt gegenereerd door het rapportblok
props-ro-identity = identiteit
props-ro-action = gewijzigd met { $p0 }
props-ro-command = gewijzigd door { $p0 }
props-ro-human-only = alleen personen: bepaalt de uitkomst van controles; wijzig het in { $p0 }
props-ro-no-command = gezet door het programma zoals het element is gemaakt, getekend of geïmporteerd
props-refused-on = op { $p0 }: { $p1 }
props-target-n = doel { $p0 }
props-gone = Het item bestaat niet meer
props-a-record = een item
props-options = Opties van { $p0 }
props-gone-title = Object bestaat niet meer
props-none = Geen gemeenschappelijke velden: de selectie bevat { $p0 }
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
props-topic-way = Loop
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
props-topic-ways = Lopen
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
props-member-varies = Het veld verschilt tussen de geselecteerde items; stel eerst de hele waarde in
props-cannot-compose = Deze waarde kan hier niet worden ingesteld
props-cannot-freeze = Er is geen nummer om vast te zetten
props-changed-meanwhile = intussen gewijzigd: bewerk opnieuw
props-varies = ‹verschilt› ({ $p0 })
props-position = x { $p0 } y { $p1 } mm
props-position-cell = { $p0 } · x { $p1 } y { $p2 } mm
props-notes = Opmerking: { $p0 }
props-items = { $p0 ->
        [one] 1 element
       *[other] { $p0 } elementen
    }
props-yes = ja
props-no = nee
props-fluid-line = Slang ({ $p0 })
props-wire-unnumbered = Draad zonder nummer
props-neutral = Neutraal
props-tag-proposal = { $p0 }. Gebruik { $p1 } om het te aanvaarden.
props-use-tag = { $p0 } gebruiken
props-join-tag = Bij { $p0 } voegen
props-join-proposal = { $p0 } bestaat. Als hulpcontact erbij voegen?
props-join-slot-proposal = { $p0 } heeft een niet getekende { $p1 }: dit symbool daarvan maken?
props-join-misfit = { $p0 } heeft geen vrije functie die dit symbool kan zijn. Vrij op { $p0 }: { $p1 }. Dit symbool: { $p2 }.
props-join-misfit-none = niets
props-solenoid-not-drawn = niet getekend: tekenen…
props-solenoid-of = Magneetspoel { $p0 } van { $p1 }
props-solenoid-terminal = aangestuurd door uitgang { $p0 } van { $p1 } (in het ventieleiland: geen draden aan te sluiten)
props-solenoid-terminal-unbound = aangestuurd door een uitgang van { $p0 } (in het ventieleiland: geen draden aan te sluiten); er is nog geen uitgang aan gekoppeld
props-solenoid-pin = pen { $p0 } van de stekker van { $p1 } op { $p2 }
props-solenoid-pin-undrawn = pen { $p0 } van de stekker van { $p1 }; de stekker is nog niet getekend: tekenen…
props-plug-not-drawn = niet getekend: tekenen…
titleblock-title = Titelblokvelden
titleblock-project-description = Projectomschrijving
titleblock-revision = Revisie
titleblock-checked = Gecontroleerd
titleblock-author = Getekend
titleblock-note-fixed = De teksten die het titelbloksjabloon van deze pagina zelf schrijft, worden afgedrukt zoals het sjabloon ze bevat; het zijn hier geen velden.
titleblock-note-checked = Gecontroleerd drukt de controleur af die de huidige revisie goedkeurt: { $p0 } op het tabblad { $p1 }.
titleblock-note-author-person = Getekend staat niet in dit formulier: alleen een persoon in het venster legt de auteur van de revisie vast, een script of plug-in niet. Tot dan drukt Getekend de naam af die bij Getekend in Projecteigenschappen staat.
titleblock-revision-note = Het label volgt de notatie van het project, zoals { $p0 }, het volgende vrije; { $p1 } ▸ { $p2 } stelt de notatie in.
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
props-tip-make-variable = Maakt van deze waarde een variabele van een macro: elke waardeset van de macro geeft haar een eigen waarde wanneer de macro geplaatst wordt (Opslaan als macro…). Het is geen voorlopig artikel; dat is Type nog onbekend….

# Wat een apparaat is, onder de titel van Eigenschappen.
props-what = { $p0 } · { $p1 }
props-port-no-medium = geen medium
props-plc-none = in geen PLC: aan PLC toevoegen…
props-plc-new = Nieuwe PLC…
props-plc-unknown = Er is geen PLC met de naam { $p0 }; kies er een uit de lijst.
props-section-unknown = Er is geen sectie { $p0 }; kies het voorwerk of een sectie uit de lijst.
text-styles-sample-data = Motor 1,5 kW
text-styles-sample-title = Schakelkast
text-styles-sample-text = Tekst 123
text-styles-typeface-title = Standaardlettertype
text-styles-typeface-bundled = Noto Sans, dat met het programma meekomt
text-styles-typeface-loaded = { $p0 } ({ $p1 }), een lettertypebestand in het project
text-styles-typeface-missing = Noto Sans: het project noemt het lettertypebestand { $p0 }, maar bevat het niet; kies het bestand opnieuw
text-styles-typeface-unusable = Noto Sans: het lettertypebestand { $p0 } is niet te lezen; kies een ander bestand
text-styles-typeface-note = Een eigen lettertypebestand drukt elke tekst in het standaardlettertype af, in de PDF, de DXF en op het scherm. Het project bevat het hele bestand: geef het project dus alleen aan wie de licentie van het lettertype toestaat.
text-styles-typeface-choose = Lettertypebestand kiezen…
text-styles-typeface-clear = Noto Sans gebruiken
text-styles-typeface-standard = Het project drukt al af in Noto Sans
text-styles-link = Stijl: { $p0 } · Stijlen wijzigen…
text-styles-title = Tekststijlen
text-styles-text = De hoogte is de hoogte van een hoofdletter op papier. Een wijziging staat meteen op de tekening en maakt u in één stap ongedaan. Een bussymbool dat uit zijn artikel getekend is, groeit of krimpt met zijn teksten, en zijn buslijnen volgen zijn aansluitingen.
text-styles-faces-note = De lettertypen komen met het programma mee, zodat een tekening er op elke computer hetzelfde uitziet: de lettertypen op uw computer worden niet aangeboden. Het standaardlettertype kan een lettertypebestand zijn dat u het project geeft (hierboven).
text-styles-standard = Standaardhoogten
text-styles-reset-all = Alles terugzetten
text-styles-reset = Terugzetten
text-styles-reset-tip = Terug naar de hoogte, het lettertype en de dikte van een nieuw project
text-styles-reset-new = De stijl is zoals een nieuw project hem heeft
text-styles-bold-letter = V
text-styles-bold = Vet
text-styles-typeface = Lettertype
text-styles-height = De hoogte van een hoofdletter in mm: typ hem, of kies ernaast een standaardhoogte
text-styles-standard-heights = Standaardhoogten
text-styles-group-devices = Apparaten
text-styles-group-wires = Draden en kabels
text-styles-group-terminals = Klemmen
text-styles-group-page = Pagina
text-styles-group-cover = Voorblad en secties
text-styles-bold-none = Dit lettertype heeft geen vette letters: de stijl wordt er normaal mee gedrukt
text-styles-small = Drukt { $p0 } mm hoog af: te klein om op papier te lezen (minstens { $p1 } mm).
text-styles-prints-tag-main = Kenmerken van apparaten bij symbolen, kabelkenmerken, bijschriften van kaders
text-styles-prints-data-small = Functieteksten, artikelnummers, PLC-adressen, het type van een kabel
text-styles-prints-cp-small = De nummers bij de aansluitpunten van een symbool, zoals 13 en A1
text-styles-prints-pin = Pennen van stekkers; de datums in het titelblok
text-styles-prints-xref-device = Contactbeelden, paginaverwijzingen, de opmerking in het titelblok
text-styles-prints-marker = Draadnummers; de aders naast de markering van een kabel
text-styles-prints-terminal = Het nummer naast elke klem van een klemmenstrook
text-styles-prints-text-normal = Vrije teksten, tabelregels, de waarden van het titelblok
text-styles-prints-field-label = Teksten van uw eigen kaders en symbolen die deze stijl noemen
text-styles-prints-box-title = De titelbalk van een tabel op een pagina, zoals Artikelgegevens
text-styles-prints-cover-table = De titels van de tabellen op het voorblad
text-styles-prints-cover-title = De titel van het project op het voorblad
text-styles-prints-cover-subtitle = De regel onder de titel op het voorblad
text-styles-prints-section-id = Grote vette teksten van uw eigen kaders, zoals het nummer van een sectiepagina
text-styles-prints-section-subtitle = Grote teksten van uw eigen kaders, zoals de titel van een sectiepagina
text-styles-prints-own = De teksten die deze stijl noemen: van een import, of van uw eigen symbolen
text-styles-note-set = { $p0 }: { $p1 } mm, { $p2 }.
text-styles-note-reset = { $p0 } staat weer zoals in een nieuw project.
text-styles-note-reset-all = Elke stijl staat weer zoals in een nieuw project.
text-styles-note-standard = Elke hoogte is weer die van een nieuw project; de lettertypen en vet blijven.
props-template-not-listed = een bedrijfsstandaard die niet in uw lijst staat
props-designer = Getekend
titleblock-prints-in = Komt in het vak “{ $p0 }”.
props-frames-default = Standaard: { $p0 }
props-frames-type = { $p0 }: { $p1 }
titleblock-own-field = Eigen veld
titleblock-own-page = Uw veld, één waarde per pagina.
titleblock-own-project = Uw veld, één waarde voor het project.
