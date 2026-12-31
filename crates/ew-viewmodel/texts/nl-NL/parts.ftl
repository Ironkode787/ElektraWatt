# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in nl-NL: parts, part cards, libraries and accessories. Every key of the en-GB file of the
# same name, with the same arguments; a message missing here falls back to en-GB. Product and file names, rule IDs,
# command names, key caps, identifiers and units are not translated.

# F22: de gegevens van een onderdeel in één oogopslag.
card-type = Type
card-order-number = Bestelnummer
card-size = Afmetingen
card-gives = Functies
card-from = Herkomst
card-interface-ports = { $p0 }, { $p1 } poorten
card-cps = { $p0 ->
        [one] 1 aansluitpunt
       *[other] { $p0 } aansluitpunten
    }
card-project-only = Alleen in dit project
card-library-version = { $p0 }, versie { $p1 }
card-source-checked = { $p0 } · gecontroleerd
card-source-unchecked = { $p0 } · niet gecontroleerd
card-no-size = Geen afmetingen opgegeven
card-size-beside-rail = Op schaal naast een rail van 35 mm
# F23: Afmetingen en montage in de onderdeeleditor.
part-size-hint-dimensions = De maat van voren gezien, zoals gemonteerd. Op deze maat wordt het artikel op de layout getekend.
part-size-hint-mount = Hoe het vastzit: op een rail, op de montageplaat geschroefd, in een deuruitsparing of niet gemonteerd.
parts-sheet-words = Op een datablad ook: { $p0 }
part-size-hint-mass = Het gewicht, gebruikt voor het totaalgewicht van de kast.
part-size-hint-clearance = De ruimte die op de layout rond het artikel vrij blijft, voor warmte of bedrading. Aan de voorkant is dit de ruimte tot de gesloten deur.
part-size-mount-none = Niet opgegeven
part-accessory-kind-none = Niet opgegeven
accessory-at-terminal = klem { $p1 } van { $p0 }
origin-eplan = EPLAN
origin-qet = QElectroTech
origin-kicad = KiCad
origin-none = Geen
origin-other = Een ander programma
card-line = { $p0 } { $p1 } · { $p2 }
card-apply = Toepassen
card-cancel = Annuleren
card-failed = mislukt: { $p0 }
card-strip-failed = { $p0 } mislukt: { $p1 }
card-as-of = stand van revisie { $p0 }
card-title-reorder = Pagina's verplaatsen
card-title-reorder-sections = Secties verplaatsen
card-title-fix = Snelle oplossing { $p0 }
card-title-find = Vervangen
card-title-properties = Voorbeeld van { IN_SENTENCE($p0) }
parts-map-title = Kolommen toewijzen
parts-map-source = Bron
parts-map-saved = Opgeslagen toewijzing
parts-map-column = Kolom in het bestand
parts-map-sample = Eerste waarde
parts-map-member = Gaat naar
parts-map-none = Niet geïmporteerd
parts-map-import = Importeren
parts-map-cancel = Annuleren
parts-map-twice = “{ $p0 }” is voor twee kolommen gekozen
parts-map-twice-text = { $p0 } is voor twee kolommen gekozen
parts-map-missing = Wijs een kolom toe aan { $p0 }
parts-map-mixed = Wijs één omschrijving toe, of één per taal, niet beide
card-table-drop = Weglaten
card-reorder = { $p0 } · { $p1 }
card-failed-rule = Regel { $p0 }
library-copy-kind-key = { $p0 } · { $p1 }
library-copy-not-installed = geen geïnstalleerde bibliotheek
part-choose-only-fits = Alleen artikelen die hier passen
part-choose-column-number = Artikelnummer
part-choose-column-maker = Fabrikant
part-choose-column-description = Omschrijving
part-choose-column-data = Gegevens
part-choose-column-width = Breedte
part-choose-column-lives = Staat in
part-choose-in-use = nu in gebruik
part-choose-can-stand = { $p0 ->
        [one] 1 artikel past hier.
       *[other] { $p0 } artikelen passen hier.
    }
part-choose-show-cannot = { $p0 ->
        [one] Het ene tonen dat niet past, met de reden
       *[other] De { $p0 } tonen die niet passen, met de redenen
    }
part-replace-stands-function = Het past hier. Het komt overeen met de functie van { $p0 }, de bedrade aansluitingen en hun draden.
part-replace-stands-category = Het past hier. Het is hetzelfde soort artikel als { $p0 } en komt overeen met de bedrade aansluitingen en hun draden.
part-replace-stands-any = { $p0 } heeft nog geen functie. Elk artikel past hier.
part-replace-stands-port = Hij past in { $p0 }.
part-replace-stands-port-no-size = De maat van { $p0 } is niet bekend, dus de passing kan niet worden gecontroleerd.
part-replace-stands-strip = Het vervangt het artikel dat nu in de klemmenstrook zit. De lengte van de strook wordt aangepast aan de nieuwe breedte.
part-replace-cannot = Past hier niet. { $p0 }.
part-replace-has = { $p0 } heeft { $p1 } al
part-replace-have = { $p0 } apparaten hebben { $p1 } al
part-replace-stands-some = Het past maar bij een deel ervan. Vervangen geldt voor allemaal. { $p0 }
part-add-instead = In plaats daarvan toevoegen aan { $p0 }
part-add-keeps = { $p0 } houdt { $p1 }.
part-add-added = { $p0 } wordt toegevoegd.
part-add-added-waiting-one = { $p0 } wordt toegevoegd. Daarna moet de bijbehorende { $p1 } nog worden geplaatst.
part-add-added-waiting-many = { $p0 } wordt toegevoegd. Daarna moeten de bijbehorende { $p1 } nog worden geplaatst.
part-replace-now = Nu
part-replace-then = Dan
part-replace-layout = Op de layout
part-replace-wires = Draden
part-replace-lists = Lijsten
part-replace-unplace = Haal het in plaats daarvan van de rail en zet het bij de ongeplaatste apparaten
part-replace-push = Schuif de andere op om plaats te maken
part-replace-wires-same = De draden veranderen niet.
part-replace-lists-same = De stuklijst verandert niet.
part-replace-added = Toegevoegde artikelen
part-replace-take-off = Eraf halen
part-replace-lead-more = { $p0 ->
        [one] en nog 1 wijziging hieronder
       *[other] en nog { $p0 } wijzigingen hieronder
    }
part-replace-none = Ga naar een rij om de wijzigingen te zien voordat u kiest.
part-choose-view-all = Alle
part-choose-view-project = In dit project
part-choose-view-favourites = Favorieten
part-choose-view-recent = Recent
part-choose-inactive = Verouderde en ingetrokken tonen
part-choose-empty = Geen artikel komt overeen met “{ $p0 }”
part-choose-nothing = Geen artikelen gevonden. Wijzig de zoekopdracht.
part-card-field = { $p0 }: { $p1 } → { $p2 }
part-card-field-of = { $p0 } · { $p1 }
# A document in What changes: its title and kind, then what happens to it.
part-document-card = { $p0 } ({ $p1 })
part-document-added = toegevoegd
part-document-removed = weggehaald
part-document-other-file = ander bestand
part-document-other-title = andere titel “{ $p0 }”
part-document-other-kind = andere soort ({ $p0 })
part-document-other-address = ander adres
part-save-lead = { $p0 ->
    [one] Er is nog niets opgeslagen. Opslaan en wijzigen slaat { $p1 } op in Mijn artikelen. Annuleren slaat niets op.
   *[other] Er is nog niets opgeslagen. Annuleren slaat niets op. Opslaan en wijzigen slaat deze { $p0 } artikelen op in Mijn artikelen: { $p1 }.
    }
part-save-lead-keeps = { $p0 ->
    [one] Er is nog niets opgeslagen. Opslaan bewaart { $p1 } in Mijn artikelen. Annuleren bewaart niets.
   *[other] Er is nog niets opgeslagen. Annuleren bewaart niets. Opslaan bewaart deze { $p0 } artikelen in Mijn artikelen: { $p1 }.
    }
part-save-held = { $p0 ->
    [one] De kopie van { $p1 } in dit project verandert mee.
   *[other] De kopieën van { $p1 } in dit project veranderen mee.
    }
part-card-devices = Gebruikt door { $p0 }
part-card-removed = Stuklijstregel verwijderd: { $p0 }
part-card-added = Stuklijstregel toegevoegd: { $p0 }
part-card-changed = Stuklijstregel gewijzigd: { $p0 }
part-card-kept = Ook opgeslagen in Mijn artikelen en van daaruit in dit project gebruikt: { $p0 }.
part-card-lost = Een buslijn eindigt op een aansluiting die het artikel niet meer heeft: { $p0 }. Het einde van de lijn blijft daar. Teken de lijn naar een andere aansluiting.
part-card-box = Opnieuw getekend: { $p0 } op pagina { $p1 }, met de huidige aansluitingen van het artikel
part-card-box-moved = Opnieuw getekend: { $p0 } op pagina { $p1 }, teruggezet binnen het tekengebied
part-card-undrawn = { $p0 ->
    [one] { $p1 }: de nieuwe aansluiting van het artikel staat nog niet op een pagina. Gebruik De rest op aparte pagina's tekenen om deze te tekenen
   *[other] { $p1 }: de { $p0 } nieuwe aansluitingen van het artikel staan nog niet op een pagina. Gebruik De rest op aparte pagina's tekenen om ze te tekenen
    }.
part-card-symbol = Opnieuw getekend: { $p0 } op pagina { $p1 }, met de aansluitingen van het bussymbool bijgewerkt naar de huidige poorten van het artikel
part-card-symbol-added = Opnieuw getekend: { $p0 } op pagina { $p1 }, met { $p2 } toegevoegd aan het bussymbool
part-card-own-symbol-lacks = In uw bussymbool van { $p0 } ontbreekt { $p1 }. Teken het erbij, of gebruik weer het symbool van het programma.
part-card-own-symbol-extra = In uw bussymbool van { $p0 } staat nog { $p1 }, dat de netwerkpoorten niet meer hebben
part-card-symbol-removed = Opnieuw getekend: { $p0 } op pagina { $p1 }, met { $p2 } verwijderd uit het bussymbool
part-change-interface = Interface { $p0 }
part-change-ports = { $p0 ->
        [one] 1 poort
       *[other] { $p0 } poorten
    }
part-change-other = Overige artikelgegevens
part-change-other-changed = gewijzigd
part-field-functions = Functies
part-field-cps = Aansluitpunten
part-field-source = Bron
part-choose-search = Artikelen zoeken
part-choose-list = Artikelen
part-choose-favourite = Favoriet
part-choose-target-bridge = de brug { $p0 }
part-choose-target-port = poort { $p0 } van { $p1 }
part-choose-target-accessory = de { $p0 } van { $p1 }
part-choose-target-devices = { $p0 } apparaten
part-choose-target-strips = { $p0 } klemmenstroken
part-none = geen
part-form-message = { $p0 }: { $p1 }
# Wat het blad bij een tabel of formulier zegt, kort, op zijn ene regel (doc 07 §5.4): wie nodig heeft wat leeg is.
part-needed-for = Nodig voor: { $p0 }
part-uses-default = Gebruikt een standaardwaarde: { $p0 }
part-says-line = { $p0 } · { $p1 }
part-placeholder-description = Omschrijving
part-placeholder-note = In de stuklijst staat het als TBD met deze tekst. Als u later voor een van de apparaten het echte artikel kiest, krijgen alle apparaten met dit tijdelijke artikel dat artikel.
part-placeholder-use = Als tijdelijk artikel gebruiken
part-placeholder-empty = Typ eerst wat het artikel is
part-hint-ports = Eén rij per interface op het datablad. Controller of master: leidt de bus, zoals een CPU. Apparaat of slave: een knooppunt met een adres, zoals een kopstation, een aandrijving of een managed switch. Passief: heeft geen adres en geeft het net door, zoals een busstekker of een unmanaged switch. Poorten: het aantal aansluitbussen van één interface, zoals 2 of 8. De interface heeft één adres voor allemaal.
part-title-fluid-ports = Poorten
part-hint-fluid-ports = De pneumatische aansluitingen, poort voor poort, zoals op het datablad
part-help-connection = Binnendraad heet ook female of inwendig, buitendraad male of uitwendig. Insteek heet ook push-in.
part-bus-interface = Interface
part-bus-port_label = Poortlabel
part-bus-bus = Bus
part-bus-role = Rol
part-bus-ports = Poorten
part-bus-termination = Afsluitschakelaar
part-bus-termination-none = Geen
part-bus-add = Interface toevoegen
part-bus-remove = Interface { $p0 } verwijderen
part-bus-none = Nog geen businterface. Voeg er een toe voor een apparaat aan een bus.
part-drawn-with = Getekend met
part-terminal-kind = Soort
part-terminal-kind-node = Busknooppunt
part-terminal-kind-multipin = Multipol
part-terminal-solenoids = Magneetspoelen per positie
part-solenoids-none = Geen
parts-stock-chip = Werkplaatsvoorraad
parts-stock-chip-hint = Toont de werkplaatsvoorraad van dit project in volgorde van voorkeur. U kunt de voorraad hier wijzigen: Toevoegen… onder een soort voegt een artikel toe, de pijlen van een rij verplaatsen die en het kruisje verwijdert die.
parts-stock-count = { $p0 } in de voorraad van dit project
parts-stock-group = { $p0 } · { $p1 }
parts-stock-rule-wire = de eerste van zijn maat en kleur
parts-stock-rule-ferrule = de eerste die past
parts-stock-rule-marker = de eerste die ervoor gemaakt is
parts-stock-rule-gland = de eerste die afdicht
parts-stock-in = In de werkplaatsvoorraad van dit project. Het is nummer { $p0 } van { $p1 } van zijn soort.
parts-stock-out = { $p0 ->
    [0] Niet in de werkplaatsvoorraad van dit project. Gebruik Aan de voorraad toevoegen om het als enige artikel van zijn soort toe te voegen.
    [one] Niet in de werkplaatsvoorraad van dit project. Gebruik Aan de voorraad toevoegen om het als eerste artikel van zijn soort toe te voegen, vóór de { $p0 } die er al staat.
   *[other] Niet in de werkplaatsvoorraad van dit project. Gebruik Aan de voorraad toevoegen om het als eerste artikel van zijn soort toe te voegen, vóór de { $p0 } die er al staan.
    }
parts-stock-add = Aan de voorraad toevoegen
parts-stock-up = Omhoog
parts-stock-down = Omlaag
parts-stock-first = Het is al de eerste van zijn soort.
parts-stock-last = Het is al de laatste van zijn soort.
parts-stock-take-out = Eruit halen
parts-stock-title = De werkplaatsvoorraad van dit project
parts-stock-text = De draad-, adereindhuls-, merker- en wartelartikelen op voorraad, in volgorde van voorkeur. De eerste die past, wordt gebruikt. Gebruik Toevoegen… onder een soort om een van uw artikelen of een startartikel als eerste van zijn soort toe te voegen. Verplaats een rij met de pijlen of door te slepen, en verwijder een rij met het kruisje.
parts-stock-add-one = Toevoegen…
parts-stock-add-name = Een artikel toevoegen aan { $p0 }
parts-stock-add-none = Elk artikel van deze soort staat al in de voorraad.
parts-stock-none-open = Wijzig de voorraad in de lijst links. Gebruik Toevoegen… onder een soort, en de pijlen en het kruisje van een rij. Klik op een rij om het artikel te openen.
parts-stock-generic = Dit voegt de startartikelen toe na uw eigen artikelen: draad van { $p0 } mm², adereindhulzen en kabelschoenen, merkers en wartels.
parts-stock-empty = De voorraad is leeg. De lijsten bevatten geen draden, adereindhulzen, merkers of wartels. Voeg onder een soort uw eigen artikelen toe, of voeg de algemene voorraad toe. { $p0 }
parts-stock-default = Deze voorraad gebruiken voor nieuwe projecten
parts-stock-cut = Afkorten op is de lengte waarop een stuk naar boven wordt afgerond. Stel dit in bij Projecteigenschappen ▸ Werkplaats.
parts-stock-kept = { $p0 ->
    [one] Deze voorraad van { $p0 } artikel is bewaard voor nieuwe projecten.
   *[other] Deze voorraad van { $p0 } artikelen is bewaard voor nieuwe projecten, in deze volgorde.
    }
part-deleted = { $p0 } verwijderd. Ongedaan maken herstelt het.
part-removed-project = { $p0 } is uit dit project verwijderd. Het is nog beschikbaar in de bibliotheek. Ongedaan maken herstelt het.
part-removed-own = { $p0 } is uit uw artikelbibliotheek verwijderd. Het is niet meer beschikbaar in nieuwe projecten.
part-removed-own-kept = { $p0 } is uit uw artikelbibliotheek verwijderd. Het is niet meer beschikbaar in nieuwe projecten. Dit project houdt de kopie voor { $p1 }.
part-hint-plc = De functie van het artikel in de PLC. Een station heeft een rek, zoals een CPU, een kopstation of een ventieleiland. Een module zit in een slot van het rek van een station. Een station waarvan de businterfaces de bus leiden, is een CPU. Een station dat alleen op de bus antwoordt, is een kopstation.
part-plc-role = PLC-rol
part-plc-role-none = Geen
part-plc-kind = Kanaalsoort
part-plc-kind-none = Geen
part-plc-count = Kanalen
part-plc-kind2 = Tweede kanaalsoort
part-plc-count2 = Tweede kanalen
part-plc-data_type = Gegevenstype
part-plc-designation = Kanaalnaam
part-plc-pin_of = Aansluitpatroon
part-plc-pin_of-hint = De aansluiting van kanaal n. Voorbeelden: {"{"}n+1{"}"} voor aansluitingen 1, 2, 3 …, en X2:{"{"}n+1{"}"} voor X2:1, X2:2 …
part-plc-l_plus = Voeding L+-aansluiting
part-plc-m = Voeding M-aansluiting
part-plc-slots = Toegestane slots
part-plc-slots-hint = De slots waarin de module geplaatst mag worden, als getallen en reeksen, zoals 1-8, 10. Als dit leeg is, mag elk slot. Het aantal modules in een station vult u in bij Max. aantal modules.
part-plc-supply-hint = Voer bij meerdere voedingen de aansluitingen in, gescheiden door komma's of spaties, zoals 1L+, 2L+. Eén M-aansluiting is genoeg voor alle L+-aansluitingen.
part-plc-supply-pins = Voedingsaansluitingen: { $p0 }
part-plc-max_modules = Max. aantal modules
part-plc-pins = Kanaal { $p0 } → aansluiting { $p1 } … kanaal { $p2 } → aansluiting { $p3 }
part-plc-pins-none = Aansluitingen: vul eerst het aantal kanalen in
part-plc-io-in = Neemt { $p0 } ingangsbits in
part-plc-io-out = Neemt { $p0 } uitgangsbits in
part-plc-io-none = Bits: vul eerst de soort en het aantal kanalen in
card-paste-versions-title = De geplakte items gebruiken andere artikelversies
library-state-tip-current = De kopie in het project is dezelfde versie als in de bibliotheek.
library-state-tip-update_available = De bibliotheek heeft een nieuwere versie van dit item. Bijwerken… toont eerst de wijzigingen. Toepassen voert ze door.
library-state-tip-deprecated = Dit item is niet meer beschikbaar in de bibliotheek. Als de bibliotheek een opvolger vermeldt, gebruik dan die.
library-state-tip-source_missing = Dit item bestaat alleen in dit project en niet in een geïnstalleerde bibliotheek, zoals een geïmporteerd kader of een artikel dat in het project is gemaakt. Dat is geen fout, maar het item kan niet worden bijgewerkt.
library-state-tip-local_fork = De kopie in het project is hier gewijzigd en staat los van het bibliotheekitem. Updates vervangen deze kopie niet.
libraries-update-count = { $p0 ->
        [one] 1 bibliotheekitem bijwerken…
       *[other] { $p0 } bibliotheekitems bijwerken…
    }
libraries-update-tip = Toont eerst de wijzigingen in het voorbeeld. Toepassen voert ze door.
part-pins-and-box-how = De posities van de aansluitingen op het apparaatkader waarmee het apparaat wordt getekend
part-pins = Aansluitingen
part-pin-add = Aansluiting toevoegen
part-pin-name = Naam van aansluiting { $p0 }
part-pin-role = Potentiaal van aansluiting { $p0 }
part-pin-remove = Aansluiting { $p0 } verwijderen
part-pin-gives = Uitgangsspanning van aansluiting { $p0 }
part-pins-gives-help = De spanning die de aansluiting levert, zoals 24 V DC, of 0 V bij de retour. Een aansluiting met een spanning voedt de draden eraan. Laat dit leeg bij alle andere aansluitingen.
part-pins-say = Potentialen en uitgangsspanningen van de aansluitingen
part-save-another = Opslaan en nog een maat
part-cable-csa-gap = { $p0 }, niet bij elke ader
part-cable-pe = Met beschermingsleiding (groen-geel)
part-cable-marking = Aders gemerkt met
part-cable-marking-hd308 = Kleuren (HD 308)
part-cable-marking-numbers = Nummers
part-cable-marking-own = Eigen indeling
part-cable-core = Ader
part-cable-colour = Kleur
part-cable-row = { $p0 } van ader { $p1 }
part-cable-shield = Afgeschermd
part-cable-diameter = Buitendiameter (mm)
part-cable-reads = Leest als
part-bus-part-name = Naam
part-cable-bus = Gemaakt voor de bus
part-cable-bus-none = Geen bus
part-plug-outlet = Kabeluitgang
part-plug-straight = rechte kabeluitgang
part-plug-angled = haakse kabeluitgang
part-plug-outlet-straight = Recht
part-plug-outlet-angled = Haaks (90°)
part-plug-socket = Met programmeeraansluiting
part-plug-resistor = Met afsluitweerstand (schakelbaar)
part-plug-description = { $p0 }-stekker
part-plug-with-socket = programmeeraansluiting
part-plug-with-resistor = schakelbare afsluitweerstand
part-section-name = Sectie { $p0 }
part-hint-accessories = De toebehoren die bij dit artikel horen. Per stuk: voor elke klem of elk apparaat van dit artikel. Per klemmenstrook: eenmaal voor elke strook waarvan de klemmen dit artikel gebruiken, na de laatste. Per railgroep: de eindsteunen voor een rij stroken op één rail, één vóór de rij en één na elke strook.
part-hint-holes = X en Y zijn het midden van een gat, vanaf de linkeronderhoek van de voorkant.
part-hint-variants = De kleuren of uitvoeringen van dit artikel, die u voor een apparaat kiest in Eigenschappen. In lijsten staat de naam van de variant achter de omschrijving hierboven. Heeft de variant een eigen omschrijving, dan wordt die afgedrukt. Laat die leeg om de omschrijving hierboven te gebruiken. Heeft de variant eigen nummers, dan worden die afgedrukt.
part-hint-connections = De klemmen van de aansluitingen en de draden die erin passen. In een klem zonder bereik past elke draad.
part-hint-cabinet = De voorkant zoals getekend op de paneelpagina, en de gaten voor het artikel in een deur of een plaat. X en Y zijn het midden van een gat, gemeten vanaf de linkeronderhoek van de voorkant.
part-hint-gland = De schroefdraad van de wartel en de kabeldiameters die deze afdicht. Een kabel met een buitendiameter in dit bereik krijgt deze wartel als het de eerste geschikte wartel in de werkplaatsvoorraad is.
part-front-outline = Contour
part-front-outline-none = Geen: de vorm wordt getekend
part-front-outline-lines = { $p0 ->
    [one] geïmporteerd uit een DXF-tekening, 1 lijn
   *[other] geïmporteerd uit een DXF-tekening, { $p0 } lijnen
    }
part-front-import = Contour importeren…
part-front-remove = Verwijderen
part-front-preview = Voorbeeld van de voorkant en de gaten
part-table-add-accessories = Toebehoren toevoegen
part-table-add-variants = Variant toevoegen
part-table-add-mech-holes = Gat toevoegen
part-table-add-sections-enclosure-doors = Deur toevoegen
part-table-add-configured-components = Samenstellend artikel toevoegen
part-table-add-sections-fluid-ports = Poort toevoegen
part-table-remove = Rij { $p0 } verwijderen
part-table-empty = Nog geen

## Artikelen, de ene plek voor artikelen

parts-tab-part = Artikel
parts-tab-drawing = Tekening
parts-title = Artikelen
parts-new = Nieuw artikel
parts-like-this = Nog een zoals dit
parts-own-from = Mijn eigen ervan maken
parts-like-this-hint = Maakt een tweede artikel met alle waarden van dit artikel, behalve het nummer. Apparaten houden hun huidige artikel.
parts-own-hint = Maakt uw eigen kopie van een artikel dat u hier niet kunt wijzigen. Vul de fabrikant en het nummer in. Bij het opslaan kunt u de kopie gebruiken voor de apparaten die dit artikel hebben.
parts-keep = In mijn artikelen bewaren
parts-replace = Vervangen
parts-remove = Verwijderen
parts-save = Opslaan
parts-save-keep = In mijn artikelen bewaren en opslaan
parts-save-use = Opslaan en gebruiken voor { $p0 }
parts-save-add = Opslaan en toevoegen aan { $p0 }
parts-discard = Verwerpen
parts-back = Terug
parts-back-without-choosing = Terug zonder te kiezen
parts-back-without-it = Terug zonder artikel
parts-to-the-part = Naar het artikel
parts-done = Klaar
parts-save-place = Opslaan en plaatsen op { $p0 }
parts-strip-symbol-page = Een nieuw symbool voor pagina { $p0 }. Als u het opslaat, wordt het daar geplaatst.
parts-strip-symbol-like = Een symbool zoals dat van { $p0 }, voor pagina { $p1 }. Als u het opslaat, vervangt het het symbool van { $p0 }.
parts-piece-words = { $p0 } (aansluitingen { $p1 })
parts-strip-symbol-piece = U wijzigt het symbool van het deel { $p0 } van { $p1 }. Het oorspronkelijke symbool verandert niet. Uw symbool wordt bij uw artikelen bewaard en alleen voor dit deel gebruikt.
parts-strip-bus-symbol = U tekent uw eigen bussymbool voor { $p0 }. Het wordt gebruikt voor elk apparaat met dit artikel op een buspagina. Artikelen zonder eigen symbool houden dat van het programma.
parts-strip-box = Het apparaatkader van { $p0 } schikken. Sleep een aansluiting langs de rand of naar een andere rand. Sleep een rand om het kader groter of kleiner te maken.
parts-symbol-lock-starter = Een startsymbool. Het kan hier niet worden gewijzigd.
parts-symbol-lock-library = Een symbool uit { $p0 }. U kunt die bibliotheek niet wijzigen, dus het symbool kan hier niet worden gewijzigd.
parts-symbol-lock-project = Een symbool dat alleen in dit project bestaat en niet in uw bibliotheken. Het kan hier niet worden gewijzigd.
reason-no-drawing-in-hand = Er wordt geen tekening bewerkt.
reason-no-symbol-saved = U hebt nog geen symbool opgeslagen.
reason-no-symbol-selected = Selecteer eerst een symbool op de pagina.
reason-piece-no-symbol = Dit deel heeft nog geen symbool. Teken een nieuw symbool.
reason-symbol-is-yours = Het symbool is al van u.
parts-strip-choosing = U kiest een artikel voor { $p0 }.
parts-strip-form = Een artikel voor { $p0 }.
parts-strip-drive = Een artikel voor de lijst { $p0 } van de kaart Cilinder aansturen. Als u het opslaat, wordt het daar geselecteerd.
parts-back-to-messages = Terug naar Meldingen
parts-strip-finding = Geopend vanuit een bevinding.
parts-strip-finding-page = Geopend vanuit een bevinding op pagina { $p0 }.
parts-new-title = Nieuw artikel
parts-what-is-it = Wat is het? Het antwoord bepaalt welke velden worden getoond.
parts-start-from = Of begin vanaf
parts-like-card = Een artikel zoals dit…
parts-like-card-line = Kies een artikel in de lijst. Uw artikel opent met alle waarden ervan, behalve het nummer.
parts-like-which = Open in de lijst het artikel waarmee u wilt beginnen. Het nieuwe artikel krijgt alle waarden ervan, behalve het nummer.
parts-none-open = Open een artikel uit de lijst, of maak een nieuw artikel.
parts-symbols-none-open = Open een symbool uit de lijst, of maak een nieuw symbool.
parts-search-hint = Nummer, fabrikant, omschrijving of toepassing
parts-search-name = Artikelen zoeken
parts-scope-all = Alle
parts-scope-project = In dit project
parts-scope-mine = Mijn artikelen
parts-scope-my-symbols = Mijn symbolen
parts-shelf-parts = Artikelen
parts-shelf-symbols = Symbolen
parts-group-drawn-lately = Recent getekend
parts-group-symbols = Symbolen
parts-symbols-count = { $p0 ->
    [one] { $p0 } symbool
   *[other] { $p0 } symbolen
    }
parts-new-symbol = Nieuw symbool
parts-piece-change = Wijzig het voor dit artikel…
parts-piece-draw-new = Teken een nieuw symbool…
parts-arrange = Schikken…
parts-drawn-as-head = Getekend als
parts-piece-mine-not-saved = van mij, niet opgeslagen
parts-use-for-all = Gebruik het voor elk artikel met dit deel…
parts-use-for-all-none = Geen van uw andere artikelen heeft dit deel.
parts-use-for-all-card = Het wordt gebruikt voor dit deel van: { $p0 }.
parts-use-for-all-held = { $p0 ->
    [one] Dit project bevat er { $p0 }. De kopie wordt ook gewijzigd, in één stap die u ongedaan kunt maken.
   *[other] Dit project bevat er { $p0 }. De kopieën worden ook gewijzigd, in één stap die u ongedaan kunt maken.
    }
parts-apply = Toepassen
parts-cancel = Annuleren
parts-drawn-with = Artikelen die ermee getekend worden
parts-drawn-with-none = Nog geen.
reason-no-piece-drawing = Teken eerst een symbool voor een deel. Gebruik Teken een nieuw symbool… of Wijzig het voor dit artikel… in de cel Symbool.
toast-symbol-used-for = Het symbool wordt nu gebruikt voor dit deel van { $p0 } { $p0 ->
    [one] ander artikel
   *[other] andere artikelen
    }.
parts-strip-other-grid = Dit symbool staat op { $p0 } en pagina { $p1 } staat op { $p2 }. Het wordt geplaatst als een kopie, getekend op het raster van de pagina.
parts-piece-symbol-name = { $p0 } van { $p1 }
parts-bus-symbol-name = { $p0 } · bussymbool
parts-add-group = + { $p0 }
parts-new-part-with-it = Nieuw artikel dat ermee getekend wordt…
parts-filter-kind = Soort
parts-filter-kind-all = Elke soort
parts-filter-lacking = Onvolledig
parts-filter-lacking-field = Zonder { $p0 }
parts-lack-line-item = { $p0 }: { $p1 }
parts-lack-line-more = en nog { $p0 }
parts-lack-line-missing = Artikel niet in een bibliotheek: { $p0 }
parts-count = { $p0 ->
    [one] { $p0 } artikel
   *[other] { $p0 } artikelen
    }
parts-used-by = { $p0 ->
    [one] nog { $p0 } gebruikt het
   *[other] nog { $p0 } gebruiken het
    }
parts-uses-it = { $p0 } gebruikt het
parts-changed = Gewijzigd, niet opgeslagen
parts-saved = Opgeslagen
parts-lives-mine = Van mij · in Mijn artikelen
parts-lives-starter = Startartikel
parts-lives-starter-symbol = Startsymbool
parts-lives-here = Alleen in dit project
parts-lives-mine-too = { $p0 } · ook in Mijn artikelen
parts-names-missing = Het verwijst naar een artikel dat niet in uw bibliotheken of in dit project staat: { $p0 }. Open het project met dat artikel en bewaar het in Mijn artikelen, of kies een ander.
parts-lives-new = Nieuw, niet opgeslagen
parts-lock-starter = Een startartikel. Het kan hier niet worden gewijzigd.
parts-lock-library = Een artikel uit een bibliotheek die u niet kunt wijzigen, dus het kan hier niet worden gewijzigd.
parts-ready-for = Klaar voor
parts-schematic-picture = Hoe het artikel op een schemapagina wordt getekend
parts-no-schematic = Het heeft nog geen symbool.
parts-not-drawn = Niet getekend op een schemapagina. Het wordt gekozen waar het gebruikt wordt.
parts-on-a-bus-page = Op een buspagina
parts-bus-symbol-picture = Hoe het artikel op een buspagina wordt getekend
parts-bus-symbol-lacks = Bussymbool: { $p0 } is niet getekend
parts-bus-symbol-extra = Bussymbool: { $p0 } is getekend, maar de netwerkpoorten hebben het niet meer
parts-make-own-bus-symbol = Mijn eigen ervan maken…
parts-use-program-bus-symbol = Weer het symbool van het programma gebruiken
parts-no-front = Vul een breedte en een hoogte in om de voorkant te zien.
parts-saved-mine = { $p0 } is opgeslagen in Mijn artikelen.
parts-saved-kept = Ook opgeslagen in Mijn artikelen: { $p0 }.
parts-box-too-wide = Het apparaatkader van { $p0 } is { $p1 } mm breed en past niet op een schemapagina. Het breedste tekengebied in dit project is { $p2 } mm. Gebruik Schikken… om het kader smaller te maken.
parts-box-too-wide-card = Het apparaatkader van { $p0 } is { $p1 } mm breed en past niet op een schemapagina. Het breedste tekengebied in dit project is { $p2 } mm. De kaart wordt getekend als { $p3 } kaders van { $p4 }, elk op een eigen pagina. Gebruik Schikken… om het kader smaller te maken.
parts-saved-project-refused = { $p0 } is nu opgeslagen in Mijn artikelen, maar dit project gebruikt nog de eigen kopieën: { $p1 }. Gebruik In mijn artikelen bewaren om het project bij te werken naar de kopieën in Mijn artikelen.
reason-no-parts-place = Artikelen is niet open.
reason-no-part-open = Er is geen artikel open in Artikelen.
reason-part-not-yours = Het artikel is niet van u. Gebruik eerst Mijn eigen ervan maken.
parts-documents-add-files = Bestanden toevoegen…
parts-documents-add-address = Webadres toevoegen
parts-documents-open = Openen
parts-documents-open-hint = Hier lezen
parts-documents-remove = Document { $p0 } verwijderen
parts-documents-only-here = Dit artikel staat alleen in dit project. Bewaar het in Mijn artikelen om er een bestand aan toe te voegen.
parts-document-size = { $p0 }, { $p1 } MB
parts-document-title-hint = Titel
parts-document-address-hint = https://…
part-line-documents = Datasheets, handleidingen en tekeningen van dit artikel
part-documents-count = { $p0 ->
        [one] 1 document
       *[other] { $p0 } documenten
    }
part-documents-more = en nog { $p0 }
reader-close = Document sluiten
reader-external = In ander programma openen
reader-whole-page = Hele pagina
reader-fit-width = Paginabreedte
reader-zoom-in = Groter
reader-zoom-out = Kleiner
reader-zoom-most = Groter kan deze pagina niet worden getoond.
reader-zoom-least = Kleiner kan deze pagina niet worden getoond.
reader-page = Pagina
reader-page-of = van { $p0 }
reader-previous = Vorige
reader-next = Volgende
reader-first-page = Dit is de eerste pagina.
reader-last-page = Dit is de laatste pagina.
reader-page-unreadable = Deze pagina kan niet worden getoond. Open het document in een ander programma.
reason-no-document = Er is geen document geopend.
reason-document-missing = Dit document staat niet in de bibliotheken op deze computer.
error-document-copy = Er kon geen kopie van het document worden geschreven: { $p0 }
reason-part-no-bus-ports = Het artikel heeft geen netwerkpoorten. Voeg ze eerst toe onder Netwerkpoorten.
reason-part-not-changed = Er is niets gewijzigd sinds het artikel werd geopend of opgeslagen.
reason-part-own-already = Het artikel is al van u. Gebruik Nog een zoals dit om een tweede te maken.
reason-parts-unsaved = Het artikel heeft niet-opgeslagen wijzigingen. Sla ze eerst op of verwerp ze.
reason-part-remove-used = { $p0 ->
    [one] { $p0 } apparaat in dit project gebruikt het artikel.
   *[other] { $p0 } apparaten in dit project gebruiken het artikel.
    }

## Het blad van Artikelen (doc 16a §6.27): de ene regel van een groep naast zijn kop, en de ruimte die vrij blijft
part-line-schematic = Hoe het op de pagina's wordt getekend: de delen of het apparaatkader, en de aansluitingen
part-line-cabinet = Maten, montage, voorkant en gaten
part-line-connections = Wat een draad bij elke aansluiting nodig heeft, deel voor deel. Een waarde op een rij geldt voor elke aansluiting van die rij
part-line-ports = Eén rij per interface van het datablad
part-line-plc = Een station met een rek, of een module in een sleuf
part-line-technical = De waarden die in berekeningen worden gebruikt
part-line-goes-with = De toebehoren die erbij horen, en de uitvoeringen waarin het verkocht wordt
part-note-technical-clamps = De doorsneden en het soort klem (schroef, veer, push-in) vult u per aansluiting in onder Aansluitpunten.
parts-free = Vrij houden
parts-free-top = boven
parts-free-bottom = onder
parts-free-left = links
parts-free-right = rechts
parts-free-front = voor
parts-count-line = { $p0 } · { $p1 } van mij · { $p2 } in gebruik
# The count line of Parts opened with no project.
parts-count-line-alone = { $p0 } · { $p1 } van mij
parts-group-recent = Recent geopend
parts-chip-mine = van mij
parts-chip-starter = start
parts-chip-here = alleen dit project
parts-filter-maker = Fabrikant
parts-filter-maker-all = Elke fabrikant
parts-lock-read-only = Dit project is alleen-lezen geopend. De artikelen worden hier getoond, maar kunnen niet worden gewijzigd.

## Het vinkje Voorgemonteerd van een kabelartikel en zijn Verkoopeenheid (doc 08 §7.3): de regel onder het vinkje
parts-cable-sold-by-piece = Verkoopeenheid is nu Stuk. Een voorgemonteerde kabel koopt u als geheel, niet van de haspel.
parts-cable-tick-off = Voorgemonteerd staat nu uit. Een kabel die per meter wordt verkocht, komt van de haspel.
parts-cable-tick-and-metre = Voorgemonteerd staat aan, maar de kabel wordt per meter verkocht en telt als kabel van de haspel. Zet Verkoopeenheid op Stuk, of zet Voorgemonteerd uit.

## Op het schema als tabellen (doc 07 §5.4): de delen van een artikel en de etages van een klem
parts-pieces-none = Nog geen delen. Voeg toe waarmee het artikel getekend wordt, zoals een spoel, een contact of een lamp, elk met de aansluitingen.
parts-piece-what = Functie
parts-piece-pins = Aansluitingen · één cel elk, in de volgorde van het symbool
parts-piece-pin-of = Aansluiting { $p0 } van deel { $p1 }
parts-pieces-note = Het kenmerk van het apparaat staat bij het eerste deel.
parts-pieces-note-contact = Een lijn verbindt de twee aansluitingen van een contact.
parts-pieces-note-clamps = De klem van elke aansluiting staat hieronder, bij Aansluitpunten.
parts-pieces-note-greyed = Een grijs nummer is het gebruikelijke nummer, nog niet het nummer van dit artikel. Typ het nummer dat op het artikel staat.
parts-pieces-coil-gone = Spoel { $p0 } en de aansluitingen { $p1 } worden samen met de ventielfunctie verwijderd.
parts-pins-one-point = Pinnen met dezelfde naam zijn één aansluitpunt, zoals de twee + van een voeding. Heeft het apparaat meerdere klemmenblokken, zet dan het blok ervoor, zoals X1:1 en X2:1.
parts-piece-symbol = Symbool
parts-piece-choose = Kies een functie
parts-piece-what-of = Functie van deel { $p0 }
parts-piece-what-type = Typ om de lijst in te korten
parts-piece-symbol-of = Symbool van deel { $p0 }
parts-piece-starter = { $p0 } · start
parts-piece-add = Een deel toevoegen
parts-piece-electrical-choose = Elektrisch deel: kiezen…
parts-piece-wires-wait = de draden { $p0 } hebben dit deel nog nodig
parts-piece-pins-of-none = Niet bij een deel: { $p0 }. Aan een deel toewijzen…
parts-piece-pins-remove = { $p0 } verwijderen
parts-levels = Etages
parts-levels-n = { $p0 } etages
parts-level = Etage
parts-level-side-1 = Zijde 1
parts-level-side-2 = Zijde 2
parts-level-deck-upper = bovenste etage
parts-level-deck-lower = lagere etage
parts-level-deck-bottom = onderste etage
parts-levels-note = Op de strook worden de etages van de blokken doorgenummerd: 1, 2, 3, dan 4, 5, 6. Een draadeinde wordt afgedrukt met de etage en de aansluiting: -X1:2/a.
parts-filter-maker-name = Filteren op fabrikant
parts-strip-in-passing = Een nieuw artikel voor de { $p1 } van { $p0 }.
parts-piece-none = Er is geen deel met de naam “{ $p0 }”. Delen heten naar hoe ze getekend worden. Een hoofdpool van een magneetschakelaar of een schakelaar is bijvoorbeeld een maakcontact. De aansluitingen (1/L1, 2/T1) onderscheiden het van een hulpcontact (13, 14).
parts-piece-found-by = { $p0 } · ook wel “{ $p1 }”
parts-menu-where-used = Tonen waar het gebruikt wordt
parts-menu-replace = In dit project vervangen…
parts-menu-show-where-used = Tonen waar het gebruikt wordt
part-replace-drawing-anew = { $p0 } wordt op de pagina's opnieuw getekend met “{ $p2 }” in plaats van “{ $p1 }”. De draden blijven op de aansluitingen met dezelfde naam.
part-replace-drawing-stays = { $p0 } is op de pagina's nog getekend met “{ $p1 }” en houdt de functie. Het nieuwe artikel wordt getekend met “{ $p2 }”. Om dat symbool te gebruiken, plaatst u het artikel opnieuw met Apparaat uit artikel… en verwijdert u het oude symbool.
part-replace-drawing-kept = { $p0 } houdt de oorspronkelijke tekening.
part-replace-drawing-numbers = { $p0 } houdt de oorspronkelijke tekening. In de lijsten wordt { $p1 } afgedrukt voor zijn { $p2 }.
parts-menu-unused = Geen apparaat in dit project gebruikt het.
parts-strip-in-passing-plain = Een nieuw artikel voor { $p0 }.
parts-new-plate = Nieuwe plaat…
parts-choose = Kiezen…
parts-choose-plate = Een plaat kiezen…
parts-choose-name = Een artikel kiezen voor { $p0 }
parts-new-accessory = Nieuw artikel…
parts-size-mm = { $p0 } mm
parts-size-mount-depth = { $p0 } · { $p1 } mm diep
parts-size-depth = { $p0 } mm diep
parts-connections-pins = Aansluitingen
parts-connections-open = De rij van aansluitingen { $p0 } openen
parts-connections-close = De rij van aansluitingen { $p0 } sluiten
parts-column-unit = { $p0 } ({ $p1 })
part-face-drawing = Volgens de tekening
part-face-drawn = Volgens de tekening: { $p0 }
parts-import = Importeren
parts-scope-import = Deze import
parts-set-strip = Geïmporteerde artikelen staan in de lijst. Ze worden pas opgeslagen als u ze opslaat in Mijn artikelen.
parts-set-project = Dit project heeft kopieën van { $p0 } van deze artikelen. { $p1 } daarvan zouden veranderen.
parts-set-project-stays = De kopie van { $p0 } in het project: { $p1 }.
parts-set-update = Ze bijwerken…
parts-set-group = Uit { $p0 }
parts-set-row = Rij { $p0 }
parts-set-row-part = Rij { $p0 }, { $p1 }
# Of several files a row is named by its file, and by its number there where it has no part number.
parts-set-file-part = { $p0 }, { $p1 }
parts-set-file-row = { $p0 }, rij { $p1 }
parts-set-file-line = { $p0 }: { $p1 }
parts-set-rows = { $p0 ->
    [one] { $p0 } rij
   *[other] { $p0 } rijen
    }
parts-set-count-line = { $p0 } · { $p1 } onvolledig
parts-set-files = { $p0 ->
    [one] { $p0 } bestand
   *[other] { $p0 } bestanden
    }
parts-set-columns = Kolommen
parts-set-read = Wat er gelezen is
parts-set-columns-head = Kolomtoewijzing
parts-set-columns-line = Wijzig een rij om de lijst links bij te werken
parts-set-saved-as-label = Opgeslagen als
parts-set-saved-as = De volgende tabel van deze bron wordt net zo gelezen.
parts-set-sizes = Breedte, Hoogte en Diepte komen in het overeenkomstige veld van de soort van de rij: de buitenmaat van een kast, de maat van een montageplaat of de maat van een apparaat in de kast. Als de tabel de waarden heeft die de lijsten nodig hebben, wijs dan aan elk een kolom toe: Breedte van een klem of een apparaat voor de montagelijst, Min. doorsnede en Max. doorsnede van een adereindhuls voor de draadlijst, en Doorsnede en Kleur van een draad voor de voorraad. Een rij zonder deze waarden wordt toch geïmporteerd. Wat er gelezen is toont wat ontbreekt.
parts-set-all-read = Elke rij levert een artikel op.
parts-set-new = { $p0 } nieuw
parts-set-changed = { $p0 } gewijzigd
parts-set-same = { $p0 } hetzelfde
parts-set-refused = { $p0 } geweigerd
parts-set-chip-new = nieuw
parts-set-chip-changed = gewijzigd
parts-set-chip-same = hetzelfde
parts-set-chip-refused = geweigerd
parts-set-save = { $p0 } opslaan in Mijn artikelen
parts-set-as-it-will-be = zoals het wordt · { $p0 }
parts-set-ready-for = { $p0 } · Klaar voor
parts-set-refused-line = { $p0 } kan niet worden geïmporteerd: { $p1 }
parts-set-cannot-import = Kan niet worden geïmporteerd: { $p0 }
parts-set-same-line = { $p0 }, is hetzelfde als het artikel dat u hebt. Voor deze rij wordt niets opgeslagen.
parts-set-changed-line = { $p0 }, wijzigt: { $p1 }.
parts-set-like-unused = Gebaseerd op wordt niet gebruikt, omdat het artikel al bestaat
parts-set-notes-line = { $p0 }: { $p1 }.
parts-set-left-out = deze cellen van het bestand worden niet geïmporteerd: { $p0 }
parts-set-starter = een startartikel. Gebruik Mijn eigen maken van { $p0 } en lees het bestand opnieuw.
parts-set-library = een artikel van { $p1 }. Gebruik Mijn eigen maken van { $p0 } en lees het bestand opnieuw.
parts-set-here = alleen in dit project. Bewaar het eerst in Mijn artikelen en lees het bestand opnieuw.
parts-set-changes = Wat wijzigt
parts-set-change = { $p0 } → { $p1 }
parts-set-repeats-line = { $p0 }, herhaalt { $p1 }.
parts-set-repeats-row = rij { $p0 }
parts-set-repeats-file = die uit { $p0 }
parts-set-lacks-line = { $p0 }, wordt geïmporteerd zonder gegevens die een lijst of een controle nodig heeft: { $p1 } Vul ze in het bestand in, of na het opslaan op het blad van het artikel.
# What several rows or files say alike, said once: how many, then at most five of them by name.
parts-set-lacks-many = { $p0 } artikelen komen binnen zonder gegevens die een lijst of een controle nodig heeft: { $p1 }. Elk staat in de lijst gemarkeerd als Onvolledig, en Klaar voor zegt wat eraan ontbreekt.
parts-set-same-many = { $p0 } artikelen zijn hetzelfde als artikelen die u hebt: { $p1 }. Daarvoor wordt niets opgeslagen.
parts-set-repeats-many = { $p0 } artikelen herhalen een eerder gelezen artikel: { $p1 }. Elk wordt één keer opgeslagen.
parts-set-changed-many = { $p0 } artikelen wijzigen { $p1 }: { $p2 }.
parts-set-documents-many = { $p0 } artikelen brengen { $p1 } documenten mee.
parts-set-files-hold = Gelezen bestanden: { $p0 }. Artikelen daarin: { $p1 }.
parts-set-files-of-hold = Gelezen bestanden: { $p0 } van { $p1 }. Niet gelezen: { $p2 }. Artikelen daarin: { $p3 }.
parts-set-files-repeats = Herhalingen van een eerder gelezen artikel: { $p0 }.
parts-set-holds-for = Dit geldt voor { $p0 } artikelen: { $p1 }.
parts-set-holds-for-files = Dit geldt voor { $p0 } bestanden: { $p1 }.
parts-set-and-more = { $p0 } en nog { $p1 }
parts-set-no-number = het artikelnummer ontbreekt. Vul het in het bestand in en lees het bestand opnieuw, of laat de rij weg.
parts-set-no-maker = de fabrikant ontbreekt. Vul die in het bestand in en lees het bestand opnieuw, of laat de rij weg.
parts-set-error-cell = de cel van kolom { $p0 } bevat de fout { $p1 }.
parts-set-maker-ambiguous = de fabrikant { $p0 } komt overeen met meerdere fabrikanten: { $p1 }.
parts-set-maker-letters = zijn fabrikant { $p0 } heeft geen letters of cijfers.
parts-set-number-letters = zijn artikelnummer { $p0 } heeft geen letters of cijfers.
parts-set-repeats-other = dezelfde fabrikant en hetzelfde nummer staan in rij { $p0 }, met andere waarden.
parts-set-repeats-other-file = dezelfde fabrikant en hetzelfde nummer staan in { $p0 }, met andere waarden.
parts-set-no-version = het artikel in Mijn artikelen heeft versie “{ $p0 }”, die niet kan worden opgehoogd. De wijziging kan niet als nieuwe versie worden opgeslagen.
parts-set-field = in kolom { $p0 }: { $p1 }
parts-set-like = de kolom Gebaseerd op bevat { $p0 }. Dat is geen artikel in Mijn artikelen, in dit project of in een bibliotheek.
# The number, the makers that have it, then one of them before the number as an example.
parts-set-like-several = de kolom Gebaseerd op bevat { $p0 }, een nummer dat meerdere fabrikanten gebruiken: { $p1 }. Zet de fabrikant voor het nummer: { $p2 }.
parts-export = Exporteren
parts-exported = { $p0 ->
    [one] { $p0 } artikel geschreven naar { $p1 }.
   *[other] { $p0 } artikelen geschreven naar { $p1 }.
    }
parts-exported-saved = { $p0 ->
    [one] { $p0 } artikel geschreven naar { $p1 }. Niet-opgeslagen wijzigingen staan er niet in.
   *[other] { $p0 } artikelen geschreven naar { $p1 }. Niet-opgeslagen wijzigingen staan er niet in.
    }
parts-many-title = { $p0 ->
    [one] { $p0 } artikel
   *[other] { $p0 } artikelen
    }
parts-many-line = { $p0 } artikelen geselecteerd. Een waarde die u typt, geldt voor alle artikelen. Een veld toont gemengd als de waarden verschillen, en Opslaan laat die waarden staan.
parts-many-mixed = gemengd
parts-many-refused = { $p0 } is niet opgeslagen: { $p1 }
parts-many-saved = { $p0 ->
    [one] { $p0 } artikel opgeslagen in Mijn artikelen.
   *[other] { $p0 } artikelen opgeslagen in Mijn artikelen.
    }
parts-many-parts = De geselecteerde artikelen
parts-many-own = Mijn eigen maken van { $p0 }
parts-many-cells = Ze hebben dezelfde aansluitingen. Een cel is leeg als de waarden verschillen, en die waarden blijven behouden.
parts-many-cell = Aansluiting { $p0 } · { $p1 }
# De rijen van Aansluitpunten (doc 07 §5.4): de rij Alle, en waar een rij bij hoort.
parts-connections-all = { $p0 ->
    [one] De { $p0 } aansluiting
   *[other] Alle { $p0 } aansluitingen
    }
parts-connections-level = Etage { $p0 }
parts-connections-channels = Kanalen
parts-connections-supply = Voeding
parts-connections-none = Nog geen aansluitingen. Benoem ze in de cellen Aansluitingen van de delen hierboven.
parts-connections-none-box = Nog geen aansluitingen. Voeg aansluitingen toe onder Op het schema hierboven.
parts-connections-ports-only = De aansluitingen van dit artikel zijn poorten, voor slangen en niet voor draden. Ze staan onder Poorten.
parts-connections-name-pins = Benoem de aansluitingen
parts-connections-taken = De nieuwe aansluitingen { $p0 } kregen de waarden die gelijksoortige aansluitingen gemeen hebben. Controleer ze aan de hand van het datablad.
# Opslaan in één stap (doc 07 §5.4): de melding, en de vraag waar het wijzigt wat getekend of verbonden is.
parts-saved-mine-project = { $p0 ->
    [one] { $p1 } is opgeslagen in Mijn artikelen. Het is ook bijgewerkt in dit project, waar { $p2 } het gebruikt.
   *[other] { $p1 } is opgeslagen in Mijn artikelen. Het is ook bijgewerkt in dit project, waar { $p2 } het gebruiken.
    }
parts-saved-mine-unused = { $p0 } is opgeslagen in Mijn artikelen. Het is ook bijgewerkt in dit project, maar nog geen apparaat gebruikt het.
parts-saved-here = { $p0 ->
    [one] { $p1 } is opgeslagen in dit project. { $p2 } gebruikt het.
   *[other] { $p1 } is opgeslagen in dit project. { $p2 } gebruiken het.
    }
parts-saved-here-unused = { $p0 } is opgeslagen in dit project. Nog geen apparaat gebruikt het.
save-part-title = { $p0 } opslaan en { $p1 } wijzigen?
save-part-yes = Opslaan en { $p0 } wijzigen
save-part-title-keeps = { $p0 } opslaan?
save-part-yes-keeps = Opslaan
save-part-devices = { $p0 ->
    [one] 1 apparaat
   *[other] { $p0 } apparaten
    }
save-part-lead-here = Er is nog niets opgeslagen. Opslaan en wijzigen corrigeert de kopie van het artikel in dit project. Annuleren wijzigt niets.
save-part-lead-here-keeps = Er is nog niets opgeslagen. Opslaan corrigeert de kopie van het artikel in dit project. Annuleren wijzigt niets.
save-part-pages = Op de pagina's
save-part-part = Het artikel
save-part-lists = Op de lijsten
save-part-connected = wat verbonden is, blijft verbonden
save-part-pins = { $p0 ->
    [one] { $p1 } op pagina { $p2 }: { $p3 }
   *[other] { $p1 } op pagina's { $p2 }: { $p3 }
    }
save-part-renamed = aansluiting { $p0 } wordt { $p1 }
save-part-pins-wires = { $p0 ->
    [one] de draad erop, { $p1 }, blijft verbonden
   *[other] de { $p0 } draden erop, { $p1 }, blijven verbonden
    }
save-part-pins-wires-some = { $p0 ->
    [one] de draad erop blijft verbonden
   *[other] de { $p0 } draden erop blijven verbonden, waaronder { $p1 }
    }
save-part-pins-wires-unnumbered = { $p0 ->
    [one] de draad erop blijft verbonden
   *[other] de { $p0 } draden erop blijven verbonden
    }
save-part-pins-xrefs = { $p0 ->
    [one] de kruisverwijzingen op pagina { $p1 } worden bijgewerkt
   *[other] de kruisverwijzingen op pagina's { $p1 } worden bijgewerkt
    }
save-part-other-projects = andere projecten met dit artikel houden hun kopie tot u ze opent en Bijwerken kiest
save-part-lists-none = de stuklijst verandert niet
save-part-replaces = Dit project heeft andere waarden dan het blad. Opslaan vervangt deze: { $p0 }.
reason-parts-save-asks = Opslaan wijzigt wat in dit project getekend of verbonden is. { $p0 } Sla op met confirm om de wijziging te maken.
reason-parts-save-replaces = Opslaan vervangt waarden die het blad niet toont. { $p0 } Sla op met confirm om ze te vervangen.
parts-save-part = Artikel opslaan
reason-parts-save-read-only = Er is niets opgeslagen. Dit project bevat het artikel, maar is alleen-lezen geopend. Open het project om te bewerken en sla dan op.
