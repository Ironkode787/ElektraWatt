# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in nl-NL: dialogs, file prompts, confirmations and the dialogs that make a new thing. Every
# key of the en-GB file of the same name, with the same arguments; a message missing here falls back to en-GB. Product
# and file names, rule IDs, command names, key caps, identifiers and units are not translated.

prompt-open-image-title = Een afbeelding invoegen
prompt-export-dxf-title = DXF exporteren: kies een map voor de set
confirm-export-dxf-replace-title = De DXF-set in { $p0 } vervangen?
confirm-export-dxf-replace-text = { $p0 ->
        [one] Het ene bestand van de eerdere DXF-export verdwijnt, met elke wijziging die er sindsdien in is gemaakt; ongedaan maken brengt het niet terug
       *[other] De { $p0 } bestanden van de eerdere DXF-export verdwijnen, met elke wijziging die er sindsdien in is gemaakt; ongedaan maken brengt ze niet terug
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
open-failed = Het systeem kon { $p0 } niet openen. In map tonen vindt het.
open-failed-no-program = { $p0 } is niet geopend: geen programma op deze computer opent een bestand van deze soort. In map tonen vindt het, voor het programma dat het leest.
dialog-save-workspace = Indeling opslaan
save-workspace-title = Indeling opslaan als
save-workspace-hint = Naam van de werkruimte
confirm-journal-title = Niet-opgeslagen wijzigingen verwerpen?
confirm-journal-text = Een eerdere sessie van dit project eindigde met niet-opgeslagen wijzigingen. Verwerpen verwijdert dat werk.
prompt-open-qet-title = Een QElectroTech-project openen
prompt-open-parts-title = Artikeltabel importeren
dialog-draw = Tekenen
dialog-add = Toevoegen
dialog-plug = Insteken
add-sensors-title = Sensoren toevoegen
plug-sensor-title = In een ingang steken
prompt-plc-export-title = De PLC-configuratie exporteren
prompt-plc-import-title = Een PLC-uitwisselingsbestand importeren
process-tag-scheme-title = Schema voor proceskenmerken
prompt-export-table-title = Tabel exporteren
prompt-table-name = table.xlsx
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
confirm-purge-text = Deze bestanden worden verwijderd en komen niet terug met ongedaan maken.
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
confirm-part-remove-text = Volgende projecten bieden het niet meer aan, en ongedaan maken brengt het niet terug; een project dat het gebruikt houdt zijn kopie.
confirm-part-leave-title = De wijzigingen aan { $p0 } opslaan?
confirm-part-leave-text = Het artikel heeft wijzigingen die niet zijn opgeslagen. Weggaan zonder opslaan laat ze vervallen.
confirm-set-leave-title = De artikelen uit { $p0 } opslaan in Mijn artikelen?
confirm-set-leave-text = De artikelen uit het bestand zijn nog niet opgeslagen. Weggaan zonder opslaan laat ze vervallen, met de kolommen die u hebt toegewezen.
confirm-set-leave-text-read = De artikelen uit het bestand zijn nog niet opgeslagen. Weggaan zonder opslaan laat ze vervallen.
box-confirm-title = De kast van { $p0 } opslaan?
box-confirm-text = De kast heeft wijzigingen die niet zijn opgeslagen. Weggaan zonder opslaan laat ze vervallen.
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
prompt-folder-title = Kies de map waarin het project komt
new-project-title = Nieuw project
new-project-name = Naam
new-project-folder = Map
new-project-browse = Bladeren…
new-project-made-in = Het project komt in { $p0 }
new-project-job = De opdracht
new-project-job-what = Deze staan in het titelblok van elke pagina en op het voorblad. Projecteigenschappen wijzigt ze later.
new-project-as-job-number = als het opdrachtnummer
new-project-as-customer = als de klant
new-project-job-number-line = Een opdrachtnummer is één regel.
new-project-drawing-number-line = Een tekeningnummer is één regel.
new-project-object-line = Een naam op de tekeningen is één regel.
new-project-start-from = Beginnen met
new-project-empty = Leeg project
new-project-empty-what = Eén lege pagina, met het kader en titelblok en de instellingen van het programma.
new-project-other = Een ander project…
new-project-other-what = Kies een project om mee te beginnen: zijn instellingen, en zijn pagina's alleen als u het vakje aanvinkt.
new-project-for-new = voor nieuwe projecten
new-project-copy-pages = { $p0 ->
        [one] Ook zijn pagina en de apparaten erop kopiëren
       *[other] Ook zijn { $p0 } pagina's en de apparaten erop kopiëren
    }
new-project-pages-note = Zonder dit vakje begint het project met één lege pagina.
new-project-on-pages = Op de pagina's
new-project-wire-numbers = Draadnummers
new-project-wire-numbers-what = Toon het nummer van elke draad op de pagina's, in de PDF en op papier. U kunt dit op elk moment aan- of uitzetten via Beeld ▸ Draadnummers.
new-project-default-name = Nieuw project
new-project-need-name = Typ een naam voor het project.
new-project-bad-name = Een naam mag geen \ / : * ? " < > | bevatten en niet op een punt of spatie eindigen.
new-project-need-folder = Kies de map waarin het project komt: Bladeren….
new-project-folder-whole = Typ het hele pad van de map, of kies hem met Bladeren….
new-project-need-other = Kies het project om mee te beginnen: klik nog eens op Een ander project….
new-project-taken = Er is al een map met die naam: kies een andere naam.
save-template-title = Opslaan als bedrijfsstandaard
save-template-ok = Opslaan als bedrijfsstandaard
save-template-text = De bedrijfsstandaard houdt de instellingen, kaders en titelblokken, tekststijlen, secties en structuur van dit project. De pagina's en hun apparaten gaan er alleen in als u het vakje aanvinkt.
save-template-default-name = Bedrijfsstandaard { $p0 }
save-template-failed = De bedrijfsstandaard kon niet worden geschreven: { $p0 }
new-project-other-change = Een ander kiezen…
# Nieuw kabeltype… (het kleine formulier van een kabelartikel) en het kabeldeel van een kabelartikel.
prompt-open-font-title = Kies een lettertypebestand voor het standaardlettertype
prompt-open-outline-title = Kies een DXF-tekening van de voorkant van het artikel
new-project-folder-new = Deze map bestaat nog niet: Maken maakt hem aan.
new-project-folder-file = Een bestand met die naam staat de map in de weg: typ een andere map, of kies er een met Bladeren….
new-project-folder-no-drive = Dat station is er niet: typ een map op een station van deze computer, of kies er een met Bladeren….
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
form-field-value = Waarde nu

## Output ▸ Workshop ▸ Rework list… (doc 13 §3.5)

rework-title = Wijzigingslijst
rework-compare-with = Vergelijken met
rework-archive-file = Archiefbestand…
rework-against = het project zoals het nu is tegen het archief van { $p0 }
rework-release = { $p0 }, vrijgegeven { $p1 }
rework-export = Exporteren…
rework-step-nothing = niets
rework-nothing = Geen werk: wat deze lijst vergelijkt, is zoals in het archief.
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
labels-no-release = Gewijzigd sinds een vrijgave: nog geen, het project heeft geen vrijgegeven revisie
labels-since-unavailable = Gewijzigd sinds een vrijgave: { $p0 }
labels-profile = Labelbestand
labels-change = Wijzigen…
labels-file = Bestand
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
package-goes-in = Wat erin gaat
package-before = Voordat het naar de werkplaats gaat
package-ready = Klaar: niets staat in de weg.
package-stood = { $p0 ->
        [one] 1 punt: { $p1 }.
       *[other] { $p0 } punten: { $p1 }.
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
package-check-note = De vrijgavecontrole: de vrijgave voert dezelfde controle uit. Een fout houdt een vrijgavepakket tegen; een waarschuwing of een melding wordt getoond en houdt niets tegen.
package-stops = houdt een vrijgave tegen
package-not-in-project = niet bij Project controleren
package-less-in-project = minder ernstig bij Project controleren
package-revision = Revisie
package-chip-draft = Concept
package-chip-released = Vrijgegeven
package-revision-open = { $p0 } is open, niet vrijgegeven.
package-revision-none = Het project heeft geen revisie.
package-revision-released = { $p0 }, vrijgegeven op { $p1 }.
package-revision-released-undated = { $p0 }, vrijgegeven; de revisie vermeldt geen dag van vrijgave.
package-revision-draft-note = Het pakket is een concept: op elke pagina van de tekeningen staat “{ $p0 }”, en dat zeggen ook het manifest en het inhoudsbestand.
package-revision-released-note = Het pakket is dat van de vrijgave: geen pagina draagt een merkteken, en een tweede pakket van { $p0 } is hetzelfde bestand.
package-mark-none = Concept: geen revisie
package-personal = Persoonsgegevens
package-personal-check = Zonder persoonsgegevens
package-personal-note = Laat de naam en het adres van { $p0 } weg, gemarkeerd als persoonsgegevens. Bedrijven blijven staan.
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
        [one] { $p1 } is vrijgegeven, en er staat nu 1 fout: herstel die, wat een nieuwe revisie opent, en schrijf het concept daarvan.
       *[other] { $p1 } is vrijgegeven, en er staan nu { $p0 } fouten: herstel ze, wat een nieuwe revisie opent, en schrijf het concept daarvan.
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
propose-fittings-marked = Alleen de { $p0 } gemarkeerde slangen: haal de markering weg voor elke slang en elke dichte poort.
propose-fittings-none = Elk slanguiteinde heeft zijn koppeling, of zijn poort neemt de slang zelf, en elke dichte poort heeft zijn blindstop.
propose-fittings-none-open = Geen slanguiteinde krijgt een koppeling.
propose-fittings-not-proposed = Niet voorgesteld
propose-fittings-no-thread = { $p1 }: { $p0 ->
        [one] het artikel noemt geen schroefdraad voor deze poort; geef die er een in Artikelen.
       *[other] hun artikelen noemen geen schroefdraad voor deze poorten; geef ze er een in Artikelen.
    }
propose-fittings-no-part = { $p1 }: { $p0 ->
        [one] het apparaat heeft geen artikel; Bewerken ▸ Artikel kiezen… geeft het er een.
       *[other] hun apparaten hebben geen artikel; Bewerken ▸ Artikel kiezen… geeft ze er een.
    }
propose-fittings-no-size = { $p1 }: { $p0 ->
        [one] de slang heeft geen maat; geef die een slangartikel in de Slangentabel.
       *[other] hun slangen hebben geen maat; geef ze een slangartikel in de Slangentabel.
    }
propose-fittings-screws-in = { $p1 }: { $p0 ->
        [one] schroeft zelf in een poort; teken het op die poort, of kies zijn koppeling in de Slangentabel.
       *[other] schroeven zelf in een poort; teken elk op zijn poort, of kies hun koppeling in de Slangentabel.
    }
propose-fittings-tee-no-size = { $p1 }: { $p0 ->
        [one] deze slang heeft geen maat, dus het T-stuk krijgt geen koppeling; geef die een slangartikel in de Slangentabel.
       *[other] deze slangen hebben geen maat, dus hun T-stukken krijgen geen koppeling; geef ze een slangartikel in de Slangentabel.
    }
propose-fittings-plug-no-size = { $p1 }: { $p0 ->
        [one] het artikel noemt geen schroefdraad of steekmaat voor deze dichte poort; geef die er een in Artikelen.
       *[other] hun artikelen noemen geen schroefdraad of steekmaat voor deze dichte poorten; geef ze er een in Artikelen.
    }
propose-fittings-no-fit = geen koppelingsartikel past: maak er een in Artikelen
propose-fittings-no-plug = geen blindstop past: maak er een in Artikelen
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
