# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in nl-NL: toasts, banners, announcements, notes, jobs, recovery and history. Every key of
# the en-GB file of the same name, with the same arguments; a message missing here falls back to en-GB. Product and
# file names, rule IDs, command names, key caps, identifiers and units are not translated.

announce-place = { $p0 } plaatsen: { $p1 }, op { $p2 }
announce-place-no-cell = { $p0 } plaatsen: { $p1 }
banner-host-commit = { $p0 } mislukt: { $p1 }
announce-wire-routing = Draad: routeren vanaf { $p0 }. Klik op een aansluitpunt; { $p1 } verwijdert de laatste knik; { $p2 } annuleert
toast-wire-numbers-on = Draadnummers worden nu afgedrukt op elke pagina van het project, in de PDF en bij afdrukken.
toast-wire-numbers-off = Draadnummers worden niet meer afgedrukt, op geen enkele pagina van het project.
toast-wire-numbering-potential = Elke draad van een potentiaal krijgt nu hetzelfde nummer, dat van zijn potentiaal, in het hele project.
toast-wire-numbering-own = Elke draad krijgt nu weer een eigen nummer, in het hele project.
toast-tool-ended-page = { $p0 } is gestopt omdat een andere pagina opende; kies het opnieuw om daar verder te gaan.
note-wire-number-hidden = Niet op de pagina's getoond.
toast-first-wire = Draad { $p0 } is de eerste van dit project. Zijn nummer staat niet op de pagina's: draadnummers staan uit in dit project.
note-import-numbers = In dit bestand delen de draden van één potentiaal hun nummer. Nummer de draden per potentiaal om die nummers te houden; anders heeft elke draad een eigen nummer nodig.
note-action-show-wire-numbers = Draadnummers tonen
toast-box-pin-part = De aansluitingen van de kast van een artikel zijn die van het artikel: ze worden geschikt in Artikelen, dat nu opengaat.
toast-box-pin-not-yours = De aansluitingen van deze kast zijn die van zijn artikel, en het artikel is niet van u: Mijn eigen ervan maken, dan Schikken… om ze te wijzigen.
toast-box-pin-side-full = Deze zijde van de box heeft geen vrij punt voor nog een aansluiting; maak de box groter of zet de aansluiting op een andere zijde.
toast-drawn-as-box = { $p0 } heeft geen eigen symbool en wordt als kader getekend, met het gereedschap Black box: klik op de eerste hoek en dan op de tegenoverliggende hoek.
toast-drawn-as-box-click = { $p0 } heeft geen eigen symbool en wordt getekend als een box op de maat van zijn aansluitingen: klik waar hij moet komen; sleep daarna aan de randen om de maat te wijzigen.
toast-accessory-left-off = { $p0 } weggelaten op { $p1 }. De artikelen van de klemmen noemen het nog voor de andere klemmenstroken.
notice-ip-not-placed = Niet geplaatst: { $p0 }
notice-ip-on-ip = Niet geplaatst: het onderbrekingspunt { $p0 } staat hier al; plaats het op een pin of een vrij rasterpunt
notice-supply-mark-refused = { $p1 } (markering { $p0 } van de voedingsmarkeringen, die onder elkaar staan)
notice-supply-one-terminal = { $p0 } en { $p1 } zouden allebei bij { $p2 } staan. Wijs de vrije kant van een klem aan: elke markering krijgt dan een eigen klem.
notice-supply-one-potential = { $p0 } en { $p1 } zouden op één potentiaal staan: { $p2 } en { $p3 } zijn al verbonden. Plaats ze waar elk een eigen potentiaal heeft.
notice-supply-other-mark = { $p0 } kan niet binnenkomen bij { $p1 }: daar komt { $p2 } al binnen. Wijs een andere klem aan, of selecteer die markering en kies Voeding… om hem te wijzigen.
notice-supply-other-name = { $p0 } zou binnenkomen bij { $p1 }, en die zit op { $p2 }: twee potentialen zouden worden verbonden. Laat { $p0 } binnenkomen bij een klem die niet op { $p2 } zit; is het dezelfde geleider, noem hem dan { $p2 }.
notice-supply-other-type = { $p0 } komt binnen als { $p1 }, maar { $p2 } bij { $p3 } is { $p4 }: twee geleiders zouden worden verbonden. Laat { $p0 } bij een andere klem binnenkomen, of kies de geleider die het werkelijk is.
notice-supply-other-voltage = { $p0 } komt binnen met { $p1 }, maar { $p2 } bij { $p3 } heeft { $p4 }: één geleider kan geen twee spanningen voeren. Laat { $p0 } bij een andere klem binnenkomen, of typ de spanning die hij werkelijk heeft.
notice-ip-too-close = Niet geplaatst: te dicht bij het onderbrekingspunt { $p0 }, hun namen en verwijzingen zouden over elkaar heen staan. De twee moeten { $p1 } rasterstappen ({ $p2 } mm) uit elkaar staan, de een boven de ander, of houd Alt ingedrukt om het toch te plaatsen
toast-ip-beside-pin = { $p0 } staat naast { $p1 } zonder ermee te verbinden: plaats het op de pin, of trek er een draad naartoe.
notice-ip-on-wire = Niet geplaatst: het punt zou op een draad liggen zonder ermee te verbinden; plaats het op een pin of een vrij rasterpunt
notice-ip-into-box-source = Niet geplaatst: de draad van een bron vertrekt links, bij de staart van de pijl, dus op { $p0 } zou de pijl in de box liggen. Maak er een doel van, of houd Alt ingedrukt om het naast de box te plaatsen en er een draad naartoe te trekken
notice-ip-into-box-target = Niet geplaatst: de draad van een doel vertrekt rechts, bij de punt van de pijl, dus op { $p0 } zou de pijl in de box liggen. Maak er een bron van, of houd Alt ingedrukt om het naast de box te plaatsen en er een draad naartoe te trekken
notice-ip-second-source = Niet geplaatst: { $p0 } heeft al een bron op pagina { $p1 }; druk op { $p2 } voor een doel, of markeer één bron als de ster
notice-ip-second-source-unbound = Niet geplaatst: { $p0 } heeft al een bron op pagina { $p1 }; gebruik { $p2 } voor een doel, of markeer één bron als de ster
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
toast-accessory-moved = { $p0 } verplaatst naar na { $p1 }.
toast-accessory-moved-first = { $p0 } verplaatst naar het begin van { $p1 }.
toast-accessory-taken-again = { $p1 } telt { $p0 } weer mee.
toast-accessories-removed = { $p0 ->
        [one] 1 toebehoren verwijderd
       *[other] { $p0 } toebehoren verwijderd
    }.
toast-bridged-over = { $p0 } en { $p1 } van { $p2 } gebrugd; de brug loopt over { $p3 }.
toast-terminal-turned = Gedraaid naar de draad: { $p0 } is de { $p1 ->
        [field] veldzijde
       *[other] kastzijde
    }.
toast-sides-swapped = { $p0 ->
        [one] De zijden van 1 klem gewisseld: de draden wisselden van aansluiting, niets is verschoven
       *[other] De zijden van { $p0 } klemmen gewisseld: de draden wisselden van aansluiting, niets is verschoven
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
announce-item-cable_mark = Markering van de kabel
announce-item-image = Afbeelding
announce-item-surface_view = Plaataanzicht
announce-item-unknown = Pagina-element
announce-junction = Aftakking, folio { $p0 }, { $p1 }
announce-junction-unplaced = Aftakking, { $p0 }
announce-ip = Onderbrekingspunt { $p0 }, folio { $p1 }
announce-ip-unplaced = Onderbrekingspunt { $p0 }
announce-structure-box = Structuurkader { $p0 }
announce-structure-box-plain = Structuurkader
announce-on-folio = { $p0 }, folio { $p1 }
announce-end-point = een aansluitpunt
announce-end-unknown = een uiteinde van een nieuwere indeling
job-kind-dxf = DXF-export
toast-export-dxf = DXF-set geëxporteerd, één bestand per pagina, naar { $p0 }: { $p1 }, { $p2 } KiB.
toast-export-dxf-whole = { $p0 ->
        [one] Pagina { $p1 } heeft vormen die een DXF niet kan afsnijden of doorzichtig maken. Ze zijn heel en dekkend getekend
       *[other] Pagina's { $p1 } hebben vormen die een DXF niet kan afsnijden of doorzichtig maken. Ze zijn heel en dekkend getekend
    }.

banner-gpu-init = Het GPU-tekenvlak kon niet starten ({ $p0 }); het tekenvlak tekent op de CPU.
banner-gpu-lost = Het GPU-tekenvlak is gestopt ({ $p0 }); het tekenvlak tekent de rest van deze sessie op de CPU.
banner-gpu-no-software-adapter = --no-gpu: er is geen software-adapter gevonden, dus het venster gebruikt { $p0 }; het tekenvlak tekent op de CPU.
banner-recovery = Dit project heeft wijzigingen die niet zijn opgeslagen en is daarom alleen-lezen geopend. Open het opnieuw en kies Herstellen om ze terug te halen.
banner-locked-here = Dit project is al open op deze computer en is hier daarom alleen-lezen geopend. Sluit het daar en open het hier opnieuw om het te bewerken.
banner-locked-elsewhere = { $p0 } heeft dit project open op { $p1 } en het is hier daarom alleen-lezen geopend. Open het opnieuw zodra het daar is gesloten.
banner-locked-in-use = Dit project is in gebruik en is daarom alleen-lezen geopend. Open het later opnieuw om het te bewerken.
banner-locked-unsure = Dit project is mogelijk nog ergens anders open en is daarom alleen-lezen geopend. Open het opnieuw om het hier te bewerken.
banner-read-only = Dit project is alleen-lezen geopend: { $p0 }.
# A read-only project whose damaged library copy a device uses.
banner-damaged-copy = Dit project is alleen-lezen geopend: het apparaat { $p0 } gebruikt de bibliotheekkopie van artikel { $p1 } uit { $p2 }, die beschadigd is. Werk de kopie eerst bij vanuit de bibliotheek.
banner-damaged-copy-unnamed = Dit project is alleen-lezen geopend: het apparaat { $p0 } gebruikt de bibliotheekkopie van zijn artikel, die beschadigd is. Werk de kopie eerst bij vanuit de bibliotheek.
banner-damaged-copy-record = Dit project is alleen-lezen geopend: { $p0 } is beschadigd. Werk de kopie eerst bij vanuit de bibliotheek.
banner-damaged-copy-left-out = Dit project is alleen-lezen geopend: { $p0 } is beschadigd. Werk de kopie bij vanuit de bibliotheek, of maak met Opslaan als een projectkopie zonder deze bibliotheekkopie.
# Two or more damaged copies that a Save As leaves out.
banner-damaged-copies-left-out = Dit project is alleen-lezen geopend: { $p0 } zijn beschadigd. Werk de kopieën bij vanuit hun bibliotheken, of maak met Opslaan als een projectkopie zonder deze bibliotheekkopieën.
# The same banners when no library on this computer holds a damaged copy: no update is offered.
banner-damaged-copy-unnamed-no-library = Dit project is alleen-lezen geopend: het apparaat { $p0 } gebruikt de bibliotheekkopie van zijn artikel, die beschadigd is. Geen bibliotheek op deze computer bevat het, dus de kopie kan niet vanuit een bibliotheek worden bijgewerkt.
banner-damaged-copy-record-no-library = Dit project is alleen-lezen geopend: { $p0 } is beschadigd. Geen bibliotheek op deze computer bevat het, dus de kopie kan niet vanuit een bibliotheek worden bijgewerkt.
banner-damaged-copy-left-out-no-library = Dit project is alleen-lezen geopend: { $p0 } is beschadigd. Geen bibliotheek op deze computer bevat het; maak met Opslaan als een projectkopie zonder deze bibliotheekkopie.
banner-damaged-copies-left-out-no-library = Dit project is alleen-lezen geopend: { $p0 } zijn beschadigd. Geen bibliotheek op deze computer bevat ze; maak met Opslaan als een projectkopie zonder deze bibliotheekkopieën.
banner-findings = { $p0 ->
        [one] Bij het openen van het project is 1 integriteitsbevinding gevonden
       *[other] Bij het openen van het project zijn { $p0 } integriteitsbevindingen gevonden
    }.
banner-settings-bad = Het instellingenbestand kon niet worden gelezen; de standaardwaarden worden gebruikt en het oude bestand is bewaard als { $p0 }.
banner-settings-write = De instellingen konden niet worden geschreven.
banner-session-record-stopped = De opname van de sessie kon niet worden geschreven; ze stopt hier en bevat wat ervoor kwam.
banner-dismiss = Sluiten
toast-save-as-left-out = Opgeslagen als { $p0 } zonder { $p1 }, die beschadigd is.
toast-save-as-left-out-many = Opgeslagen als { $p0 } zonder { $p1 }, die beschadigd zijn.
toast-damaged-copies-updated = Bijgewerkt vanuit bibliotheek: { $p0 }.
toast-damaged-copies-not-updated = Bijgewerkt vanuit bibliotheek: { $p0 }. Niet bijgewerkt, omdat geen bibliotheek op deze computer een leesbare versie heeft: { $p1 }.
toast-saved-unreleased-format = Opgeslagen in een formaat dat nog niet is uitgebracht. Uitgebrachte versies van ElektraWatt openen dit project alleen-lezen.
banner-no-file-dialog = De bestandsdialoog is niet beschikbaar: hij vraagt om de dienst xdg-desktop-portal op de sessiebus. Start de portal van uw bureaublad (bijvoorbeeld xdg-desktop-portal-gtk of -kde) of open het project als argument.
banner-sample = Dit is het voorbeeldproject. Het is alleen-lezen geopend; Opslaan als maakt er een eigen kopie van.
banner-tutorial-copy = Voor de zelfstudies is een nieuwe kopie van het voorbeeldproject gemaakt.
banner-imported = { $p0 } geïmporteerd: { $p1 }, { $p2 }, { $p3 } in het migratierapport.
banner-import-no-content = De starterbibliotheek is niet gevonden; symbolen waarnaar het project verwijst, kunnen ontbreken.
banner-import-map = { $p0 } naast het bestand is gelezen ({ $p1 }); het migratierapport zegt wat elke regel heeft gekoppeld.
banner-journal-discarded = De niet-opgeslagen wijzigingen van de eerdere sessie zijn verworpen. Het project is open om te bewerken.
banner-workspace-bad = Het werkruimtebestand { $p0 } kon niet worden gelezen; de ingebouwde indeling wordt gebruikt en het bestand is gelaten zoals het is.
banner-workspace-write = Het werkruimtebestand kon niet worden geschreven.
banner-wizard-done = De bedrijfsstandaard is geschreven naar { $p0 }. Nieuwe projecten beginnen ermee.
toast-set = { $p0 } ingesteld op { $p1 } { $p2 }.
toast-set-things = { $p0 } ingesteld op { $p1 }.
toast-preview-left = Het voorbeeld van { IN_SENTENCE($p0) } is verlaten zonder Toepassen: er is niets gewijzigd.
toast-tag-proposal = Kenmerk { $p0 }: online nummering gaf teller { $p1 }.
toast-joined = Bij { $p0 } ({ $p1 }) gevoegd op { $p2 }.
toast-joined-dropped = { $p0 }; { $p1 }.
toast-strip-new = Nieuwe klemmenstrook; de eerste klem geeft haar kenmerk, zoals { $p0 }: Tekenen ▸ Klem… plaatst haar klemmen.
toast-strip-new-tagged = Nieuwe klemmenstrook { $p0 }: Tekenen ▸ Klem… plaatst haar klemmen.
toast-strip-new-no-example = Nieuwe klemmenstrook; de eerste klem geeft haar kenmerk: Tekenen ▸ Klem… plaatst haar klemmen.
toast-strip-new-for-terminal = De klem komt op een nieuwe klemmenstrook: klik waar hij moet staan.
toast-export-pdf = { $p0 } geëxporteerd: { $p1 }, { $p2 } KiB, in { $p3 }.
toast-export-replaced = { $p0 ->
        [one] Eerder bestand met deze naam vervangen
       *[other] Eerdere bestanden met deze namen vervangen
    }.
toast-structure-new = { $p1 } gemaakt ({ $p0 }).
toast-structure-merged = { $p0 } samengevoegd in { $p1 }.
toast-layout-relocated = De layout van { $p0 } is verplaatst naar { $p1 }.
toast-external-ref-new = Externe verwijzing { $p0 } gemaakt; het gereedschap Onderbrekingspunt koppelt een extern punt eraan via dit label.
toast-ip-deleted-wire = Onderbrekingspunt { $p0 } en de draad die erop aansloot verwijderd.
toast-ip-deleted-wires = Onderbrekingspunt { $p0 } en de { $p1 } draden die erop aansloten verwijderd.
toast-ips-deleted-wire = Onderbrekingspunten { $p0 } en de draad die erop aansloot verwijderd.
toast-ips-deleted-wires = Onderbrekingspunten { $p0 } en de { $p1 } draden die erop aansloten verwijderd.
toast-device-unplaced = { $p0 } heeft nu geen symbool op een pagina; het blijft in de navigator Apparaten en de stuklijst.
toast-device-unplaced-no-part = { $p0 } heeft nu geen symbool op een pagina; het blijft in de navigator Apparaten.
toast-deleted-wires = { $p0 ->
        [one] 1 draad die op de verwijderde symbolen eindigde, is mee verwijderd
       *[other] { $p0 } draden die op de verwijderde symbolen eindigden, zijn mee verwijderd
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
        [one] 1 klem is nergens meer getekend; hij blijft in het project en in de lijsten
       *[other] { $p0 } klemmen zijn nergens meer getekend; ze blijven in het project en in de lijsten
    }.
toast-cables-connect-nothing = { $p0 ->
        [one] { $p1 } verbindt nu niets; hij blijft in het project en de lijsten
       *[other] { $p1 } verbinden nu niets; ze blijven in het project en de lijsten
    }.
toast-devices-unplaced = { $p0 } hebben nu geen symbool op een pagina; ze blijven in de navigator Apparaten en de stuklijst.
toast-devices-unplaced-no-part = { $p0 } hebben nu geen symbool op een pagina; ze blijven in de navigator Apparaten.
toast-paste-ip-continues = Het geplakte onderbrekingspunt { $p0 } houdt zijn naam en zet daarom { $p0 } voort bij { $p1 }.
toast-paste-fitted = { $p0 ->
        [one] Het plakken is aangepast aan het raster van { $p1 } van deze pagina: één item is erop gezet en de draden zijn opnieuw getekend. Ongedaan maken zet alles in één stap terug
       *[other] Het plakken is aangepast aan het raster van { $p1 } van deze pagina: { $p0 } items zijn erop gezet en hun draden zijn opnieuw getekend. Ongedaan maken zet alles in één stap terug
    }.
toast-page-grid-set = Pagina { $p0 } heeft nu het raster van { $p1 }.
toast-page-grid-fitted-none = Pagina { $p0 } heeft nu het raster van { $p1 }: elk item stond er al op, en de draden zijn opnieuw getekend. Ongedaan maken zet alles in één stap terug.
toast-page-grid-fitted = Pagina { $p0 } heeft nu het raster van { $p1 }: { $p2 } items zijn erop gezet en de draden zijn opnieuw getekend. Ongedaan maken zet alles in één stap terug.
toast-wires-unrouted = { $p0 ->
        [one] Eén draad vond geen weg en is als dunne gestreepte lijn getekend: zet de elementen verder uit elkaar en kies Routeren
       *[other] { $p0 } draden vonden geen weg en zijn als dunne gestreepte lijnen getekend: zet de elementen verder uit elkaar en kies Routeren
    }.
toast-device-retagged = { $p0 } (nu { $p1 })
toast-placed-connected = { $p0 ->
        [one] { $p1 } en { $p3 } verbonden met { $p4 }
       *[other] { $p1 } en { $p2 } verbonden: { $p3 } met { $p4 } en nog { $p5 }
    }.
toast-place-without-wires = Alt+klik of { $p0 } plaatst zonder te verbinden.
toast-screwed-in = { $p0 } slangen ingeschroefd: elk apparaat staat in zijn poort, zonder slang.
toast-turned-round = { $p0 } omgedraaid: zijn poorten zijn verwisseld en geen leiding is verplaatst.
toast-placed = { $p0 } geplaatst op { $p1 }.
toast-placed-no-cell = { $p0 } geplaatst.
toast-one-symbol = { $p0 } is als één symbool getekend.
toast-one-symbol-many = { $p0 } apparaten zijn elk als één symbool getekend.
toast-retagged = { $p0 }: een apparaat krijgt zijn kenmerk van de pagina met zijn eigen kader, niet van een buspagina, die zijn interfaces toont.
toast-place-retagged = { $p0 }: een kenmerk volgt de pagina waarop zijn apparaat getekend staat.
toast-terminals-to-strip = { $p0 ->
        [one] { $p1 } is nu { $p2 }
       *[other] { $p1 } zijn nu { $p2 }
    }.
toast-strip-tag-follows = Klemmenstrook { $p0 } heet nu { $p1 }: de eerste klem staat op een andere pagina.
toast-paste-notices = Het plakken: { $p0 }.
note-list-more = nog { $p0 }
toast-paste-moved-terminals = { $p0 } klemmen van { $p1 } verplaatst naar { $p2 }.
toast-paste-moved-terminal = 1 klem van { $p1 } verplaatst naar { $p2 }.
toast-paste-moved = { $p0 } symbolen verplaatst naar { $p2 }.
toast-paste-moved-symbol = 1 symbool verplaatst naar { $p2 }.
toast-placed-in-wire = { $p0 }, verbonden in de draad waarop het is neergezet.
toast-placed-in-tube = { $p0 }, verbonden in de slang waarop het is neergezet.
toast-placed-moved = { $p1 } rasterstappen naar rechts: { $p0 } heeft een klem op het klikpunt.
toast-placed-moved-down = { $p1 } rasterstappen naar beneden: { $p0 } heeft een klem op het klikpunt.
# After the first cable that took the cores of its part, named in a sentence of its own.
toast-more-cables-cored = { $p0 ->
        [one] Nog 1 kabel neemt de aders van zijn artikel over
       *[other] Nog { $p0 } kabels nemen de aders van hun artikel over
    }.
# After the first few pins that stand on a pin of another symbol, each named in a sentence of its own.
toast-more-pins-on-one-point = { $p0 ->
        [one] Nog 1 pin staat zo
       *[other] Nog { $p0 } pinnen staan zo
    }.
toast-placed-and-moved = { $p0 }, { $p1 }.
toast-ip-connected = { $p0 } geplaatst op { $p1 }. Alt+klik of { $p2 } plaatst het los.
toast-ip-external-connected = Extern punt { $p0 } geplaatst op { $p1 }. Alt+klik of { $p2 } plaatst het los.
toast-ip-placed-source = { $p0 } op { $p1 } gaat verder op { $p2 }.
toast-ip-placed-source-no-cell = { $p0 } gaat verder op { $p2 }.
toast-ip-placed-source-lone = { $p0 } op { $p1 } heeft nog geen doel: plaats er een waar de potentiaal aankomt.
toast-ip-placed-source-lone-no-cell = { $p0 } heeft nog geen doel: plaats er een.
toast-ip-placed-target = { $p0 } op { $p1 } loopt door vanaf { $p2 }.
toast-ip-placed-target-no-cell = { $p0 } loopt door vanaf { $p2 }.
toast-ip-placed-target-lone = { $p0 } op { $p1 } heeft nog geen bron: plaats er een waar de potentiaal vertrekt, of rechtsklik erop (Voeding komt hier binnen…).
toast-ip-placed-target-lone-no-cell = { $p0 } heeft nog geen bron: plaats er een, of rechtsklik (Voeding komt hier binnen…).
toast-undo = Ongedaan maken
toast-close = Sluiten
# Een toast die opnieuw zegt wat de zichtbare toast van zijn sleutel zegt, met het aantal keren op rij.
note-said-again = { $p0 } ({ $p1 }×)
toast-open = Openen
toast-open-file = { $p0 } openen
toast-export-cancelled = Export geannuleerd; geen bestand geschreven.
toast-export-failed = Exporteren mislukt: { $p0 }.
toast-export-internal = Exporteren mislukt: een interne fout.
toast-recovered = { $p0 ->
        [one] 1 wijziging hersteld; sla op om haar te bewaren
       *[other] { $p0 } wijzigingen hersteld; sla op om ze te bewaren
    }.
toast-bridged = { $p0 ->
        [one] 1 brug toegevoegd tussen { $p1 } klemmen
       *[other] { $p0 } bruggen toegevoegd tussen { $p1 } klemmen
    }.
toast-check-door-closes = De deur van { $p0 } sluit vrij: niets erachter raakt de gesloten deur.
toast-check-door-clear-by = De deur van { $p0 } sluit vrij: wat erachter staat blijft minstens { $p1 } mm van de gesloten deur.
toast-check = Controle: { $p0 }.
toast-marker-count = { $p0 ->
        [one] 1 draad draagt een aanduiding
       *[other] { $p0 } draden dragen een aanduiding
    }.
job-kind-pdf = PDF-export
job-kind-print = Afdrukset
toast-print-printed = { $p0 } naar de printer gestuurd.
toast-print-opened = { $p0 } geopend in uw PDF-viewer.
toast-print-fallback-printer = Afdrukken via de afdrukdialoog is mislukt, dus { $p0 } is naar de standaardprinter gegaan.
toast-print-fallback-viewer = Afdrukken kon niet starten, dus { $p0 } is in uw PDF-viewer geopend om daar af te drukken.
toast-print-failed = Afdrukken mislukt: { $p0 }. Exporteer een PDF en druk die af vanuit uw PDF-viewer.
print-cause-lp-missing = het CUPS-commando lp is niet geïnstalleerd
print-cause-printer-with-viewer = de PDF-viewer vraagt zelf om de printer
print-cause-not-installed = { $p0 } is niet geïnstalleerd
print-cause-spawn = { $p0 } kon niet worden gestart: { $p1 }
print-cause-stopped = het afdrukken stopte onverwacht
print-cause-not-opened = het systeem kon het afdrukbestand niet openen (het antwoordde { $p0 })
print-cause-exit = { $p0 } stopte met afsluitcode { $p1 }
print-cause-killed = { $p0 } werd door het systeem gestopt
print-cause-said = { $p0 } en schreef “{ $p1 }”
print-cause-io = het afdrukbestand kon niet worden geschreven: { $p0 }
print-cause-cancelled = u hebt het afdrukken geannuleerd
print-cause-portal = de afdrukdialoog van het systeem kon niet worden gebruikt
print-cause-no-program = geen programma op dit systeem opent een PDF-bestand
print-cause-step = { $p0 }: { $p1 }
print-os-denied = de toegang werd geweigerd
print-os-memory = het systeem heeft te weinig geheugen
print-step-dialog = de afdrukdialoog van Windows kon niet worden getoond
print-step-no-printer = de afdrukdialoog van Windows gaf geen printer
print-step-open = de printer { $p0 } kon niet worden geopend
print-step-start-doc = de printer begon niet aan het document
print-step-paper = de printer nam het papier van pagina { $p0 } niet aan
print-step-resolution = de printer meldt geen resolutie
print-step-start-page = de printer begon niet aan pagina { $p0 }
print-step-render = pagina { $p0 } kon niet worden getekend op { $p1 } × { $p2 } pixels
print-step-band = de printer nam pagina { $p0 } niet aan
print-step-end-page = de printer maakte pagina { $p0 } niet af
print-step-end-doc = de printer maakte het document niet af
toast-print-cancel-late-printer = De printer had { $p0 } al toen u annuleerde; annuleer het in de afdrukwachtrij van het systeem.
toast-print-cancel-late-viewer = { $p0 } was al geopend in uw PDF-viewer toen u annuleerde; sluit het daar.
job-cause-internal = een interne fout
job-cause-check-folder = { $p0 }; controleer of de map beschrijfbaar is en het bestand niet in een ander programma open is
job-phase-building = pagina's opbouwen
job-phase-drawing = pagina's tekenen
job-phase-writing = het bestand schrijven
job-as-of = vanaf revisie { $p0 }
job-progress = pagina { $p0 } van { $p1 }
job-elapsed = { $p0 } s
job-cancel = Annuleren
job-done = { $p0 ->
        [one] 1 pagina, { $p1 } KiB
       *[other] { $p0 } pagina's, { $p1 } KiB
    }
job-now = rev { $p0 } geëxporteerd; het model staat nu op rev { $p1 }
job-cancelled = geannuleerd; geen bestand geschreven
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
recovery-failed-moved = het project is op dezelfde plaatsen op schijf gewijzigd; herstel vraagt om het samenvoegpaneel
recovery-failed-replay = het journaal kon niet opnieuw worden afgespeeld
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
toast-copied = { $p0 } gekopieerd. { $p1 } hangt de kopie aan de aanwijzer; een klik zet hem neer.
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
notices-generated-missing = De kennisgevingen van de Rust-crates worden voor elke release gegenereerd (THIRD-PARTY-NOTICES.txt naast de applicatie); deze build heeft er geen.
toast-valve-added = { $p0 } toegevoegd op positie { $p1 } van { $p2 }; klik waar het symbool komt.
toast-valve-seated = { $p0 } toegevoegd op positie { $p1 } van { $p2 }, in zijn cel.
toast-seat-valve = { $p0 } is nu het ventiel op positie { $p1 } van { $p2 }.
toast-seat-plate = { $p0 } is nu een voedingsplaat van { $p1 }.
toast-seat-full = Het ventieleiland heeft geen vrije ventielpositie: { $p0 } blijft een los ventiel.
toast-seat-own = { $p0 } is geen ventiel voor een ventieleiland (het heeft een eigen spoel die met draden wordt aangesloten, of is geen ventiel): het blijft een apparaat op zich.
toast-position-held = Positie { $p0 } van { $p1 } bevat { $p2 }: kies Omwisselen om de twee om te wisselen.
toast-solenoid-draw = Klik waar magneetspoel { $p0 } van { $p1 } komt op pagina { $p2 }.
toast-sensor-draw = Klik waar sensor { $p0 } komt op pagina { $p1 }.
toast-sensor-plugged = { $p0 } in { $p1 } gestoken.
toast-sensors-plugged = Ingestoken: { $p0 }.
toast-sensors-unmounted = { $p0 } blijft, bedraad: nu op geen actuator gemonteerd.
toast-zoom-way-back = Ver ingezoomd: { $p0 }, of Pagina passend rechtsonder op de pagina, toont de hele pagina weer.
toast-plug-draw = Klik waar de stekker van { $p0 } komt op pagina { $p1 }.
toast-bind-off-card = { $p0 } ligt niet op de module { $p1 }: bedraad { $p0 } eerst met een pen van { $p1 }; het kanaal koppelt de pen van de module.
toast-bind-off-card-untagged = Het aansluitpunt ligt niet op de module { $p0 }: een kanaal koppelt een pen van zijn module of de spoel van een ventiel erop.
toast-bind-module-undrawn = { $p0 } staat nog op geen schemapagina, dus er is geen pen die het kanaal kan nemen: klik in het PLC-paneel met rechts op { $p0 } en kies Hier plaatsen op een schemapagina; zet het kanaal daarna op zijn pen.
toast-bind-wired-pins = { $p0 } is met { $p2 } pennen van { $p1 } bedraad ({ $p3 }): zet het kanaal op de pen van de module die u bedoelt.
toast-bind-no-position = { $p0 } kan niet op het ventieleiland { $p1 }: er is geen ventielpositie vrij, of { $p0 } zit op een andere samenstelling.
toast-bind-done = { $p0 } gekoppeld aan { $p1 }.
toast-bind-wired = { $p0 } gekoppeld aan { $p1 }, waarop { $p2 } is aangesloten.
toast-bind-attached = { $p0 } aan { $p1 } bevestigd op positie { $p2 } en { $p3 } gekoppeld aan { $p4 }.
toast-cards-attached = { $p0 } aan { $p1 } bevestigd.
toast-card-waits = { $p0 } wacht op een station: sleep hem in het PLC-paneel op zijn station, of klik hem daar onder Modules zonder station met rechts aan en kies Bevestigen aan.
toast-card-waits-cpu = { $p0 } wacht op een station: maak er een met Nieuw station…, en de module gaat in zijn rek.
toast-plc-export = { $p0 } geëxporteerd: { $p1 }, { $p2 }, { $p3 }, { $p4 }.
toast-plc-import = { $p0 } geïmporteerd.
toast-medium-shared = De circuits van { $p0 } hebben nu { $p1 }.
toast-medium-own = { $p0 } heeft nu een eigen medium: { $p1 }.
note-action-medium-own = Nieuw medium voor { $p0 }
toast-medium-new = Medium { $p0 } toegevoegd.
toast-line-medium = De slang voert nu { $p0 }.
toast-fluid-settings = De standaardslang is nu { $p0 }: elke slang zonder eigen slangartikel neemt die.
toast-fluid-settings-no-size = Het project heeft nu geen standaardmaat voor slangen: elke slang neemt die van haar medium of haar eigen.
toast-leakage = Lektoeslag { $p0 } %: het totaal van elke voeding telt hem mee.
toast-load-warning = Belastingsgraad gewaarschuwd boven { $p1 } %: { $p0 ->
        [0] geen cilinder zit erboven
        [one] 1 cilinder zit erboven
       *[other] { $p0 } cilinders zitten erboven
    }.
toast-bind-displaced = ; { $p0 } was daar gekoppeld en is nu ontkoppeld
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
toast-section-new = Sectie { $p0 } { $p1 } gemaakt, pagina's { $p2 } tot en met { $p3 }. Een nieuwe pagina met een nummer in dat bereik komt erin.
toast-page-new-section = Pagina { $p0 } is gemaakt: { $p1 }.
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
history-origin-gui = met de hand
history-origin-from = uit { $p0 }
history-origin-external = gewijzigd op schijf
history-origin-import = import
history-origin-merge = samenvoeging
history-origin-fix = snelle oplossing { $p0 }
toast-pages-copied = { $p0 ->
        [one] 1 pagina gekopieerd: { $p1 }
       *[other] { $p0 } pagina's gekopieerd: { $p1 }
    }.
toast-copy-notices = De kopie: { $p0 }.
history-header-kept = oudste bewaard: stap { $p0 } · { $p1 } MB van { $p2 } MB
note-macro-saved = { $p0 } { $p1 } opgeslagen in { $p2 }
announce-variable = { $p0 } is een variabele van de volgende macro
toast-part-new = Artikel { $p0 } staat in het project.
toast-part-new-library = Artikel { $p0 } staat in het project en in { $p1 }.
toast-part-new-library-with = Artikel { $p0 } staat in het project en in { $p1 }, bewaard samen met { $p2 }.
toast-part-kept = { $p0 } is bewaard in Mijn artikelen.
toast-part-kept-with = { $p0 } is bewaard in Mijn artikelen, samen met { $p1 }.
toast-part-kept-newer = Mijn artikelen heeft een nieuwere { $p0 }, en dit project gebruikt nu die: { $p1 }.
toast-part-kept-there = { $p0 } stond al in Mijn artikelen, en dit project gebruikt het nu zoals het daar is: { $p1 }.
toast-part-chosen = { $p0 } heeft nu { $p1 }.
toast-accessory-part-chosen = { $p0 } vervangen door { $p1 }.
toast-part-chosen-many = { $p0 } hebben nu { $p1 }.
toast-part-used-for = { $p0 } wordt nu gebruikt voor { $p1 }.
toast-part-taken-off = { $p0 } is eraf gehaald.
toast-part-taken-off-many = { $p0 } zijn eraf gehaald.
toast-place-contact = Contact plaatsen
toast-part-removed = Artikel verwijderd.
banner-keymap-refused = Het toetsenindelingsbestand is geweigerd: { $p0 }. De voorinstelling { $p1 } geldt; het bestand is bewaard als { $p2 }.
banner-keymap-write = De toetsenindeling kon niet worden geschreven.
banner-keymap-unread = Het toetsenindelingsbestand kon niet worden gelezen ({ $p0 }); de voorinstelling { $p1 } geldt en het bestand is gelaten zoals het is.
banner-keymap-refused-kept = Het toetsenindelingsbestand is geweigerd: { $p0 }. De voorinstelling { $p1 } geldt; het bestand is gelaten zoals het is, omdat het niet opzij kon worden gekopieerd.
banner-keymap-kept = De toetsenindeling geldt voor deze sessie, maar is niet geschreven: keymap.toml is gelaten zoals het is.
toast-revision-approved = Revisie { $p0 } goedgekeurd; opgeslagen.
toast-revision-released = Revisie { $p0 } vrijgegeven als { $p1 }.
toast-revision-withdrawn = Revisie { $p0 } ingetrokken.
toast-revision-author = De { $p1 } is nu de auteur van { $p0 }.
toast-revision-discarded = De onvolledige vrijgave van { $p0 } verworpen.
toast-release-troubles = De vrijgave liet onderhoudswaarschuwingen achter ({ $p0 }): zie Meldingen.
toast-bus-line-no-cable = Buslijn getekend: er is nog geen kabel.
note-action-choose-cable = Kabel kiezen…
note-action-show-all = Alles tonen
note-action-choose-bridge-part = Brugartikel kiezen…
toast-locate-devices = Locatie { $p1 } gegeven aan { $p0 }; Ongeplaatste apparaten toont nu wat op de plaat moet.
toast-legend-tags = Legenda toegevoegd. De apparaten tonen hun kenmerken, niet de nummers die de legenda opsomt.
toast-devices-location = { $p0 ->
        [one] Het apparaat heeft nu de locatie { $p1 }
       *[other] { $p0 } apparaten hebben nu de locatie { $p1 }
    }.
toast-auto-fill = { $p0 } geplaatst op { $p1 }.
toast-gland-face-full = Dit vlak is vol: de nu geplaatste wartels staan in de randmarge. Verplaats ze of gebruik een ander vlak.
toast-auto-fill-left = { $p0 } geplaatst op { $p1 }; { $p2 }.
toast-enclosure-new = Kast { $p0 } bij { $p1 } gemaakt.
toast-enclosure-new-shown = Kast { $p0 } bij { $p1 } gemaakt; de pagina toont de montageplaat.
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
toast-connect-offer = { $p0 } staat tegenover { $p1 }, verder weg of over andere draden, en is dus niet verbonden: Verbinden legt de draad.
toast-show-changes = Wijzigingen tonen
toast-external = Externe wijziging toegepast: { $p0 }.
toast-external-folios = Externe wijziging toegepast: { $p0 } op folio's { $p1 }.
toast-external-folio = Externe wijziging toegepast: { $p0 } op folio { $p1 }.
toast-external-git = {" "}(git { $p0 })
banner-external-collisions = Het project is op schijf gewijzigd en de wijziging botst met uw bewerkingen. Opslaan wacht tot u voor elk veld uw versie of die op schijf kiest.
banner-external-unreadable = Het project op schijf is gewijzigd en kan niet worden gelezen; uw bewerkingen blijven bewaard. Sla een kopie op, of wacht tot de schijf compleet is.
banner-external-choose = Kiezen…
toast-external-kept = Uw versie is behouden: { $p0 }.
toast-external-same = De wijziging op schijf is gelijk aan uw versie: er is niets over te nemen.
banner-older-format = Dit project heeft een ouder formaat; opslaan zet het om.
banner-cloud = Dit project staat in een cloudgesynchroniseerde map ({ $p0 }). Twee personen kunnen het binnen de synchronisatietijd openen; gebruik git of een gedeelde netwerkmap voor teams.
banner-cloud-other = Dit project staat in een cloudgesynchroniseerde map. Twee personen kunnen het binnen de synchronisatietijd openen; gebruik git of een gedeelde netwerkmap voor teams.
toast-ewz = { $p0 } geëxporteerd.
toast-ewz-unsaved = { $p0 } geëxporteerd met de opgeslagen toestand; de niet-opgeslagen wijzigingen zitten er niet in.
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
toast-cable-wires = Kabel { $p0 } gemaakt van { $p1 }.
toast-cable-wires-changed = Kabel { $p0 } bevat nu { $p1 }.
toast-bus-cable = Kabel { $p0 } draagt { $p1 }.
toast-cable-deleted = Kabel { $p0 } verwijderd (draden behouden).
toast-report-block-new = Rapportblok { $p0 } toegevoegd vanaf pagina { $p1 }.
toast-report-block-empty = Rapportblok { $p0 } toegevoegd op pagina { $p1 }. { $p2 } Het wordt pas afgedrukt als het rijen heeft.
toast-wire-standard-cover = Tabel met aderkleuren en -doorsneden toegevoegd op de voorpagina.
toast-wire-standard-held-cover = De tabel met aderkleuren en -doorsneden staat op de voorpagina.
toast-wire-standard-held-page = De tabel met aderkleuren en -doorsneden staat op pagina { $p0 }.
toast-report-block-had = Rapportblok { $p0 } toegevoegd vanaf pagina { $p1 }. De set had er al een op pagina { $p2 }: ga ernaartoe, of maak dit ongedaan.
toast-parts-unlisted = { $p0 ->
        [one] 1 apparaat heeft geen artikel en staat niet in de stuklijst. Selecteer het; Bewerken ▸ Artikel kiezen… geeft het er een, of Type nog onbekend… zet het met een omschrijving in de lijst tot het bekend is
       *[other] { $p0 } apparaten hebben geen artikel en staan niet in de stuklijst. Selecteer ze; Bewerken ▸ Artikel kiezen… geeft ze er een, of Type nog onbekend… zet ze met een omschrijving in de lijst tot het bekend is
    }.
toast-parts-list-opened = De stuklijst van de set op pagina { $p0 } geopend; er komt geen tweede. Rapport… op het tabblad Uitvoer voegt nog een lijst toe.
toast-list-opened = De { $p0 } geopend op pagina { $p1 }.
toast-order-numbers-lacking = { $p0 } van de { $p1 } artikelen hebben geen bestelnummer. De lijst laat hun cel leeg: ze worden op hun artikelnummer besteld.
toast-rework-written = De wijzigingslijst geschreven naar { $p0 }.
toast-revision-opened = Deze wijziging opent revisie { $p0 }: { $p1 } blijft zoals vrijgegeven.
toast-list-written = De lijst geschreven naar { $p0 }.
toast-keymap-written = De toetsenindeling geschreven naar { $p0 }.
toast-labels-written = { $p0 ->
        [one] 1 labelbestand naar { $p1 } geschreven
       *[other] { $p0 } labelbestanden naar { $p1 } geschreven
    }.
toast-label-columns = De labelbestanden krijgen de gekozen kolommen en vorm.
toast-back-to-editor = Terug naar de tekening
toast-route-done = { $p0 ->
        [one] 1 draad gerouteerd: { $p1 }
       *[other] { $p0 } draden gerouteerd: { $p1 }
    }.
toast-route-applied = { $p0 ->
        [one] 1 draad op { $p1 } gerouteerd
       *[other] { $p0 } draden op { $p1 } gerouteerd
    }.
toast-route-nothing = Niets te routeren: geen draad zou beter lopen.
toast-wire-error = De draad geeft een fout: { $p0 }.
toast-wire-to-give = Nog in te vullen: { $p0 }.
toast-route-done-selected = { $p0 ->
        [one] 1 geselecteerde draad gerouteerd: { $p1 }
       *[other] { $p0 } geselecteerde draden gerouteerd: { $p1 }
    }.
toast-route-nothing-selected = { $p0 ->
        [one] Niets te routeren in het ene geselecteerde element: geen draad zou beter lopen
       *[other] Niets te routeren onder de { $p0 } geselecteerde elementen: geen draad zou beter lopen
    }.
toast-route-kept = { $p0 ->
        [one] Niets veranderd: 1 draad houdt de route die hij heeft
       *[other] Niets veranderd: { $p0 } draden houden de route die ze hebben
    }.
toast-lists-frame = Elke lijst van het project, ook de inhoudsopgave, wordt nu afgedrukt op { $p0 }; de kaders van de getekende pagina's en de sectiescheidingen blijven zoals ze waren.
toast-drawing-imported = { $p0 } geïmporteerd als pagina { $p1 }.
toast-underlay-placed = { $p0 } onder pagina { $p1 } gelegd.
toast-import-findings = { $p0 ->
        [one] 1 bevinding staat in het migratierapport
       *[other] { $p0 } bevindingen staan in het migratierapport
    }.
toast-parts-set-saved = { $p0 } opgeslagen in Mijn artikelen: { $p1 } nieuw, { $p2 } gewijzigd.
toast-parts-set-saved-map-not = { $p0 } opgeslagen in Mijn artikelen: { $p1 } nieuw, { $p2 } gewijzigd. De toewijzing van de kolommen is niet bewaard ({ $p3 }), dus de volgende tabel van deze bron wordt opnieuw toegewezen.
toast-parts-map-left-out = De voor { $p0 } bewaarde toewijzing van de kolommen laat een kolom weg: { $p1 }.
toast-eplan-report-imported = { $p0 } geïmporteerd als nieuw project: { $p1 }, { $p2 } in het migratierapport.
# het project veranderde terwijl een rapport werd gelezen, en Annuleren hield het open.
toast-report-read-dropped = Het rapport is niet geïmporteerd: het project veranderde terwijl het werd gelezen en blijft open; importeer het rapport opnieuw om zijn project te maken.
toast-plc-freeze = { $p0 } van { $p1 } vastgezet; reservekanalen houden hun automatische adres.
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
toast-terminal-undrawn = Het ventieleiland { $p0 } van het project staat nog op geen fluïdumpagina: Fluïdum ▸ Plaatsen ▸ Ventieleiland… tekent het hier.
toast-terminal-draw = Klik waar { $p0 } komt op pagina { $p1 }: het wordt als zijn posities getekend, met zijn ventielen in hun vakken.
toast-terminal-valves-drawn = De ventielen van { $p0 } staan in hun vakken, de voedingspoorten 1, 3 en 5 aan de linkerkant.
toast-fluid-page-made = Fluïdumpagina { $p0 } is ervoor gemaakt.
toast-card-joined = { $p0 } is in slot { $p2 } van { $p1 } gezet.
toast-station-on-bus-page = { $p0 } staat op deze buspagina; Rek… vult zijn sloten.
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
        [one] 1 regel bleef weg
       *[other] { $p0 } regels bleven weg
    }.
toast-show-folder = In map tonen
toast-tutorial-here = Het oefenproject van de zelfstudie staat onder Tutorials in uw projectenmap.
toast-tutorial-second-window = Het oefenproject van de zelfstudie staat onder Tutorials in uw projectenmap; het opent in een tweede venster en uw project blijft hier open.
banner-second-window-failed = Het tweede venster is niet gestart: open het oefenproject met Bestand ▸ Recent geopend.
toast-layout-overruns = Op 1:{ $p0 } loopt de layout over het tekengebied van het kader. Layout aan het blad aanpassen tekent hem op 1:{ $p1 }, gecentreerd.
toast-legend-own-page = De legenda past niet heel naast de layout en krijgt daarom een eigen pagina: { $p0 }.
toast-legend-moved = De legenda staat nu op een eigen pagina: { $p0 }.
toast-kept-in-place = { $p0 ->
        [one] Op zijn plaats gehouden: { $p1 }. Schikken en routeren zet de andere symbolen eromheen; zelf verplaatsen kan nog steeds
       *[other] Op hun plaats gehouden: { $p1 }. Schikken en routeren zet de andere symbolen eromheen; zelf verplaatsen kan nog steeds
    }.
toast-let-go = Niet langer op de plaats gehouden: { $p0 }.
toast-plc-joined = { $p0 } hoort nu bij { $p1 }.
toast-guide-page = De pagina van de handleiding: { $p0 }.
toast-fix-all = { $p0 } bevindingen opgelost.
toast-fix-all-fix-mark-cp-unused = { $p0 } pennen als niet gebruikt gemarkeerd.
toast-fix-all-left = { $p0 } oplossingen zijn weggelaten: wat ze veranderen, is sinds de controle veranderd.
toast-card-redrawn = { $p0 } is in één rij getekend: Schikken en routeren tekent zijn draden naar de nieuwe pinnen.
toast-card-terminals-faced = De klemmen die met { $p0 } verbonden zijn, hebben de draad naar de kaart nu op hun pin die naar de kaart wijst: Schikken en routeren tekent de draden.
toast-rack-own-pages = Elke kaart staat op een eigen pagina: { $p0 }.
toast-card-pages = { $p0 } staat op { $p1 }.
toast-module-moved-new-page = { $p0 } staat op de nieuwe pagina { $p1 }.
banner-template-saved = De bedrijfsstandaard “{ $p0 }” is gemaakt en staat in de lijst van bedrijfsstandaarden.
banner-template-saved-used = De bedrijfsstandaard “{ $p0 }” is gemaakt. Nieuwe projecten beginnen ermee.
banner-wizard-done-listed = De bedrijfsstandaard is geschreven naar { $p0 } en staat in de lijst van bedrijfsstandaarden.
banner-check-level-set = Het controleniveau is nu “{ $p0 }”.
toast-arrange-applied = { $p0 } geschikt: { $p1 }, { $p2 }.
toast-arrange-nothing = Niets te schikken: de pagina staat al zo goed als de regels toelaten.
toast-arrange-none-left = Er blijft niets over om toe te passen: elke wijziging van dit voorbeeld is uitgevinkt.
toast-list-columns = De lijst { $p0 } drukt haar kolommen af zoals gekozen.
toast-legend-columns = De legenda op { $p0 } drukt haar kolommen af zoals gekozen.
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
        [one] 1 loop verwijderd van een draad die { $p1 } niet meer legt
       *[other] { $p0 } lopen verwijderd van draden die { $p1 } niet meer legt
    }.
toast-cabinet-all-hold = Elke draad van { $p0 } heeft zijn loop.
toast-layout-turned = { $p0 } gedraaid.
toast-layout-moved = { $p0 } verplaatst.
toast-fixings-followed = { $p0 ->
        [one] De bevestigingsgaten van de rails en kabelgoten zijn meegegaan: nu 1 gat, eerst { $p1 }
       *[other] De bevestigingsgaten van de rails en kabelgoten zijn meegegaan: nu { $p0 } gaten, eerst { $p1 }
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
        [one] De loop van 1 draad klopt niet meer
       *[other] De lopen van { $p0 } draden kloppen niet meer
    }.
toast-tube-default-made = De standaardslang van het project is nu { $p0 }, { $p1 }: elke slang zonder eigen slangartikel neemt die.
toast-tubes-numbered = { $p0 ->
        [one] 1 slang genummerd
       *[other] { $p0 } slangen genummerd
    }: { $p1 }.
toast-estimates = { $p0 ->
        [one] 1 schatting
       *[other] { $p0 } schattingen
    }: { $p1 ->
        [0] geen slang neemt er een
        [one] 1 slang neemt er een
       *[other] { $p1 } slangen nemen er een
    }.
toast-plugs-set = { $p0 ->
        [one] 1 blindstop gezet
       *[other] { $p0 } blindstoppen gezet
    }.
toast-fittings-set = { $p0 ->
        [one] 1 koppeling gezet
       *[other] { $p0 } koppelingen gezet
    }.
