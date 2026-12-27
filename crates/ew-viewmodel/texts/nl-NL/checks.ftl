# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in nl-NL: messages, checks, releases and revisions. Every key of the en-GB file of the same
# name, with the same arguments; a message missing here falls back to en-GB. Product and file names, rule IDs, command
# names, key caps, identifiers and units are not translated.

messages-pending-note = Bevindingen die nog niet geteld zijn, staan op de pagina die u bewerkt. Ze worden geteld zodra u die pagina verlaat of een controle uitvoert.
check-error = 1 fout
check-errors = { $p0 } fouten
check-warning = 1 waarschuwing
check-warnings = { $p0 } waarschuwingen
check-info = 1 info
check-infos = { $p0 } info's
check-waived = { $p0 ->
        [one] 1 vrijgesteld
       *[other] { $p0 } vrijgesteld
    }
check-pending = { $p0 ->
        [one] 1 nog niet geteld
       *[other] { $p0 } nog niet geteld
    }
# After an earlier check, the toast leads with what changed since, then the project's totals.
check-since = { $p0 } sinds de vorige controle. Project: { $p1 }
check-unchanged = geen wijziging
check-changed = { $p0 ->
        [one] 1 bevinding gewijzigd
       *[other] { $p0 } bevindingen gewijzigd
    }
severity-error = Fout
severity-warning = Waarschuwing
severity-info = Info
severity-errors = Fouten
severity-warnings = Waarschuwingen
severity-infos = Info's
messages-header = { $p0 } · F { $p1 } · W { $p2 } · I { $p3 } · { $p4 } vrijgesteld · { $p5 } nog niet geteld
messages-header-waived = { $p0 } vrijgesteld
messages-header-pending = { $p0 } nog niet geteld
messages-detail-rule = { $p0 } { $p1 }
messages-detail-kind = Soort: { $p0 } · ernst: { $p1 }
messages-detail-fix = Snelle oplossing: { $p0 }
messages-fix-button = Oplossen…
messages-rule-page = Regelpagina
messages-waive-button = Vrijstellen…
messages-unwaive-button = Vrijstelling opheffen
messages-detail-waived = Vrijgesteld
waive-title = Bevinding vrijstellen
revision-approve-title = Revisie { $p0 } goedkeuren
revision-release-title = Revisie { $p0 } vrijgeven?
revision-withdraw-title = Een revisie intrekken
revision-author-title = De auteur van { $p0 } instellen
revision-incomplete-title = De onvolledige vrijgave van { $p0 } afhandelen?
revision-approve-text = De controleur keurt de opgeslagen inhoud van { $p0 } goed, geschreven door de { $p1 }. De vrijgavepoort wordt eerst op het opgeslagen project uitgevoerd. Daarna wordt de goedkeuring opgeslagen.
revision-no-author = { $p0 } heeft nog geen auteur. Stel die in met Auteur van revisie instellen… en sla dan op.
revision-gate-error = De vrijgavepoort kan niet worden uitgevoerd: { $p0 }.
revision-approve-blocked = { $p0 ->
        [one] De vrijgavepoort heeft 1 fout naast de vier-ogenregel. Corrigeer die eerst of stel die vrij:
       *[other] De vrijgavepoort heeft { $p0 } fouten naast de vier-ogenregel. Corrigeer ze eerst of stel ze vrij:
    }
revision-release-blocked = { $p0 ->
        [one] De vrijgave wordt geblokkeerd door 1 bevinding van de vrijgavepoort:
       *[other] De vrijgave wordt geblokkeerd door { $p0 } bevindingen van de vrijgavepoort:
    }
revision-finding = { $p0 }: { $p1 }
revision-more = en nog { $p0 }
revision-waivers = { $p0 ->
        [one] Goedkeuren erkent ook 1 geldende veiligheidsvrijstelling
       *[other] Goedkeuren erkent ook { $p0 } geldende veiligheidsvrijstellingen
    }.
revision-release-text = De vrijgave doorloopt zes stappen en kan niet ongedaan worden gemaakt:
revision-step-gate = 1. De vrijgavepoort op het opgeslagen project uitvoeren
revision-step-freeze = 2. De nummering van de revisie vastzetten en het project opslaan
revision-step-commit = 3. De projectmap committen in git
revision-step-no-commit = 3. Geen git-commit: de projectmap staat niet in een git-repository
revision-step-archive = 4. Het archief { $p0 } in de map { $p1 } schrijven en verifiëren
revision-step-tag = 5. De git-tag { $p0 } maken
revision-step-no-tag = 5. Geen git-tag
revision-step-stamp = 6. { $p0 } als vrijgegeven markeren en opslaan.
revision-withdraw-text = De intrekking wordt als vermelding na de ingetrokken revisie toegevoegd. De vrijgegeven revisie en het archief blijven behouden.
revision-author-text = De partij met deze rol is de auteur van { $p0 }. De controleur die de revisie goedkeurt, moet een andere rol hebben.
revision-incomplete-text = Een vrijgave van { $p0 } is niet voltooid en heeft het archief { $p1 } achtergelaten.
revision-incomplete-complete = Vrijgave voltooien markeert de revisie als vrijgegeven met dit archief. Staat de projectmap in een git-repository, dan wordt die ook gecommit en getagd.
revision-incomplete-refused = De vrijgave kan niet worden voltooid: { $p0 }.
revision-incomplete-unproven = Er kan niet worden vastgesteld dat dit archief een restant is van een vrijgave uit deze map. Daarom kunt u het hier niet verwerpen. Verwijder het bestand handmatig als u zeker weet dat het een restant is.
release-source = Vrijgave
release-trouble-not-removed = Het vrijgaverecord { $p0 } kon niet worden verwijderd: { $p1 }.
release-trouble-not-read = De vrijgaverecords in de map { $p0 } konden niet worden gelezen: { $p1 }.
release-trouble-not-updated = Het vrijgaverecord van { $p0 } kon niet worden bijgewerkt met de tijd van het archief: { $p1 }. Als de vrijgave na een crash wordt verworpen, blijft het archief behouden.
revision-complete-title = De vrijgave van { $p0 } voltooien?
revision-complete-text = Voltooien markeert { $p0 } als vrijgegeven met het archief { $p1 } en slaat het project op. Dit kan niet ongedaan worden gemaakt.
revision-complete-git = De projectmap staat in een git-repository. Bij het voltooien wordt de map ook gecommit en wordt de tag { $p0 } gemaakt.
revision-discard-title = Het archief van { $p0 } verwerpen?
revision-discard-text = Verwerpen verwijdert het archief { $p0 }. Als deze vrijgave een git-tag heeft gemaakt, wordt die ook verwijderd. { $p1 } blijft open. Dit kan niet ongedaan worden gemaakt.
revision-waiver = { $p0 } op { $p1 }
revision-waiver-gone = een vrijstelling voor een bevinding die de controle niet meer meldt
approve-read-only = het project is alleen-lezen geopend
approve-four-eyes = de { $p0 } is dezelfde partij als de auteur, en de vier-ogenregel vereist een controleur van een andere partij
approve-blocked = { $p0 ->
        [one] de vrijgavepoort heeft 1 fout naast de vier-ogenregel
       *[other] de vrijgavepoort heeft { $p0 } fouten naast de vier-ogenregel
    }
approve-unacknowledged = de geldende veiligheidsvrijstellingen zijn niet erkend in de goedkeuring: { $p0 }
release-error-person = een vrijgave moet door een persoon in het programmavenster worden gestart
release-error-read-only = het project is alleen-lezen geopend
release-error-git-consent = de projectmap staat in een git-repository, dus “Committen en taggen in git” moet aangevinkt zijn om in te stemmen met de commit en de tag { $p0 }
revision-release-cannot = De vrijgave kan niet beginnen: { $p0 }.
release-error-blocked = { $p0 ->
        [one] de vrijgavepoort heeft 1 bevinding die de vrijgave blokkeert
       *[other] de vrijgavepoort heeft { $p0 } bevindingen die de vrijgave blokkeren
    }
release-error-archive-root = de archiefmap { $p0 } kan niet worden gebruikt: { $p1 }
release-error-archive-root-inside = deze map staat in de projectmap, maar het archief moet buiten het project worden bewaard
release-error-archive-root-no-parent = de projectmap heeft geen bovenliggende map waarin de archiefmap kan staan
release-error-incomplete = het archief { $p0 } bestaat al omdat een eerdere vrijgave niet is voltooid, dus gebruik eerst De onvolledige vrijgave afhandelen…
release-error-tag-exists = de git-tag { $p0 } bestaat al en kan niet door een vrijgave worden verplaatst
release-error-git = een git-stap is mislukt voordat het archief werd geschreven, dus er is niets vrijgegeven
release-error-save = het project kon niet worden opgeslagen, dus de vrijgave is gestopt
release-error-generation = het opgeslagen project kon niet worden teruggelezen voor het archief, dus de vrijgave is gestopt
release-error-output = de PDF kon niet worden geschreven, dus de vrijgave is gestopt
release-error-archive = het archief kon niet worden gemaakt, of het kan niet worden gelezen
release-error-write = het archief kon niet worden geschreven, dus de vrijgave is gestopt
release-error-tag = de git-tag kon niet worden gemaakt, dus het archief van deze vrijgave is verwijderd
release-error-stamp = de revisie kon niet als vrijgegeven worden gemarkeerd, dus het archief en de git-tag van deze vrijgave zijn verwijderd
release-error-unsettled = de vrijgave is opgeslagen, maar kan pas in dit venster worden getoond nadat u het project opnieuw hebt geopend
release-error-undecided = de vrijgave kon niet volledig worden opgeslagen, dus open het project opnieuw om de vrijgave te voltooien of af te handelen
release-error-io = { $p0 } kon niet worden gebruikt: { $p1 }
release-error-no-incomplete = er is geen onvolledige vrijgave
release-error-not-completable = de vrijgave kan niet worden voltooid: { $p0 }
release-error-foreign = { $p0 }, en het archief blijft behouden
release-error-unproven = { $p0 }, en het archief blijft behouden tot u de vrijgave ermee voltooit of het bestand handmatig als restant verwijdert
release-error-unproven-kept = { $p0 }, en het archief blijft behouden tot u het bestand handmatig als restant verwijdert
incomplete-damaged = het archief { $p0 } in die map is beschadigd, dus het bijbehorende project is onbekend
incomplete-no-description = het archief { $p0 } in die map heeft geen leesbare beschrijving (ARCHIVE.json), dus het bijbehorende project is onbekend
incomplete-other-project = het archief { $p0 } in die map hoort bij een ander project
incomplete-other-revision = het archief { $p0 } in die map hoort bij een andere revisie
incomplete-changed = het project is veranderd sinds het archief werd geschreven
incomplete-changed-on-disk = { $p0 } is op schijf door een ander programma gewijzigd sinds het project is opgeslagen
incomplete-pending = het project is samengevoegd en sindsdien niet opgeslagen, dus sla het eerst op
incomplete-unreadable = { $p0 } van het project kan niet worden gelezen: { $p1 }
incomplete-not-saved = de projectbestanden in het archief komen niet overeen met het opgeslagen project
incomplete-tag-elsewhere = de git-tag { $p0 } bestaat al en verwijst naar een ander archief
incomplete-no-state-dir = er zijn geen vrijgaverecords, dus er kan niet worden vastgesteld dat het archief { $p0 } een restant uit deze map is
incomplete-no-record = er is geen vrijgave uit deze projectmap bekend die het archief { $p0 } heeft geschreven, dus er kan niet worden vastgesteld dat het een restant uit deze map is
incomplete-other-record = de vrijgave uit deze projectmap heeft een ander bestand met de naam { $p0 } geschreven, dus er kan niet worden vastgesteld dat dit een restant uit deze map is
finding-kind-safety = Veiligheid
finding-kind-conflict = Conflict
finding-kind-completeness = Volledigheid
finding-kind-hygiene = Netheid
finding-kind-integrity = Integriteit
messages-scheme-migration = Migratierapport
messages-fix-all = Alles oplossen ({ $p0 })…
messages-fix-all-like = Alle zoals deze oplossen ({ $p0 })…
check-level-title = Controleniveau
check-level-purpose = Het controleniveau bepaalt hoe streng de tekeningen worden gecontroleerd voordat ze worden uitgegeven.
check-level-pre-delivery = Wat goed moet zijn voordat tekeningen worden uitgegeven, zoals een onderbrekingspunt zonder partner op een andere pagina. Enkele netheidscontroles worden overgeslagen, zoals een structuurcode met een scheidingsteken erin.
check-level-full = Alle controles, ook netheidscontroles zoals een structuurcode met een scheidingsteken erin (=P.01).
messages-offer-cable-type = Kies een kabeltype…
messages-offer-length = Voer de lengte in…
messages-offer-title-page = Vul de titelpagina in…
messages-offer-plc-section = Open het PLC-deel van het artikel…
messages-filter-hint = Meldingen filteren…
messages-filter-all = Alle
messages-filter-clear = Filters wissen
messages-filter-errors-tip = Klik om op fouten te filteren
messages-filter-warnings-tip = Klik om op waarschuwingen te filteren
messages-filter-infos-tip = Klik om op informatie te filteren
messages-filter-waived-tip = Klik om alleen vrijgestelde bevindingen te tonen
messages-view-flat = Platte lijst
messages-view-tree = Groeperen op regel
messages-detail-pane = Meldingdetails
messages-detail-resize = Breedte van meldingdetails aanpassen
messages-detail-target = Doel
messages-detail-goto = Ga naar
messages-detail-fix-options = Oplossingen
messages-detail-no-fix = Geen automatische snelle oplossing voor deze regel.
messages-detail-how-to-fix = Zo lost u het op
messages-detail-fix-preview-note = Toont een voorbeeld voordat de wijzigingen worden toegepast.
messages-detail-fix-opens-note = Opent de plek waar u de oplossing kunt voltooien.
messages-detail-select-hint = Selecteer een bevinding voor details en oplossingen, of dubbelklik om naar de pagina te gaan.
messages-detail-rule-count = { $p0 ->
        [one] 1 bevinding bij deze regel
       *[other] { $p0 } bevindingen bij deze regel
    }
messages-row-fix-tip = Snelle oplossing: { $p0 }
messages-empty-filtered = Geen bevindingen komen overeen met het actieve filter
messages-detail-goto-hint = Naar doel gaan
