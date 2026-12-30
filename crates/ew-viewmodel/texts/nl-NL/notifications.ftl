# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in nl-NL: toasts, banners, announcements, notes, jobs, recovery and history. Every key of
# the en-GB file of the same name, with the same arguments; a message missing here falls back to en-GB. Product and
# file names, rule IDs, command names, key caps, identifiers and units are not translated.

announce-place = { $p0 } plaatsen: { $p1 }, op { $p2 }
announce-place-no-cell = { $p0 } plaatsen: { $p1 }
banner-host-commit = { $p0 } mislukt: { $p1 }
announce-wire-routing = Draad: routeren vanaf { $p0 }. Klik op een aansluitpunt. { $p1 } verwijdert de laatste knik. { $p2 } annuleert.
toast-wire-numbers-on = Draadnummers worden nu op elke pagina van het project afgedrukt, in de PDF en op papier.
toast-wire-numbers-off = Draadnummers worden niet meer afgedrukt op de pagina's van het project.
toast-wire-numbering-potential = Alle draden van een potentiaal krijgen nu het nummer van die potentiaal, in het hele project.
toast-wire-numbering-own = Elke draad krijgt nu weer een eigen nummer, in het hele project.
toast-tool-ended-page = { $p0 } is gestopt omdat een andere pagina is geopend. Kies het opnieuw om daar verder te gaan.
note-wire-number-hidden = Niet op de pagina's getoond.
toast-first-wire = Draad { $p0 } is de eerste draad van dit project. Het nummer wordt niet getoond omdat draadnummers in dit project uit staan.
note-import-numbers = In dit bestand hebben alle draden van een potentiaal hetzelfde nummer. Nummer de draden per potentiaal om die nummers te behouden. Anders heeft elke draad een eigen nummer nodig.
note-action-show-wire-numbers = Draadnummers tonen
toast-box-pin-part = De aansluitingen van het apparaatkader van een artikel worden geschikt in Artikelen. Dat is nu geopend.
toast-box-pin-not-yours = De aansluitingen van dit apparaatkader horen bij het artikel, en dit is geen eigen artikel van u. Gebruik Mijn eigen ervan maken en daarna Schikken… om ze te wijzigen.
toast-box-pin-side-full = Deze zijde van het apparaatkader heeft geen vrij punt voor nog een aansluiting. Maak het kader groter of zet de aansluiting op een andere zijde.
toast-drawn-as-box = { $p0 } heeft geen symbool en wordt als apparaatkader getekend met het gereedschap Black box. Klik op de eerste hoek en dan op de tegenoverliggende hoek.
toast-drawn-as-box-click = { $p0 } heeft geen symbool en wordt getekend als een apparaatkader op maat van de aansluitingen. Klik om het kader te plaatsen. Sleep daarna aan de randen om de maat te wijzigen.
toast-accessory-left-off = { $p0 } weggelaten op { $p1 }. Bij de artikelen van de klemmen staat het nog vermeld voor de andere klemmenstroken.
notice-ip-not-placed = Niet geplaatst: { $p0 }
notice-ip-on-ip = Niet geplaatst: het onderbrekingspunt { $p0 } staat hier al. Plaats het nieuwe op een aansluiting of een vrij rasterpunt.
notice-supply-mark-refused = { $p1 } (voedingsmarkering { $p0 }, geteld vanaf boven)
notice-supply-one-terminal = { $p0 } en { $p1 } zouden allebei bij { $p2 } staan. Wijs de vrije kant van een klem aan om elke markering een eigen klem te geven.
notice-supply-one-potential = { $p0 } en { $p1 } zouden op één potentiaal staan omdat { $p2 } en { $p3 } al verbonden zijn. Plaats ze waar elk een eigen potentiaal heeft.
notice-supply-other-mark = { $p0 } kan niet binnenkomen bij { $p1 } omdat { $p2 } daar al binnenkomt. Wijs een andere klem aan, of selecteer die markering en kies Voeding… om die te wijzigen.
notice-supply-other-name = { $p0 } zou binnenkomen bij { $p1 }, en die klem zit op { $p2 }. Dat zou twee potentialen verbinden. Laat { $p0 } binnenkomen bij een klem die niet op { $p2 } zit. Is het dezelfde geleider, noem die dan { $p2 }.
notice-supply-other-type = { $p0 } komt binnen als { $p1 }, maar { $p2 } bij { $p3 } is { $p4 }. Dat zou twee geleiders verbinden. Laat { $p0 } bij een andere klem binnenkomen, of kies de juiste geleider.
notice-supply-other-voltage = { $p0 } komt binnen met { $p1 }, maar { $p2 } bij { $p3 } heeft { $p4 }. Eén geleider kan geen twee spanningen voeren. Laat { $p0 } bij een andere klem binnenkomen, of voer de juiste spanning in.
notice-ip-too-close = Niet geplaatst: te dicht bij het onderbrekingspunt { $p0 }. Houd verticaal { $p1 } rasterstappen ({ $p2 } mm) afstand, of houd Alt ingedrukt om het toch te plaatsen.
toast-ip-beside-pin = { $p0 } staat naast { $p1 } maar is er niet mee verbonden. Plaats het op de aansluiting, of trek er een draad naartoe.
notice-ip-on-wire = Niet geplaatst: het punt zou op een draad liggen zonder verbinding. Plaats het op een aansluiting of een vrij rasterpunt.
notice-ip-into-box-source = Niet geplaatst: de pijl van een bron zou bij { $p0 } in het apparaatkader liggen. Maak er een doel van, of houd Alt ingedrukt om het naast het kader te plaatsen en trek dan de draad.
notice-ip-into-box-target = Niet geplaatst: de pijl van een doel zou bij { $p0 } in het apparaatkader liggen. Maak er een bron van, of houd Alt ingedrukt om het naast het kader te plaatsen en trek dan de draad.
notice-ip-second-source = Niet geplaatst: { $p0 } heeft al een bron op pagina { $p1 }. Druk op { $p2 } voor een doel, of markeer één bron als de ster.
notice-ip-second-source-unbound = Niet geplaatst: { $p0 } heeft al een bron op pagina { $p1 }. Gebruik { $p2 } voor een doel, of markeer één bron als de ster.
toast-strip-inserted = { $p0 ->
        [one] 1 klem ingevoegd vóór { $p1 }
       *[other] { $p0 } klemmen ingevoegd vóór { $p1 }
    }.
toast-strip-appended = { $p0 ->
        [one] 1 klem ingevoegd aan het einde van { $p1 }
       *[other] { $p0 } klemmen ingevoegd aan het einde van { $p1 }
    }.
toast-strip-moved = { $p0 ->
        [one] { $p1 } verplaatst
       *[other] { $p0 } klemmen van { $p1 } verplaatst
    }.
toast-accessory-added = { $p0 } { $p1 } toegevoegd na { $p2 }.
toast-accessory-added-first = { $p0 } { $p1 } toegevoegd aan het begin van { $p2 }.
toast-accessory-moved = { $p0 } verplaatst tot achter { $p1 }.
toast-accessory-moved-first = { $p0 } verplaatst naar het begin van { $p1 }.
toast-accessory-taken-again = { $p0 } wordt weer gebruikt op { $p1 }.
toast-accessories-removed = { $p0 ->
        [one] 1 toebehoren verwijderd
       *[other] { $p0 } toebehoren verwijderd
    }.
toast-bridged-over = { $p0 } en { $p1 } van { $p2 } gebrugd. De brug loopt over { $p3 }.
toast-terminal-turned = Naar de eerste draad gedraaid. { $p0 } is de { $p1 ->
        [field] veldzijde
       *[other] kastzijde
    }.
toast-sides-swapped = { $p0 ->
        [one] De zijden van 1 klem gewisseld. De draden zitten nu op de andere aansluiting
       *[other] De zijden van { $p0 } klemmen gewisseld. De draden zitten nu op de andere aansluiting
    }.
toast-unbridged = { $p0 ->
        [one] 1 klem uit { $p1 } gehaald
       *[other] { $p0 } klemmen uit { $p1 } gehaald
    }.
toast-cores-swapped = Aders { $p0 } en { $p1 } van { $p2 } verwisseld.
announce-tool = { $p0 }: { $p1 }
announce-selected = { $p0 } geselecteerd
announce-device = { $p0 }, { $p1 }, folio { $p2 }
announce-device-unplaced = { $p0 }, { $p1 }
announce-device-connected = { $p0 }, { $p1 }, { $p2 }
announce-device-kind = Apparaat
announce-cps = { $p0 ->
        [one] 1 aansluitpunt
       *[other] { $p0 } aansluitpunten
    }
announce-wires = { $p0 ->
        [one] 1 draad
       *[other] { $p0 } draden
    }
announce-wire = { $p0 }, { $p1 }, { $p2 } naar { $p3 }
announce-wire-no-potential = { $p0 }, { $p1 } naar { $p2 }
announce-wire-unnumbered = Ongenummerde draad
announce-end-junction = een aftakking
announce-item = { $p0 }, { $p1 }
announce-item-graphic = Grafisch
announce-item-free_text = Tekst
announce-item-wire_marker = Draadaanduiding
announce-item-cable_mark = Kabelmarkering
announce-item-image = Afbeelding
announce-item-surface_view = Plaataanzicht
announce-item-unknown = Pagina-item
announce-junction = Aftakking, folio { $p0 }, { $p1 }
announce-junction-unplaced = Aftakking, { $p0 }
announce-ip = Onderbrekingspunt { $p0 }, folio { $p1 }
announce-ip-unplaced = Onderbrekingspunt { $p0 }
announce-structure-box = Structuurkader { $p0 }
announce-structure-box-plain = Structuurkader
announce-on-folio = { $p0 }, folio { $p1 }
announce-end-point = een aansluitpunt
announce-end-unknown = een uiteinde uit een nieuwere bestandsindeling
job-kind-dxf = DXF-export
toast-export-dxf = DXF-set geëxporteerd, één bestand per pagina, naar { $p0 }: { $p1 }, { $p2 } KiB.
toast-export-dxf-whole = { $p0 ->
        [one] Pagina { $p1 } heeft vormen die een DXF niet kan bijsnijden of doorzichtig maken. Ze zijn volledig en ondoorzichtig getekend
       *[other] Pagina's { $p1 } hebben vormen die een DXF niet kan bijsnijden of doorzichtig maken. Ze zijn volledig en ondoorzichtig getekend
    }.

banner-gpu-init = Het GPU-tekenvlak kon niet starten ({ $p0 }). Het tekenvlak wordt door de CPU getekend.
banner-gpu-lost = Het GPU-tekenvlak is gestopt ({ $p0 }). Het tekenvlak wordt door de CPU getekend tot u het programma opnieuw start.
banner-gpu-no-software-adapter = --no-gpu: er is geen software-adapter gevonden. Het venster gebruikt { $p0 } en het tekenvlak wordt door de CPU getekend.
banner-recovery = Dit project heeft wijzigingen die niet zijn opgeslagen en is daarom alleen-lezen geopend. Open het opnieuw en kies Herstellen om ze terug te halen.
banner-locked-here = Dit project is al open op deze computer en is hier daarom alleen-lezen geopend. Sluit het daar en open het hier opnieuw om het te bewerken.
banner-locked-elsewhere = { $p0 } heeft dit project open op { $p1 } en het is hier daarom alleen-lezen geopend. Open het opnieuw zodra het daar is gesloten.
banner-locked-in-use = Dit project is in gebruik en is daarom alleen-lezen geopend. Open het later opnieuw om het te bewerken.
banner-locked-unsure = Dit project is mogelijk nog ergens anders open en is daarom alleen-lezen geopend. Open het opnieuw om het hier te bewerken.
banner-read-only = Dit project is alleen-lezen geopend: { $p0 }.
# A read-only project whose damaged library copy a device uses.
banner-damaged-copy = Dit project is alleen-lezen geopend. Het apparaat { $p0 } gebruikt een beschadigde bibliotheekkopie van artikel { $p1 } uit { $p2 }. Werk de kopie eerst bij vanuit de bibliotheek.
banner-damaged-copy-unnamed = Dit project is alleen-lezen geopend. Het apparaat { $p0 } gebruikt een beschadigde bibliotheekkopie van het artikel. Werk de kopie eerst bij vanuit de bibliotheek.
banner-damaged-copy-record = Dit project is alleen-lezen geopend omdat { $p0 } beschadigd is. Werk de kopie eerst bij vanuit de bibliotheek.
banner-damaged-copy-left-out = Dit project is alleen-lezen geopend omdat { $p0 } beschadigd is. Werk de kopie bij vanuit de bibliotheek, of maak met Opslaan als een projectkopie zonder deze bibliotheekkopie.
# Two or more damaged copies that a Save As leaves out.
banner-damaged-copies-left-out = Dit project is alleen-lezen geopend omdat { $p0 } beschadigd zijn. Werk de kopieën bij vanuit hun bibliotheken, of maak met Opslaan als een projectkopie zonder deze bibliotheekkopieën.
# The same banners when no library on this computer holds a damaged copy: no update is offered.
banner-damaged-copy-unnamed-no-library = Dit project is alleen-lezen geopend. Het apparaat { $p0 } gebruikt een beschadigde bibliotheekkopie van het artikel. De kopie kan niet worden bijgewerkt omdat geen bibliotheek op deze computer het artikel bevat.
banner-damaged-copy-record-no-library = Dit project is alleen-lezen geopend omdat { $p0 } beschadigd is. De kopie kan niet worden bijgewerkt omdat geen bibliotheek op deze computer het origineel bevat.
banner-damaged-copy-left-out-no-library = Dit project is alleen-lezen geopend omdat { $p0 } beschadigd is. Geen bibliotheek op deze computer bevat het origineel. Maak met Opslaan als een projectkopie zonder deze bibliotheekkopie.
banner-damaged-copies-left-out-no-library = Dit project is alleen-lezen geopend omdat { $p0 } beschadigd zijn. Geen bibliotheek op deze computer bevat de originelen. Maak met Opslaan als een projectkopie zonder deze bibliotheekkopieën.
banner-findings = { $p0 ->
        [one] Bij het openen van het project is 1 integriteitsbevinding gevonden
       *[other] Bij het openen van het project zijn { $p0 } integriteitsbevindingen gevonden
    }.
banner-settings-bad = Het instellingenbestand kon niet worden gelezen. De standaardinstellingen worden gebruikt en het oude bestand is bewaard als { $p0 }.
banner-settings-write = De instellingen konden niet worden opgeslagen.
banner-session-record-stopped = De opname van de sessie is gestopt omdat het bestand niet kon worden geschreven. Alles wat al was opgenomen, is bewaard.
banner-dismiss = Sluiten
toast-save-as-left-out = Opgeslagen als { $p0 } zonder { $p1 }, die beschadigd is.
toast-save-as-left-out-many = Opgeslagen als { $p0 } zonder { $p1 }, die beschadigd zijn.
toast-damaged-copies-updated = Bijgewerkt vanuit bibliotheek: { $p0 }.
toast-damaged-copies-not-updated = Bijgewerkt vanuit bibliotheek: { $p0 }. Niet bijgewerkt, omdat geen bibliotheek op deze computer een leesbare versie heeft: { $p1 }.
toast-saved-unreleased-format = Opgeslagen in een formaat dat nog niet is uitgebracht. Uitgebrachte versies van ElektraWatt openen dit project alleen-lezen.
banner-no-file-dialog = De bestandsdialoog is niet beschikbaar omdat de dienst xdg-desktop-portal niet actief is. Start de portal van uw bureaublad (bijvoorbeeld xdg-desktop-portal-gtk of -kde) of geef het project mee op de opdrachtregel.
banner-sample = Dit is het voorbeeldproject. Het is alleen-lezen geopend. Gebruik Opslaan als om een eigen kopie te maken.
banner-tutorial-copy = Voor de zelfstudies is een nieuwe kopie van het voorbeeldproject gemaakt.
banner-imported = { $p0 } geïmporteerd: { $p1 }, { $p2 }, { $p3 } in het migratierapport.
banner-import-no-content = De starterbibliotheek is niet gevonden. Symbolen die het project gebruikt, kunnen ontbreken.
banner-import-map = { $p0 } naast het bestand is gelezen ({ $p1 }). In het migratierapport staat waaraan elke rij is gekoppeld.
banner-journal-discarded = De niet-opgeslagen wijzigingen van de eerdere sessie zijn verworpen. Het project is open om te bewerken.
banner-workspace-bad = Het werkruimtebestand { $p0 } kon niet worden gelezen. De ingebouwde indeling wordt gebruikt en het bestand is niet gewijzigd.
banner-workspace-write = Het werkruimtebestand kon niet worden opgeslagen.
banner-wizard-done = De bedrijfsstandaard is geschreven naar { $p0 }. Nieuwe projecten beginnen ermee.
toast-set = { $p0 } ingesteld op { $p1 } { $p2 }.
toast-set-things = { $p0 } ingesteld op { $p1 }.
toast-preview-left = Het voorbeeld van { IN_SENTENCE($p0) } is gesloten zonder Toepassen. Er is niets gewijzigd.
toast-tag-proposal = Kenmerk { $p0 }: teller { $p1 } is toegekend door online nummering.
toast-joined = Bij { $p0 } ({ $p1 }) gevoegd op { $p2 }.
toast-joined-dropped = { $p0 }; { $p1 }.
toast-strip-new = Nieuwe klemmenstrook. De strook krijgt een kenmerk als u de eerste klem plaatst, bijvoorbeeld { $p0 }. Gebruik Tekenen ▸ Klem… om klemmen te plaatsen.
toast-strip-new-tagged = Nieuwe klemmenstrook { $p0 }. Gebruik Tekenen ▸ Klem… om klemmen te plaatsen.
toast-strip-new-no-example = Nieuwe klemmenstrook. De strook krijgt een kenmerk als u de eerste klem plaatst. Gebruik Tekenen ▸ Klem… om klemmen te plaatsen.
toast-strip-new-for-terminal = De klem komt op een nieuwe klemmenstrook. Klik om de klem te plaatsen.
toast-export-pdf = { $p0 } geëxporteerd: { $p1 }, { $p2 } KiB, in { $p3 }.
toast-export-replaced = { $p0 ->
        [one] Eerder bestand met deze naam vervangen
       *[other] Eerdere bestanden met deze namen vervangen
    }.
toast-structure-new = { $p1 } gemaakt ({ $p0 }).
toast-structure-merged = { $p0 } samengevoegd in { $p1 }.
toast-layout-relocated = De layout van { $p0 } is verplaatst naar { $p1 }.
toast-external-ref-new = Externe verwijzing { $p0 } gemaakt. Gebruik het gereedschap Onderbrekingspunt om er via dit label een extern punt aan te koppelen.
toast-ip-deleted-wire = Onderbrekingspunt { $p0 } en de draad die erop aansloot verwijderd.
toast-ip-deleted-wires = Onderbrekingspunt { $p0 } en de { $p1 } draden die erop aansloten verwijderd.
toast-ips-deleted-wire = Onderbrekingspunten { $p0 } en de draad die erop aansloot verwijderd.
toast-ips-deleted-wires = Onderbrekingspunten { $p0 } en de { $p1 } draden die erop aansloten verwijderd.
toast-device-unplaced = { $p0 } heeft geen symbool meer op een pagina. Het staat nog wel in de navigator Apparaten en de stuklijst.
toast-device-unplaced-no-part = { $p0 } heeft geen symbool meer op een pagina. Het staat nog wel in de navigator Apparaten.
toast-deleted-wires = { $p0 ->
        [one] 1 draad die op de verwijderde symbolen aansloot, is ook verwijderd
       *[other] { $p0 } draden die op de verwijderde symbolen aansloten, zijn ook verwijderd
    }.
toast-cut = { $p1 } geknipt. { $p0 ->
        [one] Het wordt
       *[other] Ze worden
    } verplaatst als u plakt.
toast-cut-moved = { $p0 } verplaatst naar { $p1 }.
toast-terminals-removed = { $p0 ->
        [one] { $p1 } is uit de strook en het project verwijderd
       *[other] { $p1 } zijn uit de strook en het project verwijderd
    }.
toast-terminals-removed-parts = { $p0 ->
        [one] Het artikel { $p1 } is mee verwijderd
       *[other] De artikelen zijn mee verwijderd: { $p1 }
    }.
toast-terminals-removed-bridge = De brug over { $p0 } is weg.
toast-terminals-removed-bridge-left = De brug over { $p0 } verbindt nu { $p1 }.
toast-terminals-undrawn = { $p0 ->
        [one] 1 klem is nergens meer getekend. De klem blijft in het project en in de lijsten staan
       *[other] { $p0 } klemmen zijn nergens meer getekend. Ze blijven in het project en in de lijsten staan
    }.
toast-cables-connect-nothing = { $p0 ->
        [one] { $p1 } is nergens meer op aangesloten. De kabel blijft in het project en in de lijsten staan
       *[other] { $p1 } zijn nergens meer op aangesloten. Ze blijven in het project en in de lijsten staan
    }.
toast-devices-unplaced = { $p0 } hebben geen symbool meer op een pagina. Ze staan nog wel in de navigator Apparaten en de stuklijst.
toast-devices-unplaced-no-part = { $p0 } hebben geen symbool meer op een pagina. Ze staan nog wel in de navigator Apparaten.
toast-paste-ip-continues = Het geplakte onderbrekingspunt { $p0 } houdt zijn naam en sluit aan op { $p0 } bij { $p1 }.
toast-paste-fitted = { $p0 ->
        [one] De geplakte items zijn uitgelijnd op het raster van { $p1 } van deze pagina. Eén item is verplaatst en de draden zijn opnieuw getekend. Ongedaan maken herstelt alles in één stap
       *[other] De geplakte items zijn uitgelijnd op het raster van { $p1 } van deze pagina. { $p0 } items zijn verplaatst en hun draden zijn opnieuw getekend. Ongedaan maken herstelt alles in één stap
    }.
toast-page-grid-set = Pagina { $p0 } heeft nu het raster van { $p1 }.
toast-page-grid-fitted-none = Pagina { $p0 } heeft nu het raster van { $p1 }. Alle items stonden al op het raster en de draden zijn opnieuw getekend. Ongedaan maken herstelt alles in één stap.
toast-page-grid-fitted = Pagina { $p0 } heeft nu het raster van { $p1 }. { $p2 } items zijn op het raster gezet en de draden zijn opnieuw getekend. Ongedaan maken herstelt alles in één stap.
toast-wires-unrouted = { $p0 ->
        [one] Voor één draad is geen route gevonden. Die is als dunne streepjeslijn getekend. Zet de items verder uit elkaar en kies Routeren
       *[other] Voor { $p0 } draden is geen route gevonden. Ze zijn als dunne streepjeslijnen getekend. Zet de items verder uit elkaar en kies Routeren
    }.
toast-device-retagged = { $p0 } (nu { $p1 })
toast-placed-connected = { $p0 ->
        [one] { $p1 } en { $p3 } verbonden met { $p4 }
       *[other] { $p1 } en { $p2 } verbonden: { $p3 } met { $p4 } en nog { $p5 }
    }.
toast-place-without-wires = Alt+klik of { $p0 } plaatst zonder te verbinden.
toast-screwed-in = { $p0 } slangen verwijderd. Elk apparaat is nu rechtstreeks in de poort geschroefd.
toast-turned-round = { $p0 } omgedraaid. De poorten zijn verwisseld en er is geen leiding verplaatst.
toast-placed = { $p0 } geplaatst op { $p1 }.
toast-placed-no-cell = { $p0 } geplaatst.
toast-one-symbol = { $p0 } is als één symbool getekend.
toast-one-symbol-many = { $p0 } apparaten zijn elk als één symbool getekend.
toast-retagged = { $p0 }: het kenmerk van een apparaat komt van de pagina met het eigen apparaatkader, niet van een buspagina.
toast-place-retagged = { $p0 }: een kenmerk volgt de pagina waarop zijn apparaat getekend staat.
toast-terminals-to-strip = { $p0 ->
        [one] { $p1 } is nu { $p2 }
       *[other] { $p1 } zijn nu { $p2 }
    }.
toast-strip-tag-follows = Klemmenstrook { $p0 } heet nu { $p1 }: de eerste klem staat op een andere pagina.
toast-paste-notices = Plakken: { $p0 }.
note-list-more = nog { $p0 }
toast-paste-moved-terminals = { $p0 } klemmen van { $p1 } verplaatst naar { $p2 }.
toast-paste-moved-terminal = 1 klem van { $p1 } verplaatst naar { $p2 }.
toast-paste-moved = { $p0 } symbolen verplaatst naar { $p2 }.
toast-paste-moved-symbol = 1 symbool verplaatst naar { $p2 }.
toast-placed-in-wire = { $p0 } en daar in de draad opgenomen.
toast-placed-in-tube = { $p0 } en daar in de slang opgenomen.
toast-placed-moved = { $p1 } rasterstappen naar rechts omdat { $p0 } al een klem op het klikpunt heeft.
toast-placed-moved-down = { $p1 } rasterstappen naar beneden omdat { $p0 } al een klem op het klikpunt heeft.
# After the first cable that took the cores of its part, named in a sentence of its own.
toast-more-cables-cored = { $p0 ->
        [one] Nog 1 kabel neemt de aders van zijn artikel over
       *[other] Nog { $p0 } kabels nemen de aders van hun artikel over
    }.
# After the first few pins that stand on a pin of another symbol, each named in a sentence of its own.
toast-more-pins-on-one-point = { $p0 ->
        [one] Nog 1 aansluiting ligt op dezelfde manier op een andere aansluiting
       *[other] Nog { $p0 } aansluitingen liggen op dezelfde manier op andere aansluitingen
    }.
toast-placed-and-moved = { $p0 }, { $p1 }.
toast-ip-connected = { $p0 } geplaatst op { $p1 }. Alt+klik of { $p2 } plaatst het los.
toast-ip-external-connected = Extern punt { $p0 } geplaatst op { $p1 }. Alt+klik of { $p2 } plaatst het los.
toast-ip-placed-source = { $p0 } op { $p1 } gaat verder op { $p2 }.
toast-ip-placed-source-no-cell = { $p0 } gaat verder op { $p2 }.
toast-ip-placed-source-lone = { $p0 } op { $p1 } heeft nog geen doel. Plaats er een waar de potentiaal aankomt.
toast-ip-placed-source-lone-no-cell = { $p0 } heeft nog geen doel. Plaats er een.
toast-ip-placed-target = { $p0 } op { $p1 } loopt door vanaf { $p2 }.
toast-ip-placed-target-no-cell = { $p0 } loopt door vanaf { $p2 }.
toast-ip-placed-target-lone = { $p0 } op { $p1 } heeft nog geen bron. Klik er met rechts op voor Binnenkomende voeding markeren…, of plaats er een waar de potentiaal vertrekt.
toast-ip-placed-target-lone-no-cell = { $p0 } heeft nog geen bron. Plaats er een of klik met rechts om de voeding te markeren.
toast-undo = Ongedaan maken
toast-close = Sluiten
# Een toast die opnieuw zegt wat de zichtbare toast van zijn sleutel zegt, met het aantal keren op rij.
note-said-again = { $p0 } ({ $p1 }×)
toast-open = Openen
toast-open-file = { $p0 } openen
toast-export-cancelled = Export geannuleerd. Er is geen bestand geschreven.
toast-export-failed = Exporteren mislukt: { $p0 }.
toast-export-internal = Exporteren mislukt: een interne fout.
toast-recovered = { $p0 ->
        [one] 1 wijziging hersteld. Sla op om die te bewaren
       *[other] { $p0 } wijzigingen hersteld. Sla op om ze te bewaren
    }.
toast-bridged = { $p0 ->
        [one] 1 brug toegevoegd tussen { $p1 } klemmen
       *[other] { $p0 } bruggen toegevoegd tussen { $p1 } klemmen
    }.
toast-check-door-closes = De deur van { $p0 } sluit vrij. Niets erachter raakt de gesloten deur.
toast-check-door-clear-by = De deur van { $p0 } sluit vrij. De vrije ruimte achter de gesloten deur is minstens { $p1 } mm.
toast-check = Controle: { $p0 }.
toast-marker-count = { $p0 ->
        [one] 1 draad heeft een aanduiding
       *[other] { $p0 } draden hebben een aanduiding
    }.
job-kind-pdf = PDF-export
job-kind-print = Afdrukset
toast-print-printed = { $p0 } naar de printer gestuurd.
toast-print-opened = { $p0 } geopend in uw PDF-viewer.
toast-print-fallback-printer = Afdrukken via de afdrukdialoog is mislukt, dus { $p0 } is naar de standaardprinter gestuurd.
toast-print-fallback-viewer = Afdrukken kon niet starten, dus { $p0 } is in uw PDF-viewer geopend. Druk het daar af.
toast-print-failed = Afdrukken mislukt: { $p0 }. Exporteer een PDF en druk die af vanuit uw PDF-viewer.
print-cause-lp-missing = het CUPS-commando lp is niet geïnstalleerd
print-cause-printer-with-viewer = de printer moet in de PDF-viewer worden gekozen
print-cause-not-installed = { $p0 } is niet geïnstalleerd
print-cause-spawn = { $p0 } kon niet worden gestart: { $p1 }
print-cause-stopped = het afdrukken stopte onverwacht
print-cause-not-opened = het systeem kon het afdrukbestand niet openen (antwoord van het systeem: { $p0 })
print-cause-exit = { $p0 } stopte met afsluitcode { $p1 }
print-cause-killed = { $p0 } werd door het systeem gestopt
print-cause-said = { $p0 } en schreef “{ $p1 }”
print-cause-io = het afdrukbestand kon niet worden geschreven: { $p0 }
print-cause-cancelled = u hebt het afdrukken geannuleerd
print-cause-portal = de afdrukdialoog van het systeem kon niet worden gebruikt
print-cause-no-program = er is geen programma op dit systeem dat een PDF-bestand kan openen
print-cause-step = { $p0 }: { $p1 }
print-os-denied = de toegang werd geweigerd
print-os-memory = het systeem heeft te weinig geheugen
print-step-dialog = de afdrukdialoog van Windows kon niet worden getoond
print-step-no-printer = de afdrukdialoog van Windows leverde geen printer op
print-step-open = de printer { $p0 } kon niet worden geopend
print-step-start-doc = de printer begon niet aan het document
print-step-paper = de printer accepteerde het papier van pagina { $p0 } niet
print-step-resolution = de printer meldt geen resolutie
print-step-start-page = de printer begon niet aan pagina { $p0 }
print-step-render = pagina { $p0 } kon niet worden getekend op { $p1 } × { $p2 } pixels
print-step-band = de printer accepteerde pagina { $p0 } niet
print-step-end-page = de printer maakte pagina { $p0 } niet af
print-step-end-doc = de printer maakte het document niet af
toast-print-cancel-late-printer = { $p0 } was al naar de printer gestuurd toen u annuleerde. Annuleer het in de afdrukwachtrij van het systeem.
toast-print-cancel-late-viewer = { $p0 } was al geopend in uw PDF-viewer toen u annuleerde. Sluit het daar.
job-cause-internal = een interne fout
job-cause-check-folder = { $p0 }. Controleer of de map beschrijfbaar is en het bestand niet in een ander programma open is.
job-phase-building = pagina's opbouwen
job-phase-drawing = pagina's tekenen
job-phase-writing = het bestand schrijven
job-as-of = stand van revisie { $p0 }
job-progress = pagina { $p0 } van { $p1 }
job-elapsed = { $p0 } s
job-cancel = Annuleren
job-done = { $p0 ->
        [one] 1 pagina, { $p1 } KiB
       *[other] { $p0 } pagina's, { $p1 } KiB
    }
job-now = rev { $p0 } geëxporteerd. Het project staat nu op rev { $p1 }.
job-cancelled = geannuleerd. Er is geen bestand geschreven.
job-failed = mislukt: { $p0 }
notifications-title = Notificaties
notifications-empty = Geen notificaties
recovery-title = Niet-opgeslagen wijzigingen herstellen?
recovery-text = ElektraWatt is gestopt voordat de laatste wijzigingen aan { $p0 } waren opgeslagen.
recovery-count = Niet-opgeslagen wijzigingen: { $p0 }
recovery-last-change = Laatste wijziging: { $p0 }
recovery-last-change-utc = { $p0 } UTC
elapsed-just-now = zojuist
elapsed-minutes = { $p0 ->
        [one] 1 minuut geleden
       *[other] { $p0 } minuten geleden
    }
elapsed-hours = { $p0 ->
        [one] 1 uur geleden
       *[other] { $p0 } uur geleden
    }
elapsed-days = { $p0 ->
        [one] 1 dag geleden
       *[other] { $p0 } dagen geleden
    }
recovery-moved = Het project is sindsdien op schijf gewijzigd.
recovery-discard = Verwerpen…
recovery-failed-moved = dezelfde gegevens zijn ook in het project op schijf gewijzigd. Gebruik het samenvoegpaneel om de wijzigingen te herstellen.
recovery-failed-replay = de niet-opgeslagen wijzigingen konden niet op het project worden toegepast
recovery-failed-in-use = het project is nu ergens anders open
recovery-failed = Herstellen mislukt: { $p0 }
edit-here-title = Dit project hier bewerken?
edit-here-text = { $p0 } is mogelijk nog ergens anders open. Als u het hier bewerkt, kan het daar niet meer worden opgeslagen.
edit-here-button = Hier bewerken
edit-here-last-seen = Laatst gebruikt op { $p0 } door { $p1 }, { $p2 }
edit-here-last-seen-no-record = Laatst gebruikt { $p0 }
toast-dismiss = Sluiten
toast-name = Notificatie
announce-copied = { $p0 } gekopieerd
toast-copied = { $p0 } gekopieerd. Plak met { $p1 } en klik om de kopie te plaatsen.
toast-paste-cut-elsewhere = Als kopie geplakt. De originelen staan nog in hun project.
toast-not-copied = Niet gekopieerd: { $p0 }.
not-copied-bonds = { $p0 ->
        [one] 1 potentiaalverbinding
       *[other] { $p0 } potentiaalverbindingen
    }
not-copied-bridges = { $p0 ->
        [one] 1 brug
       *[other] { $p0 } bruggen
    }
not-copied-cables = { $p0 ->
        [one] 1 kabel
       *[other] { $p0 } kabels
    }
not-copied-images = { $p0 ->
        [one] 1 afbeelding
       *[other] { $p0 } afbeeldingen
    }
not-copied-annotations = { $p0 ->
        [one] 1 draadaanduiding
       *[other] { $p0 } draadaanduidingen
    }
banner-paste-refused = Niet geplakt: { $p0 }
notices-title = Kennisgevingen van derden
notices-generated-missing = De kennisgevingen van de Rust-crates worden voor elke release gegenereerd (THIRD-PARTY-NOTICES.txt naast de applicatie). Deze build bevat ze niet.
toast-valve-added = { $p0 } toegevoegd op positie { $p1 } van { $p2 }. Klik om het symbool te plaatsen.
toast-valve-seated = { $p0 } toegevoegd op positie { $p1 } van { $p2 }, in zijn cel.
toast-seat-valve = { $p0 } is nu het ventiel op positie { $p1 } van { $p2 }.
toast-seat-plate = { $p0 } is nu een voedingsplaat van { $p1 }.
toast-seat-full = Het ventieleiland heeft geen vrije ventielpositie. { $p0 } blijft een los ventiel.
toast-seat-own = { $p0 } kan niet op een ventieleiland worden gebruikt. Het heeft een eigen spoel die met draden wordt aangesloten, of het is geen ventiel. Het blijft een los apparaat.
toast-position-held = Positie { $p0 } van { $p1 } is bezet door { $p2 }. Kies Omwisselen om de twee te verwisselen.
toast-solenoid-draw = Klik waar magneetspoel { $p0 } van { $p1 } komt op pagina { $p2 }.
toast-sensor-draw = Klik waar sensor { $p0 } komt op pagina { $p1 }.
toast-sensor-plugged = { $p0 } in { $p1 } gestoken.
toast-sensors-plugged = Ingestoken: { $p0 }.
toast-sensors-unmounted = { $p0 } is niet meer op een actuator gemonteerd. De sensor en de draden blijven behouden.
toast-zoom-way-back = Ver ingezoomd. Gebruik { $p0 }, of Pagina passend rechtsonder op de pagina, om de hele pagina weer te tonen.
toast-plug-draw = Klik waar de stekker van { $p0 } komt op pagina { $p1 }.
toast-bind-off-card = { $p0 } zit niet op de module { $p1 }. Verbind { $p0 } eerst met een aansluiting van { $p1 }.
toast-bind-off-card-untagged = Het aansluitpunt zit niet op de module { $p0 }. Kies een aansluiting van de module, of de spoel van een ventiel erop.
toast-bind-module-undrawn = { $p0 } staat nog niet op een schemapagina. Klik in het PLC-paneel met rechts op { $p0 } en kies Hier plaatsen op een schemapagina. Zet het kanaal daarna op de aansluiting.
toast-bind-wired-pins = { $p0 } is met { $p2 } aansluitingen van { $p1 } verbonden ({ $p3 }). Zet het kanaal op de juiste aansluiting van de module.
toast-bind-no-position = { $p0 } kan niet op het ventieleiland { $p1 } worden geplaatst. Er is geen ventielpositie vrij, of { $p0 } zit op een andere samenstelling.
toast-bind-done = { $p0 } gekoppeld aan { $p1 }.
toast-bind-wired = { $p0 } gekoppeld aan { $p1 }, waarop { $p2 } is aangesloten.
toast-bind-attached = { $p0 } aan { $p1 } gekoppeld op positie { $p2 } en { $p3 } gekoppeld aan { $p4 }.
toast-cards-attached = { $p0 } aan { $p1 } gekoppeld.
toast-card-waits = { $p0 } heeft nog geen station. Sleep de module in het PLC-paneel op het station, of klik er daar onder Modules zonder station met rechts op en kies Koppelen aan.
toast-card-waits-cpu = { $p0 } heeft nog geen station. Maak er een met Nieuw station…. De module wordt dan in het rek geplaatst.
toast-plc-export = { $p0 } geëxporteerd: { $p1 }, { $p2 }, { $p3 }, { $p4 }.
toast-plc-import = { $p0 } geïmporteerd.
toast-medium-shared = De circuits van { $p0 } hebben nu { $p1 }.
toast-medium-own = { $p0 } heeft nu een eigen medium: { $p1 }.
note-action-medium-own = Nieuw medium voor { $p0 }
toast-medium-new = Medium { $p0 } toegevoegd.
toast-line-medium = De slang voert nu { $p0 }.
toast-fluid-settings = De standaardslang is nu { $p0 }. Die wordt gebruikt voor elke slang zonder eigen slangartikel.
toast-fluid-settings-no-size = Het project heeft geen standaardmaat voor slangen meer. Elke slang gebruikt de maat van het medium of een eigen maat.
toast-leakage = Lektoeslag { $p0 } %. Deze is inbegrepen in het totaal van elke voeding.
toast-load-warning = Waarschuwing boven een belastingsgraad van { $p1 } %. { $p0 ->
        [0] Geen cilinder zit erboven
        [one] 1 cilinder zit erboven
       *[other] { $p0 } cilinders zitten erboven
    }.
toast-bind-displaced = { $p0 } was daar gekoppeld en is nu losgekoppeld.
job-kind-table = Tabelexport
job-kind-import = Tekeningimport
job-kind-read = Importbestand lezen
job-done-table = { $p0 } KiB
job-kind-package = Pakket
job-done-package = { $p0 ->
        [one] 1 bestand
       *[other] { $p0 } bestanden
    }
toast-package-draft = { $p0 ->
        [one] Het conceptpakket { $p1 } is geschreven: 1 bestand
       *[other] Het conceptpakket { $p1 } is geschreven: { $p0 } bestanden
    }.
toast-package = { $p0 ->
        [one] Het pakket { $p1 } is geschreven: 1 bestand
       *[other] Het pakket { $p1 } is geschreven: { $p0 } bestanden
    }.
toast-export-table = { $p0 } geëxporteerd: { $p1 } KiB, in { $p2 }.

toast-table-imported = { $p0 ->
        [one] 1 gewijzigde cel geïmporteerd uit { $p1 }
       *[other] { $p0 } gewijzigde cellen geïmporteerd uit { $p1 }
    }.
toast-check-qualified = Controle · { $p1 }: { $p0 }.
toast-section-new = Sectie { $p0 } { $p1 } gemaakt, pagina's { $p2 } tot en met { $p3 }. Nieuwe pagina's met een nummer in dat bereik worden eraan toegevoegd.
toast-page-new-section = Pagina { $p0 } gemaakt: { $p1 }.
history-header = { $p0 ->
        [one] { $p0 } stap · cursor op { $p1 }
       *[other] { $p0 } stappen · cursor op { $p1 }
    }
history-empty = Nog niets om ongedaan te maken
history-not-undoable = niet ongedaan te maken
history-changes-title = Wijzigingen van stap { $p0 }
history-redo = ongedaan gemaakt
# The text protocol's answer to a step that changed the project: the step's title and its pages.
history-changed-on = { $p0 } op { $p1 }
list-and-more = { $p0 } en nog { $p1 }
# Wat Ongedaan maken of Opnieuw terugnam of opnieuw deed, en waar.
history-undone = Ongedaan gemaakt: { $p0 }
history-redone = Opnieuw gedaan: { $p0 }
note-action-go-to-page = Naar pagina
note-action-show-messages = Meldingen tonen
note-action-wheel-scrolls = Wiel schuift de pagina
note-action-route-his = Ook deze routeren…
note-action-use-now = Nu gebruiken
note-action-use-for = Gebruiken voor { $p0 }…
history-redo-to = Tot hier opnieuw
history-origin-gui = handmatig
history-origin-from = uit { $p0 }
history-origin-external = gewijzigd op schijf
history-origin-import = import
history-origin-merge = samenvoeging
history-origin-fix = snelle oplossing { $p0 }
toast-pages-copied = { $p0 ->
        [one] 1 pagina gekopieerd: { $p1 }
       *[other] { $p0 } pagina's gekopieerd: { $p1 }
    }.
toast-copy-notices = Kopie: { $p0 }.
history-header-kept = oudste bewaard: stap { $p0 } · { $p1 } MB van { $p2 } MB
note-macro-saved = { $p0 } { $p1 } opgeslagen in { $p2 }
announce-variable = { $p0 } is een variabele van de volgende macro
toast-part-new = Artikel { $p0 } toegevoegd aan het project.
toast-part-new-library = Artikel { $p0 } toegevoegd aan het project en aan { $p1 }.
toast-part-new-library-with = Artikel { $p0 } toegevoegd aan het project, en aan { $p1 } samen met { $p2 }.
toast-part-kept = { $p0 } opgeslagen in Mijn artikelen.
toast-part-kept-with = { $p0 } opgeslagen in Mijn artikelen, samen met { $p1 }.
toast-part-kept-newer = Mijn artikelen bevat een nieuwere { $p0 }. Dit project gebruikt nu die versie: { $p1 }.
toast-part-kept-there = { $p0 } stond al in Mijn artikelen. Dit project gebruikt nu die versie: { $p1 }.
toast-part-chosen = { $p0 } heeft nu { $p1 }.
toast-accessory-part-chosen = { $p0 } vervangen door { $p1 }.
toast-part-chosen-many = { $p0 } hebben nu { $p1 }.
toast-part-used-for = { $p0 } wordt nu gebruikt voor { $p1 }.
toast-part-taken-off = { $p0 } verwijderd.
toast-part-taken-off-many = { $p0 } verwijderd.
toast-place-contact = Contact plaatsen
toast-part-removed = Artikel verwijderd.
banner-keymap-refused = Het toetsenindelingsbestand is niet geldig: { $p0 }. De voorinstelling { $p1 } wordt gebruikt en het bestand is bewaard als { $p2 }.
banner-keymap-write = De toetsenindeling kon niet worden opgeslagen.
banner-keymap-unread = Het toetsenindelingsbestand kon niet worden gelezen ({ $p0 }). De voorinstelling { $p1 } wordt gebruikt en het bestand is niet gewijzigd.
banner-keymap-refused-kept = Het toetsenindelingsbestand is niet geldig: { $p0 }. De voorinstelling { $p1 } wordt gebruikt. Het bestand is niet gewijzigd omdat er geen reservekopie van kon worden gemaakt.
banner-keymap-kept = De toetsenindeling geldt tot u het programma sluit, maar is niet opgeslagen. Het bestand keymap.toml is niet gewijzigd.
toast-revision-approved = Revisie { $p0 } goedgekeurd en opgeslagen.
toast-revision-released = Revisie { $p0 } vrijgegeven als { $p1 }.
toast-revision-withdrawn = Revisie { $p0 } ingetrokken.
toast-revision-author = De { $p1 } is nu de auteur van { $p0 }.
toast-revision-discarded = De onvolledige vrijgave van { $p0 } verworpen.
toast-release-troubles = De vrijgave is voltooid met waarschuwingen ({ $p0 }). Zie Meldingen.
toast-bus-line-no-cable = Buslijn getekend. Er is nog geen kabel.
note-action-choose-cable = Kabel kiezen…
note-action-show-all = Alles tonen
note-action-choose-bridge-part = Brugartikel kiezen…
toast-locate-devices = Locatie van { $p0 } ingesteld op { $p1 }. In Ongeplaatste apparaten staat nu wat op de plaat moet.
toast-legend-tags = Legenda toegevoegd. De apparaten tonen hun kenmerken, niet de nummers uit de legenda.
toast-devices-location = { $p0 ->
        [one] Het apparaat heeft nu de locatie { $p1 }
       *[other] { $p0 } apparaten hebben nu de locatie { $p1 }
    }.
toast-auto-fill = { $p0 } geplaatst op { $p1 }.
toast-gland-face-full = Dit vlak is vol. De nieuwe wartels staan in de randmarge. Verplaats ze of gebruik een ander vlak.
toast-auto-fill-left = { $p0 } geplaatst op { $p1 }, { $p2 }.
toast-enclosure-new = Kast { $p0 } bij { $p1 } gemaakt.
toast-enclosure-new-shown = Kast { $p0 } bij { $p1 } gemaakt. De montageplaat staat op de pagina.
toast-enclosure-drawn = { $p0 } van { $p1 } getekend op pagina { $p2 }.
toast-enclosure-new-page = Kast { $p0 } bij { $p1 } gemaakt en getekend op de nieuwe paneellayoutpagina { $p2 }.
toast-convert = Omzetten in verbinding
toast-show-block = Rapportblok tonen
note-action-select-unlisted = Selecteren
note-action-connect = Verbinden
note-action-remove-undrawn = { $p0 ->
        [one] Uit het project verwijderen
       *[other] Uit het project verwijderen
    }
note-action-keep-tag = { $p0 } houden
note-action-keep-tags = De oude kenmerken houden
toast-connect-offer = { $p0 } staat tegenover { $p1 }, maar is niet verbonden vanwege de afstand of draden ertussen. Gebruik Verbinden om de draad te tekenen.
toast-show-changes = Wijzigingen tonen
toast-external = Externe wijziging toegepast: { $p0 }.
toast-external-folios = Externe wijziging toegepast: { $p0 } op folio's { $p1 }.
toast-external-folio = Externe wijziging toegepast: { $p0 } op folio { $p1 }.
toast-external-git = {" "}(git { $p0 })
banner-external-collisions = Het project is op schijf gewijzigd en die wijziging is in strijd met uw bewerkingen. Kies voor elk veld uw versie of die op schijf voordat u kunt opslaan.
banner-external-unreadable = Het project op schijf is gewijzigd en kan niet worden gelezen. Uw bewerkingen blijven bewaard. Sla een kopie op, of wacht tot de bestanden op schijf compleet zijn.
banner-external-choose = Kiezen…
toast-external-kept = Uw versie is behouden: { $p0 }.
toast-external-same = De wijziging op schijf is gelijk aan uw versie. Er is niets over te nemen.
banner-older-format = Dit project heeft een ouder formaat. Het wordt omgezet als u het opslaat.
banner-cloud = Dit project staat in een cloudgesynchroniseerde map ({ $p0 }). Twee personen kunnen het tegelijk openen voordat de map is gesynchroniseerd. Gebruik git of een gedeelde netwerkmap voor teams.
banner-cloud-other = Dit project staat in een cloudgesynchroniseerde map. Twee personen kunnen het tegelijk openen voordat de map is gesynchroniseerd. Gebruik git of een gedeelde netwerkmap voor teams.
toast-ewz = { $p0 } geëxporteerd.
toast-ewz-unsaved = { $p0 } geëxporteerd zoals laatst opgeslagen. De niet-opgeslagen wijzigingen zijn niet meegenomen.
toast-git-setup = Samenvoegdriver ingesteld.
banner-reimported = { $p0 } opnieuw geïmporteerd.

# The banner while the import job runs.
banner-importing = { $p0 } wordt geïmporteerd…
toast-cable-new = Kabel { $p0 } gemaakt met { $p1 }.
toast-cable-new-cores = { $p0 ->
        [one] 1 ader
       *[other] { $p0 } aders
    }
toast-cores-connected = Draden verbonden met de aders van { $p1 }: { $p0 }.
toast-cable-wires = Kabel { $p0 } gemaakt uit { $p1 }.
toast-cable-wires-changed = Kabel { $p0 } bevat nu { $p1 }.
toast-bus-cable = Kabel { $p0 } is voor { $p1 }.
toast-cable-deleted = Kabel { $p0 } verwijderd. De draden blijven behouden.
toast-report-block-new = Rapportblok { $p0 } toegevoegd vanaf pagina { $p1 }.
toast-report-block-empty = Rapportblok { $p0 } toegevoegd op pagina { $p1 }. { $p2 } Het wordt pas afgedrukt als het rijen heeft.
toast-wire-standard-cover = Tabel met aderkleuren en -doorsneden toegevoegd op het voorblad.
toast-wire-standard-held-cover = De tabel met aderkleuren en -doorsneden staat op het voorblad.
toast-wire-standard-held-page = De tabel met aderkleuren en -doorsneden staat op pagina { $p0 }.
toast-report-block-had = Rapportblok { $p0 } toegevoegd vanaf pagina { $p1 }. De set had er al een op pagina { $p2 }. Ga daarnaartoe, of maak dit ongedaan.
toast-parts-unlisted = { $p0 ->
        [one] 1 apparaat heeft geen artikel en staat niet in de stuklijst. Selecteer het en gebruik Bewerken ▸ Artikel kiezen…. Is het type nog niet bekend, gebruik dan Type nog onbekend… om het met een omschrijving in de lijst te zetten
       *[other] { $p0 } apparaten hebben geen artikel en staan niet in de stuklijst. Selecteer ze en gebruik Bewerken ▸ Artikel kiezen…. Is het type nog niet bekend, gebruik dan Type nog onbekend… om ze met een omschrijving in de lijst te zetten
    }.
toast-parts-list-opened = De stuklijst van de set op pagina { $p0 } is geopend. Gebruik Rapport… op het tabblad Uitvoer om nog een lijst toe te voegen.
toast-list-opened = De { $p0 } geopend op pagina { $p1 }.
toast-order-numbers-lacking = { $p0 } van de { $p1 } artikelen hebben geen bestelnummer. De cel in de lijst is leeg. Bestel deze artikelen op artikelnummer.
toast-rework-written = Wijzigingslijst geschreven naar { $p0 }.
toast-revision-opened = Deze wijziging opent revisie { $p0 }. { $p1 } blijft zoals vrijgegeven.
toast-list-written = Lijst geschreven naar { $p0 }.
toast-keymap-written = Toetsenindeling geschreven naar { $p0 }.
toast-labels-written = { $p0 ->
        [one] 1 labelbestand naar { $p1 } geschreven
       *[other] { $p0 } labelbestanden naar { $p1 } geschreven
    }.
toast-label-columns = De labelbestanden gebruiken de gekozen kolommen en layout.
toast-back-to-editor = Terug naar de tekening
toast-route-done = { $p0 ->
        [one] 1 draad gerouteerd: { $p1 }
       *[other] { $p0 } draden gerouteerd: { $p1 }
    }.
toast-route-applied = { $p0 ->
        [one] 1 draad op { $p1 } gerouteerd
       *[other] { $p0 } draden op { $p1 } gerouteerd
    }.
toast-route-nothing = Niets te routeren. Voor geen enkele draad is een betere route gevonden.
toast-wire-error = De draad veroorzaakt een fout: { $p0 }.
toast-wire-to-give = Nog in te vullen: { $p0 }.
toast-route-done-selected = { $p0 ->
        [one] 1 geselecteerde draad gerouteerd: { $p1 }
       *[other] { $p0 } geselecteerde draden gerouteerd: { $p1 }
    }.
toast-route-nothing-selected = { $p0 ->
        [one] Niets te routeren in het geselecteerde item. Er is geen betere route gevonden
       *[other] Niets te routeren in de { $p0 } geselecteerde items. Er is geen betere route gevonden
    }.
toast-route-kept = { $p0 ->
        [one] Niets gewijzigd. 1 draad houdt de huidige route
       *[other] Niets gewijzigd. { $p0 } draden houden de huidige route
    }.
toast-lists-frame = Alle lijsten van het project, ook de inhoudsopgave, worden nu afgedrukt op { $p0 }. De kaders van de getekende pagina's en de sectiescheidingen zijn niet gewijzigd.
toast-drawing-imported = { $p0 } geïmporteerd als pagina { $p1 }.
toast-underlay-placed = { $p0 } onder pagina { $p1 } gelegd.
toast-import-findings = { $p0 ->
        [one] 1 bevinding staat in het migratierapport
       *[other] { $p0 } bevindingen staan in het migratierapport
    }.
toast-parts-set-saved = { $p0 } opgeslagen in Mijn artikelen: { $p1 } nieuw, { $p2 } gewijzigd.
toast-parts-set-saved-files = Uit { $p0 } opgeslagen in Mijn artikelen: { $p1 } nieuw, { $p2 } gewijzigd.
toast-parts-set-saved-map-not = { $p0 } opgeslagen in Mijn artikelen: { $p1 } nieuw, { $p2 } gewijzigd. De kolomtoewijzing is niet opgeslagen ({ $p3 }). Voor de volgende tabel van deze bron moet u de kolommen opnieuw toewijzen.
toast-parts-map-left-out = In de opgeslagen kolomtoewijzing voor { $p0 } ontbreekt een kolom: { $p1 }.
toast-eplan-report-imported = { $p0 } geïmporteerd als nieuw project: { $p1 }, { $p2 } in het migratierapport.
# het project veranderde terwijl een rapport werd gelezen, en Annuleren hield het open.
toast-report-read-dropped = Het rapport is niet geïmporteerd omdat het project tijdens het importeren is gewijzigd. Het project blijft open. Importeer het rapport opnieuw om er een project van te maken.
toast-plc-freeze = { $p0 } van { $p1 } vastgezet. Reservekanalen houden hun automatische adres.
toast-plc-readdress = Opnieuw geadresseerd: { $p0 } verschoven.
toast-wires-renumbered = { $p0 ->
        [0] Geen draadnummer gewijzigd
        [one] 1 draad hernummerd
       *[other] { $p0 } draden hernummerd
    }.
toast-devices-renumbered = { $p0 ->
        [0] Geen kenmerk gewijzigd
        [one] 1 apparaat hernummerd
       *[other] { $p0 } apparaten hernummerd
    }.
toast-placed-positions-empty = { $p0 }: { $p1 } posities, alle leeg.
toast-placed-positions = { $p0 }: { $p1 } posities, waarvan { $p2 } leeg.
toast-terminal-undrawn = Het ventieleiland { $p0 } van dit project staat nog niet op een fluïdpagina. Gebruik Fluïdtechniek ▸ Plaatsen ▸ Ventieleiland… om het hier te tekenen.
toast-terminal-draw = Klik waar { $p0 } komt op pagina { $p1 }. Alle posities worden getekend, met de ventielen in hun vakken.
toast-terminal-valves-drawn = De ventielen van { $p0 } staan in hun vakken, met de voedingspoorten 1, 3 en 5 aan de linkerkant.
toast-fluid-page-made = Fluïdpagina { $p0 } is ervoor gemaakt.
toast-card-joined = { $p0 } is in slot { $p2 } van { $p1 } gezet.
toast-station-on-bus-page = { $p0 } staat op deze buspagina. Gebruik Stationweergave… om de slots te vullen.
toast-positions-filled = { $p0 ->
        [one] Positie { $p1 } van { $p3 } gevuld
       *[other] Posities { $p1 } tot { $p2 } van { $p3 } gevuld
    }.
toast-positions-blanked = { $p0 ->
        [one] Blindplaat op positie { $p1 } van { $p3 } gezet
       *[other] Blindplaten op posities { $p1 } tot { $p2 } van { $p3 } gezet
    }.
toast-positions-emptied = { $p0 ->
        [one] Positie { $p1 } van { $p3 } leeggemaakt
       *[other] Posities { $p1 } tot { $p2 } van { $p3 } leeggemaakt
    }.
toast-positions-state = { $p0 ->
        [one] Status van positie { $p1 } van { $p3 } gezet
       *[other] Status van posities { $p1 } tot { $p2 } van { $p3 } gezet
    }.
toast-positions-set = { $p0 ->
        [one] Positie { $p1 } van { $p3 } gezet
       *[other] Posities { $p1 } tot { $p2 } van { $p3 } gezet
    }.
toast-lines-left-out = { $p0 ->
        [one] 1 regel is weggelaten
       *[other] { $p0 } regels zijn weggelaten
    }.
toast-show-folder = In map tonen
toast-tutorial-here = Het oefenproject van de zelfstudie staat onder Tutorials in uw projectenmap.
toast-tutorial-second-window = Het oefenproject van de zelfstudie staat onder Tutorials in uw projectenmap. Het wordt in een tweede venster geopend. Uw project blijft hier open.
banner-second-window-failed = Het tweede venster is niet geopend. Open het oefenproject met Bestand ▸ Recent geopend.
toast-layout-overruns = Op 1:{ $p0 } is de layout groter dan het tekengebied van het kader. Gebruik Layout aan het blad aanpassen om hem gecentreerd op 1:{ $p1 } te tekenen.
toast-legend-own-page = De legenda past niet naast de layout en is op een aparte pagina gezet: { $p0 }.
toast-legend-moved = De legenda staat nu op een eigen pagina: { $p0 }.
toast-kept-in-place = { $p0 ->
        [one] Op zijn plaats gehouden: { $p1 }. Schikken en routeren zet de andere symbolen eromheen. Zelf verplaatsen kan nog steeds
       *[other] Op hun plaats gehouden: { $p1 }. Schikken en routeren zet de andere symbolen eromheen. Zelf verplaatsen kan nog steeds
    }.
toast-let-go = Niet langer op de plaats gehouden: { $p0 }.
toast-plc-joined = { $p0 } hoort nu bij { $p1 }.
toast-guide-page = Pagina in de handleiding: { $p0 }.
toast-fix-all = { $p0 } bevindingen opgelost.
toast-fix-all-fix-mark-cp-unused = { $p0 } aansluitingen als niet gebruikt gemarkeerd.
toast-fix-all-left = { $p0 } oplossingen zijn weggelaten omdat de items sinds de controle zijn gewijzigd.
toast-card-redrawn = { $p0 } is in één rij getekend. Gebruik Schikken en routeren om de draden naar de nieuwe aansluitingen te tekenen.
toast-card-terminals-faced = De draden van { $p0 } zitten nu op de aansluitingen van de klemmen aan de kant van de kaart. Gebruik Schikken en routeren om de draden te tekenen.
toast-rack-own-pages = Elke kaart staat op een eigen pagina: { $p0 }.
toast-card-pages = { $p0 } staat op { $p1 }.
toast-module-moved-new-page = { $p0 } staat op de nieuwe pagina { $p1 }.
banner-template-saved = De bedrijfsstandaard “{ $p0 }” is gemaakt en staat in de lijst van bedrijfsstandaarden.
banner-template-saved-used = De bedrijfsstandaard “{ $p0 }” is gemaakt. Nieuwe projecten beginnen ermee.
banner-wizard-done-listed = De bedrijfsstandaard is geschreven naar { $p0 } en staat in de lijst van bedrijfsstandaarden.
banner-check-level-set = Het controleniveau is nu “{ $p0 }”.
toast-arrange-applied = { $p0 } geschikt: { $p1 }, { $p2 }.
toast-arrange-nothing = Niets te schikken. De pagina is al zo goed geschikt als de regels toelaten.
toast-arrange-none-left = Niets om toe te passen. Alle wijzigingen in dit voorbeeld zijn uitgevinkt.
toast-list-columns = De lijst { $p0 } wordt afgedrukt met de gekozen kolommen.
toast-legend-columns = De legenda op { $p0 } wordt afgedrukt met de gekozen kolommen.
toast-list-rows = { $p0 ->
        [one] De lijst { $p1 } heeft 1 eigen rij
       *[other] De lijst { $p1 } heeft { $p0 } eigen rijen
    }.
toast-list-rows-none = De lijst { $p0 } heeft geen eigen rijen.
toast-drilling-written = { $p0 ->
        [one] 1 bestand geschreven naar { $p1 }: { $p2 } voor { $p3 }
       *[other] { $p0 } bestanden geschreven naar { $p1 }: { $p2 } voor { $p3 }
    }.
toast-cabinet-routed = { $p0 ->
        [one] 1 draad van { $p1 } gerouteerd
       *[other] { $p0 } draden van { $p1 } gerouteerd
    }.
toast-cabinet-gone = { $p0 ->
        [one] Route verwijderd van 1 draad die niet meer in { $p1 } wordt gelegd
       *[other] Routes verwijderd van { $p0 } draden die niet meer in { $p1 } worden gelegd
    }.
toast-cabinet-all-hold = Alle draden van { $p0 } zijn gerouteerd.
toast-layout-turned = { $p0 } gedraaid.
toast-layout-moved = { $p0 } verplaatst.
toast-fixings-followed = { $p0 ->
        [one] De bevestigingsgaten van de rails en kabelgoten zijn bijgewerkt: nu 1 gat, eerst { $p1 }
       *[other] De bevestigingsgaten van de rails en kabelgoten zijn bijgewerkt: nu { $p0 } gaten, eerst { $p1 }
    }.
# De naam, het type of de spanning van een potentiaal veranderde de doorsnede of de kleur van draden (doc 08 §14.4 regel 9).
toast-potential-wires = { $p1 }: { $p0 ->
        [one] 1 draad is
       *[other] { $p0 } draden zijn
    } van { $p2 } naar { $p3 } gegaan.
toast-part-wires = { $p0 ->
        [one] 1 draad is
       *[other] { $p0 } draden zijn
    } van { $p1 } naar { $p2 } gegaan.
toast-potential-wires-more = { $p0 ->
        [one] Nog 1 draad is
       *[other] Nog { $p0 } draden zijn
    } ook veranderd.
toast-ways-stale = { $p0 ->
        [one] De route van 1 draad klopt niet meer
       *[other] De routes van { $p0 } draden kloppen niet meer
    }.
toast-tube-default-made = De standaardslang van het project is nu { $p0 }, { $p1 }. Die wordt gebruikt voor elke slang zonder eigen slangartikel.
toast-tubes-numbered = { $p0 ->
        [one] 1 slang genummerd
       *[other] { $p0 } slangen genummerd
    }: { $p1 }.
toast-estimates = { $p0 ->
        [one] 1 schatting
       *[other] { $p0 } schattingen
    }: { $p1 ->
        [0] voor geen enkele slang gebruikt
        [one] voor 1 slang gebruikt
       *[other] voor { $p1 } slangen gebruikt
    }.
toast-plugs-set = { $p0 ->
        [one] 1 blindstop gezet
       *[other] { $p0 } blindstoppen gezet
    }.
toast-fittings-set = { $p0 ->
        [one] 1 koppeling gezet
       *[other] { $p0 } koppelingen gezet
    }.
