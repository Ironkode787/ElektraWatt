# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in nl-NL: dialogs, file prompts, confirmations and the dialogs that make a new thing. Every
# key of the en-GB file of the same name, with the same arguments; a message missing here falls back to en-GB. Product
# and file names, rule IDs, command names, key caps, identifiers and units are not translated.

prompt-open-image-title = Een afbeelding invoegen
prompt-export-dxf-title = DXF exporteren: kies een map voor de set
confirm-export-dxf-replace-title = De DXF-set in { $p0 } vervangen?
confirm-export-dxf-replace-text = { $p0 ->
        [one] Het ene bestand van de eerdere DXF-export wordt verwijderd, met alle wijzigingen die er sindsdien in zijn gemaakt. Dit kan niet ongedaan worden gemaakt
       *[other] De { $p0 } bestanden van de eerdere DXF-export worden verwijderd, met alle wijzigingen die er sindsdien in zijn gemaakt. Dit kan niet ongedaan worden gemaakt
    }.
dialog-replace = Vervangen
dialog-close = Sluiten
dialog-save = Opslaan
dialog-save-go-on = Opslaan en doorgaan
dialog-discard = Verwerpen
dialog-cancel = Annuleren
dialog-go = Ga
confirm-title = Wijzigingen in { $p0 } opslaan voor het sluiten?
dialog-dont-save = Niet opslaan
confirm-text = Het project heeft niet-opgeslagen wijzigingen.
prompt-open-title = Een projectmap openen
prompt-save-as-title = Kies een nieuwe, lege map
prompt-export-title = PDF exporteren
prompt-pdf-name = project.pdf
dialog-apply = Toepassen
open-failed = { $p0 } kon niet worden geopend. Gebruik In map tonen om het te vinden.
open-address-failed = De browser kon { $p0 } niet openen.
open-failed-no-program = { $p0 } is niet geopend. Op deze computer is geen programma ingesteld voor dit bestandstype. Gebruik In map tonen om het te vinden en met een ander programma te openen.
dialog-save-workspace = Indeling opslaan
save-workspace-title = Indeling opslaan als
save-workspace-hint = Naam van de werkruimte
confirm-journal-title = Niet-opgeslagen wijzigingen verwerpen?
confirm-journal-text = Een eerdere sessie van dit project eindigde met niet-opgeslagen wijzigingen. Verwerpen verwijdert dat werk.
prompt-open-qet-title = Een QElectroTech-project openen
prompt-open-parts-title = Artikelen importeren
prompt-parts-filter = Artikelbestanden
dialog-draw = Tekenen
dialog-add = Toevoegen
dialog-plug = Insteken
add-sensors-title = Sensoren toevoegen
plug-sensor-title = In een ingang steken
prompt-plc-export-title = De PLC-configuratie exporteren
prompt-plc-import-title = Een PLC-uitwisselingsbestand importeren
process-tag-scheme-title = Schema voor proceskenmerken
prompt-export-table-title = Tabel exporteren
prompt-table-name = tabel.xlsx
prompt-open-table-title = Tabel importeren
dialog-waive = Vrijstellen
new-page-title = Nieuwe pagina
new-structure-title = Nieuw structuurknooppunt
new-external-title = Nieuwe externe verwijzing
new-section-title = Nieuwe sectie
dialog-create = Maken
dialog-export = Exporteren
new-strip-title = Nieuwe klemmenstrook
dialog-renumber = Hernummeren
dialog-page-copy = Kopiëren
confirm-purge-title = Ongebruikte afbeeldingen opruimen?
confirm-purge-text = Deze bestanden worden verwijderd. Dit kan niet ongedaan worden gemaakt.
confirm-purge-more = en nog { $p0 }
dialog-purge = Opruimen
save-macro-title = Opslaan als macro
dialog-save-macro = In bibliotheek opslaan
dialog-part-choose-title = Een artikel voor { $p0 }
dialog-part-choose-title-another = Een ander artikel voor { $p0 }
dialog-part-choose-title-project = { $p0 } in dit project vervangen
dialog-part-add-title = Een artikel toevoegen aan { $p0 }
dialog-part-add-button = Toevoegen
dialog-part-choose-button = Kiezen
dialog-part-replace-button = Vervangen
confirm-part-remove-title = { $p0 } uit uw artikelbibliotheek verwijderen?
confirm-part-remove-text = Het is dan niet meer beschikbaar voor nieuwe projecten, en dit kan niet ongedaan worden gemaakt. Projecten die het gebruiken, houden hun kopie.
confirm-part-leave-title = De wijzigingen aan { $p0 } opslaan?
confirm-part-leave-text = Het artikel heeft niet-opgeslagen wijzigingen. Als u weggaat zonder op te slaan, gaan ze verloren.
confirm-set-leave-title = De artikelen uit { $p0 } opslaan in Mijn artikelen?
confirm-set-leave-text = De geïmporteerde artikelen zijn nog niet opgeslagen. Als u weggaat zonder op te slaan, gaan de artikelen en de kolomtoewijzing verloren.
confirm-set-leave-text-read = De geïmporteerde artikelen zijn nog niet opgeslagen. Als u weggaat zonder op te slaan, gaan ze verloren.
box-confirm-title = Het apparaatkader van { $p0 } opslaan?
box-confirm-text = Het apparaatkader heeft niet-opgeslagen wijzigingen. Als u weggaat zonder op te slaan, gaan ze verloren.
dialog-stay = Blijven
dialog-remove = Verwijderen
prompt-open-keymap-title = Toetsenindeling importeren
prompt-save-keymap-title = Toetsenindeling exporteren
prompt-keymap-name = keymap.toml
dialog-approve = Goedkeuren
dialog-release = Vrijgeven
dialog-withdraw = Intrekken
dialog-set-author = Auteur instellen
dialog-complete-release = Vrijgave voltooien
dialog-discard-archive = Archief verwerpen
dialog-not-now = Niet nu
prompt-export-ewz-title = .ewz exporteren
prompt-ewz-name = project.ewz
prompt-open-ewz-title = .ewz openen
prompt-import-title = Een QElectroTech-project, een tekening, een PDF, EPLAN-gegevens of een rapport importeren, of een projectarchief (.ewz) openen
prompt-import-filter = Projecten, archieven, tekeningen, PDF's, EPLAN-bestanden en rapporten
dialog-connect = Verbinden
prompt-open-symbol-title = Een symbool openen of importeren
prompt-save-symbol-title = Symboolconcept exporteren
prompt-symbol-name = symbool.json
prompt-symbol-filter = Symboolbestanden
prompt-image-filter = Afbeeldingen
prompt-converter-title = Kies de ODA File Converter
dialog-put-station = Hier zetten
prompt-folder-title = Kies de map voor het nieuwe project
new-project-title = Nieuw project
new-project-name = Naam
new-project-folder = Map
new-project-browse = Bladeren…
new-project-made-in = Het project wordt gemaakt in { $p0 }
new-project-job = De opdracht
new-project-job-what = Deze staan in het titelblok van elke pagina en op het voorblad. U kunt ze later wijzigen in Projecteigenschappen.
new-project-as-job-number = Laat leeg voor het opdrachtnummer
new-project-as-customer = Laat leeg voor de klant
new-project-job-number-line = Een opdrachtnummer mag maar één regel lang zijn.
new-project-drawing-number-line = Een tekeningnummer mag maar één regel lang zijn.
new-project-object-line = Een naam op de tekeningen mag maar één regel lang zijn.
new-project-start-from = Beginnen met
new-project-empty = Leeg project
new-project-empty-what = Eén lege pagina, met het standaardkader, het standaardtitelblok en de standaardinstellingen.
new-project-other = Een ander project…
new-project-other-what = Begin met de instellingen van een ander project. De pagina's worden alleen gekopieerd als u het vakje aanvinkt.
new-project-for-new = voor nieuwe projecten
new-project-copy-pages = { $p0 ->
        [one] Ook de pagina en de apparaten erop kopiëren
       *[other] Ook de { $p0 } pagina's en de apparaten erop kopiëren
    }
new-project-pages-note = Als het vakje niet is aangevinkt, begint het project met één lege pagina.
new-project-on-pages = Op de pagina's
new-project-wire-numbers = Draadnummers
new-project-wire-numbers-what = Toon het nummer van elke draad op de pagina's, in de PDF en op papier. U kunt dit op elk moment aan- of uitzetten via Beeld ▸ Draadnummers.
new-project-default-name = Nieuw project
new-project-need-name = Typ een naam voor het project.
new-project-bad-name = Een naam mag geen \ / : * ? " < > | bevatten en niet op een punt of spatie eindigen.
new-project-need-folder = Kies een map voor het project met Bladeren….
new-project-folder-whole = Voer het volledige pad van de map in, of kies de map met Bladeren….
new-project-need-other = Kies het project om mee te beginnen. Klik nog eens op Een ander project….
new-project-taken = Er is al een map met die naam. Kies een andere naam.
save-template-title = Opslaan als bedrijfsstandaard
save-template-ok = Opslaan als bedrijfsstandaard
save-template-text = De bedrijfsstandaard bevat de instellingen, kaders en titelblokken, tekststijlen, secties en structuur van dit project. De pagina's en hun apparaten worden alleen opgenomen als u het vakje aanvinkt.
save-template-default-name = Bedrijfsstandaard { $p0 }
save-template-failed = De bedrijfsstandaard kon niet worden geschreven: { $p0 }
new-project-other-change = Een ander kiezen…
# Nieuw kabeltype… (het kleine formulier van een kabelartikel) en het kabeldeel van een kabelartikel.
prompt-open-font-title = Kies een lettertypebestand voor het standaardlettertype
prompt-open-outline-title = Kies een DXF-tekening van de voorkant van het artikel
prompt-open-document-title = Documenten toevoegen
prompt-document-filter = PDF, PNG en JPEG
new-project-folder-new = Deze map bestaat nog niet. De map wordt gemaakt als u op Maken klikt.
new-project-folder-file = Er is al een bestand met de naam van deze map. Voer een andere map in, of kies er een met Bladeren….
new-project-folder-no-drive = Deze computer heeft dat station niet. Voer een map op een ander station in, of kies er een met Bladeren….
edit-section-title = Sectie bewerken
dialog-structure-merge-title = Structuurknooppunten samenvoegen
dialog-structure-merge-ok = Samenvoegen
dialog-structure-delete-title = Structuurknooppunt verwijderen
dialog-structure-delete-ok = Verwijderen
dialog-structure-delete-unused = { $p0 } heeft geen verwijzingen of onderliggende knooppunten.
dialog-structure-delete-impact = { $p3 } ({ $p0 ->
        [one] 1 verwijzing
       *[other] { $p0 } verwijzingen
    }, { $p1 ->
        [one] 1 onderliggend knooppunt
       *[other] { $p1 } onderliggende knooppunten
    }, { $p2 ->
        [one] 1 paneellayout
       *[other] { $p2 } paneellayouts
    })
dialog-structure-move-layout-title = Paneellayout verplaatsen
dialog-structure-move-layout-ok = Verplaatsen
form-field-new-title = Nieuw eigen veld
dialog-create-field = Veld maken
form-field-name = Naam
form-field-for = Eén waarde voor
form-field-value = Huidige waarde

## Output ▸ Workshop ▸ Rework list… (doc 13 §3.5)

rework-title = Wijzigingslijst
rework-compare-with = Vergelijken met
rework-archive-file = Archiefbestand…
rework-against = het huidige project vergeleken met het archief van { $p0 }
rework-release = { $p0 }, vrijgegeven { $p1 }
rework-export = Exporteren…
rework-step-nothing = niets
rework-nothing = Er zijn geen wijzigingen uit te voeren. De vergeleken items zijn gelijk aan het archief.
rework-because-line = Reden: { $p0 }
rework-count-make-holes = { $p0 ->
        [one] gaten voor 1 onderdeel maken
       *[other] gaten voor { $p0 } onderdelen maken
    }
rework-count-mount = { $p0 ->
        [one] 1 rail of kabelgoot monteren
       *[other] { $p0 } rails of kabelgoten monteren
    }
rework-count-move = { $p0 ->
        [one] 1 rail of kabelgoot verplaatsen
       *[other] { $p0 } rails of kabelgoten verplaatsen
    }
rework-count-slide = { $p0 ->
        [one] op 1 rail apparaten opschuiven
       *[other] op { $p0 } rails apparaten opschuiven
    }
rework-count-take-out = { $p0 ->
        [one] 1 rail of kabelgoot verwijderen
       *[other] { $p0 } rails of kabelgoten verwijderen
    }
rework-count-replace-carrier = { $p0 ->
        [one] 1 rail of kabelgoot vervangen
       *[other] { $p0 } rails of kabelgoten vervangen
    }
rework-count-close-hole = { $p0 ->
        [one] 1 gat afdichten
       *[other] { $p0 } gaten afdichten
    }
rework-count-check-setting = { $p0 ->
        [one] 1 instelling nakijken
       *[other] { $p0 } instellingen nakijken
    }
rework-count-remove-device = { $p0 ->
        [one] 1 apparaat verwijderen
       *[other] { $p0 } apparaten verwijderen
    }
rework-count-remove-terminal = { $p0 ->
        [one] 1 klem verwijderen
       *[other] { $p0 } klemmen verwijderen
    }
rework-count-remove-cable = { $p0 ->
        [one] 1 kabel verwijderen
       *[other] { $p0 } kabels verwijderen
    }
rework-count-remark = { $p0 ->
        [one] 1 merker vervangen
       *[other] { $p0 } merkers vervangen
    }
rework-count-relabel = { $p0 ->
        [one] 1 label vervangen
       *[other] { $p0 } labels vervangen
    }
rework-count-other-labels = { $p0 ->
        [one] 1 merker of label voor de onderdelen hierboven (via Labels voor deze wijzigingen…)
       *[other] { $p0 } merkers en labels voor de onderdelen hierboven (via Labels voor deze wijzigingen…)
    }
rework-count-mount-device = { $p0 ->
        [one] 1 apparaat monteren
       *[other] { $p0 } apparaten monteren
    }
rework-count-add-terminal = { $p0 ->
        [one] 1 klem toevoegen
       *[other] { $p0 } klemmen toevoegen
    }
rework-count-add-cable = { $p0 ->
        [one] 1 kabel toevoegen
       *[other] { $p0 } kabels toevoegen
    }
rework-count-pull = { $p0 ->
        [one] 1 draad uittrekken
       *[other] { $p0 } draden uittrekken
    }
rework-count-replace = { $p0 ->
        [one] 1 draad vervangen
       *[other] { $p0 } draden vervangen
    }
rework-count-move-end = { $p0 ->
        [one] 1 einde verleggen
       *[other] { $p0 } einden verleggen
    }
rework-count-reconnect = { $p0 ->
        [one] 1 einde losnemen en weer aansluiten
       *[other] { $p0 } einden losnemen en weer aansluiten
    }
rework-count-remake-end = { $p0 ->
        [one] 1 einde opnieuw afwerken
       *[other] { $p0 } einden opnieuw afwerken
    }
rework-count-check-length = { $p0 ->
        [one] 1 lengte nakijken
       *[other] { $p0 } lengtes nakijken
    }
rework-count-add = { $p0 ->
        [one] 1 draad toevoegen
       *[other] { $p0 } draden toevoegen
    }
rework-count-replace-device = { $p0 ->
        [one] 1 apparaat vervangen
       *[other] { $p0 } apparaten vervangen
    }
rework-count-replace-terminal = { $p0 ->
        [one] 1 klem vervangen
       *[other] { $p0 } klemmen vervangen
    }
rework-count-replace-cable = { $p0 ->
        [one] 1 kabel vervangen
       *[other] { $p0 } kabels vervangen
    }
rework-count-change-parts = { $p0 ->
        [one] 1 apparaat met andere artikelen
       *[other] { $p0 } apparaten met andere artikelen
    }
rework-count-pull-tube = { $p0 ->
        [one] 1 slang verwijderen
       *[other] { $p0 } slangen verwijderen
    }
rework-count-replace-tube = { $p0 ->
        [one] 1 slang vervangen
       *[other] { $p0 } slangen vervangen
    }
rework-count-add-tube = { $p0 ->
        [one] 1 slang toevoegen
       *[other] { $p0 } slangen toevoegen
    }
rework-count-move-device = { $p0 ->
        [one] 1 apparaat verplaatsen
       *[other] { $p0 } apparaten verplaatsen
    }
rework-count-move-terminal = { $p0 ->
        [one] 1 klem verplaatsen
       *[other] { $p0 } klemmen verplaatsen
    }
rework-count-unplug = { $p0 ->
        [one] 1 stekker losnemen
       *[other] { $p0 } stekkers losnemen
    }
rework-count-pull-bus = { $p0 ->
        [one] 1 buskabel verwijderen
       *[other] { $p0 } buskabels verwijderen
    }
rework-count-change-core = { $p0 ->
        [one] 1 draad op een andere ader zetten
       *[other] { $p0 } draden op een andere ader zetten
    }
rework-count-move-plug = { $p0 ->
        [one] 1 stekker omsteken
       *[other] { $p0 } stekkers omsteken
    }
rework-count-add-bus = { $p0 ->
        [one] 1 buskabel toevoegen
       *[other] { $p0 } buskabels toevoegen
    }
rework-count-plug-in = { $p0 ->
        [one] 1 stekker insteken
       *[other] { $p0 } stekkers insteken
    }
rework-labels = Labels voor deze wijzigingen…

## Output ▸ Workshop ▸ Labels… (doc 13 §5.4)

labels-title = Labels
labels-which = Labels
labels-all = Alle labels
labels-since = Gewijzigd sinds { $p0 }
labels-archive = Gewijzigd sinds het archief { $p0 }
labels-no-release = Gewijzigd sinds een vrijgave: het project heeft nog geen vrijgegeven revisie
labels-since-unavailable = Gewijzigd sinds een vrijgave: { $p0 }
labels-profile = Labelbestand
labels-change = Wijzigen…
labels-set = Labelset
labels-marker-part = Merkerartikel
labels-count = Labels
labels-prints = { $p0 } drukt af:
labels-misfits = { $p0 ->
        [one] 1 label past niet op zijn merkerartikel
       *[other] { $p0 } labels passen niet op hun merkerartikel
    }
labels-export = Exporteren…
labels-show = Tonen
labels-hide = Verbergen
labels-profile-title = Labelbestand
labels-generic = Algemene kolommen
## Output ▸ Workshop ▸ Package… (doc 13-package §8.5)

package-title = Pakket voor de werkplaats
package-text = Eén bestand voor de werkplaats: de tekeningen, de werkplaatslijsten, de labelbestanden en de boortekeningen.
package-text-rework = Eén bestand voor de werkplaats: de tekeningen, de werkplaatslijsten, de labelbestanden, de boortekeningen en de wijzigingslijst sinds de vrijgave.
package-goes-in = Inhoud
package-before = Voordat het naar de werkplaats gaat
package-ready = Klaar. Er zijn geen open punten.
package-stood = { $p0 ->
        [one] 1 open punt: { $p1 }.
       *[other] { $p0 } open punten: { $p1 }.
    }
package-stood-errors = { $p0 ->
        [one] 1 houdt een vrijgave tegen
       *[other] { $p0 } houden een vrijgave tegen
    }
package-stood-warnings = { $p0 ->
        [one] 1 is een waarschuwing
       *[other] { $p0 } zijn waarschuwingen
    }
package-stood-infos = { $p0 ->
        [one] 1 is een melding
       *[other] { $p0 } zijn meldingen
    }
package-stood-alone = { $p0 ->
        [one] Project controleren toont er 1 van niet
       *[other] Project controleren toont er { $p0 } van niet
    }.
package-stood-raised = { $p0 ->
        [one] Project controleren toont er 1 van als minder ernstig
       *[other] Project controleren toont er { $p0 } van als minder ernstig
    }.
package-check-note = Dezelfde controle wordt bij de vrijgave uitgevoerd. Een fout houdt een vrijgavepakket tegen. Waarschuwingen en meldingen worden alleen getoond.
package-stops = houdt een vrijgave tegen
package-not-in-project = niet bij Project controleren
package-less-in-project = minder ernstig bij Project controleren
package-revision = Revisie
package-chip-draft = Concept
package-chip-released = Vrijgegeven
package-revision-open = { $p0 } is open, niet vrijgegeven.
package-revision-none = Het project heeft geen revisie.
package-revision-released = { $p0 }, vrijgegeven op { $p1 }.
package-revision-released-undated = { $p0 }, vrijgegeven zonder vrijgavedatum.
package-revision-draft-note = Het pakket is een concept. “{ $p0 }” staat op elke pagina van de tekeningen en ook in het manifest en het inhoudsbestand.
package-revision-released-note = Dit is het pakket van de vrijgave. De pagina's hebben geen conceptmarkering, en een tweede pakket van { $p0 } is hetzelfde bestand.
package-mark-none = Concept: geen revisie
package-personal = Persoonsgegevens
package-personal-check = Zonder persoonsgegevens
package-personal-note = Laat de naam en het adres van { $p0 } weg, die als persoonsgegevens zijn gemarkeerd. Bedrijven blijven staan.
package-personal-none = Geen partij van dit project is gemarkeerd als persoonsgegevens (Projecteigenschappen ▸ Partijen)
package-file = Bestand
package-choose = Kiezen…
package-change = Wijzigen…
package-workshop-stock = Werkplaatsvoorraad…
package-show = Tonen
package-hide = Verbergen
package-open-messages = Meldingen openen
package-write-draft = Conceptpakket schrijven
package-write = Pakket schrijven
package-replace = Vervangen
package-exists = { $p0 } bestaat al. Vervangen?
package-refused = { $p0 ->
        [one] { $p1 } is vrijgegeven, maar er is nu 1 fout. Herstel die, waardoor een nieuwe revisie wordt geopend, en schrijf een conceptpakket van die revisie.
       *[other] { $p1 } is vrijgegeven, maar er zijn nu { $p0 } fouten. Herstel ze, waardoor een nieuwe revisie wordt geopend, en schrijf een conceptpakket van die revisie.
    }
propose-fittings-title = Koppelingen voorstellen
propose-fittings-sentence = { $p0 ->
        [one] 1 slanguiteinde krijgt een koppeling
       *[other] { $p0 } slanguiteinden krijgen een koppeling
    }: { $p1 }.
propose-fittings-group = { $p0 } × { $p1 } voor { $p2 } mm
propose-fittings-plugs = { $p0 ->
        [one] 1 dichte poort krijgt een blindstop
       *[other] { $p0 } dichte poorten krijgen een blindstop
    }: { $p1 }.
propose-fittings-plug-thread = { $p0 } × blindstop voor een poort met schroefdraad { $p1 }
propose-fittings-plug-push-in = { $p0 } × blindstop voor een insteek voor een slang van { $p1 } mm
propose-fittings-plug-other = { $p0 } × blindstop voor { $p1 }
propose-fittings-marked = Alleen de { $p0 } gemarkeerde slangen worden meegenomen. Haal de markering weg om alle slangen en dichte poorten mee te nemen.
propose-fittings-none = Elk slanguiteinde heeft een koppeling of past direct in de poort, en elke dichte poort heeft een blindstop.
propose-fittings-none-open = Geen slanguiteinde krijgt een koppeling.
propose-fittings-not-proposed = Niet voorgesteld
propose-fittings-no-thread = { $p1 }: { $p0 ->
        [one] het artikel heeft geen schroefdraad voor deze poort. Vul die in bij Artikelen.
       *[other] de artikelen hebben geen schroefdraad voor deze poorten. Vul die in bij Artikelen.
    }
propose-fittings-no-part = { $p1 }: { $p0 ->
        [one] het apparaat heeft geen artikel. Kies er een met Bewerken ▸ Artikel kiezen….
       *[other] de apparaten hebben geen artikel. Kies er een met Bewerken ▸ Artikel kiezen….
    }
propose-fittings-no-size = { $p1 }: { $p0 ->
        [one] de slang heeft geen maat. Kies een slangartikel in de Slangentabel.
       *[other] de slangen hebben geen maat. Kies een slangartikel in de Slangentabel.
    }
propose-fittings-screws-in = { $p1 }: { $p0 ->
        [one] wordt direct in een poort geschroefd. Teken het op die poort, of kies een koppeling in de Slangentabel.
       *[other] worden direct in een poort geschroefd. Teken elk op de eigen poort, of kies de koppelingen in de Slangentabel.
    }
propose-fittings-tee-no-size = { $p1 }: { $p0 ->
        [one] deze slang heeft geen maat, dus het T-stuk krijgt geen koppeling. Kies een slangartikel in de Slangentabel.
       *[other] deze slangen hebben geen maat, dus de T-stukken krijgen geen koppeling. Kies een slangartikel in de Slangentabel.
    }
propose-fittings-plug-no-size = { $p1 }: { $p0 ->
        [one] het artikel heeft geen schroefdraad of steekmaat voor deze dichte poort. Vul die in bij Artikelen.
       *[other] de artikelen hebben geen schroefdraad of steekmaat voor deze dichte poorten. Vul die in bij Artikelen.
    }
propose-fittings-no-fit = er past geen koppelingsartikel. Maak er een in Artikelen.
propose-fittings-no-plug = er past geen blindstop. Maak er een in Artikelen.
propose-fittings-push-in = steek { $p0 } mm
propose-fittings-plug = blindstop
propose-fittings-port = Poort
propose-fittings-tube = Slang of blindstop
propose-fittings-ends = Aantal
propose-fittings-fitting = Koppeling
fitting-offer = { $p0 } · { $p1 } · { $p2 } voor { $p3 } mm
fitting-form-straight = recht
fitting-offer-tee = { $p0 } · voor { $p1 }
fitting-internal = binnendraad { $p0 }
propose-fittings-external = buitendraad { $p0 }
propose-fittings-tee = T-stuk
propose-fittings-tees = { $p0 ->
        [one] 1 T-stuk krijgt een koppeling
       *[other] { $p0 } T-stukken krijgen een koppeling
    }: { $p1 }.
fitting-form-elbow = haaks
