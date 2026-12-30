# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The rule messages in nl-NL (doc 15 §3.8). A rule or attribute missing here falls back to en-GB; until
# 1.0 the message test lists the missing ones as warnings.

rule-ew-core-001 =
    .title = Manifest beschadigd
    .hint = Sla het project op om een nieuw manifest te schrijven, of neem de versie van een van beide kanten uit git.

rule-ew-core-002 =
    .title = Gemengde generatie
    .hint = Zet de bestanden van het project terug uit één opslag (git, de synchronisatieclient of een back-up), of speel een onverwacht beëindigde sessie opnieuw af met ew recover.

rule-ew-core-003 =
    .title = Vermeld bestand ontbreekt
    .hint = Zet het bestand terug uit git, de synchronisatieclient of een back-up, of laat een cloudmap het downloaden afmaken en open het project opnieuw.

rule-ew-core-004 =
    .title = Verweesd bestand
    .hint = Vergelijk het bestand met het project, voeg wat u nodig hebt samen als externe wijziging en verwijder daarna het bestand.

rule-ew-core-005 =
    .title = JSON-syntaxisfout
    .hint = Herstel het project met ew fmt --repair, of corrigeer de regel in een teksteditor.

rule-ew-core-006 =
    .title = Git-conflictmarkeringen
    .hint = Los het conflict op in git, of handel de conflictrecords af met ew merge resolve.

rule-ew-core-007 =
    .title = Schemaschending
    .hint = Corrigeer de regel in een teksteditor aan de hand van de referentie van het formaat, of zet die terug uit git.

rule-ew-core-008 = { $form ->
        [duplicate_number] { $module } heeft een tweede kanaal met nummer { $number }. Een module heeft één kanaal per nummer, dus dit kanaal wordt niet afgedrukt
        [channel] kanaal { $channel } hoort bij { $module }, dat geen PLC-module is. Verwijder het kanaal of maak van { $module } weer een module
        [end] een lijn wordt niet getekend omdat die eindigt op een aansluiting die { $device } niet heeft. Verwijder de lijn en teken die opnieuw
       *[form] folio { $page }: { $names ->
            [both] het kader voor paginatype { $type } gebruikt formulierkopie { $type_copy }, en het standaardkader gebruikt formulierkopie { $default_copy }
            [type] het kader voor paginatype { $type } gebruikt formulierkopie { $type_copy }
           *[default] het standaardkader gebruikt formulierkopie { $default_copy }
        }, die niet in het project zit. De pagina gebruikt het volgende kader
    }.
    .title = Verwijzing naar een ontbrekend record
    .hint = Herstel het record waarnaar verwezen wordt, of verwijder de verwijzing met de snelle oplossing.

rule-ew-core-009 =
    .title = Dubbele record-ID
    .hint = Verwijder de extra regel in een teksteditor, of geef het record een nieuwe ID als u beide wilt houden.

rule-ew-core-010 =
    .title = Record in het verkeerde bestand
    .hint = Sla het project op. Het record komt dan in het juiste bestand.

rule-ew-core-011 = { $form ->
        [file] { $file ->
            [page] het bestand van folio { $name }
            [layout] het layoutbestand van { $name }
            [a-layout] een layoutbestand
            [a-page] een paginabestand
            [import] een bestand van een import
           *[path] { $name }
        }: het samenvoegen kon { $side ->
            [ours] onze versie
            [theirs] hun versie
           *[other] één kant
        } niet lezen. De regels staan in een conflictrecord.
       *[record] { $target ->
            [project] het project
            [device] apparaat { $tag }
            [page] folio { $page }
            [function] een functie van apparaat { $tag }
            [connection-on] verbinding van { $from } naar { $to } op folio { $page }
            [connection] verbinding van { $from } naar { $to }
           *[other] { $kind }
        }: { $side ->
            [ours-deleted] onze versie heeft het verwijderd en hun versie wijzigde { $members }
            [theirs-deleted] hun versie heeft het verwijderd en onze versie wijzigde { $members }
           *[differ] onze en hun versie verschillen in { $members }
        }
    }
    .title = Conflictrecords aanwezig
    .hint = Kies voor elk conflict onze of hun versie met ew merge resolve, of verwijder het record dat conflicteert.

rule-ew-core-012 =
    .title = Structurele invariant geschonden
    .hint = De volgende wijziging van het record herstelt dit. U kunt het bestand ook terugzetten uit git.

rule-ew-core-014 =
    .title = Bibliotheekkopie gewijzigd
    .hint = Neem de kopie opnieuw over uit de bibliotheek, of behoud de wijziging.

rule-ew-core-015 =
    .title = Bestand ontbreekt
    .hint = Importeer het bestand opnieuw of zet het terug uit git, en verwijder het beschadigde bestand.

rule-ew-core-016 =
    .title = Gegevens uit een nieuwer formaat
    .hint = Open het project in de nieuwere versie van ElektraWatt waarin het is opgeslagen, of werk ElektraWatt bij.

rule-ew-core-017 =
    .title = Ongeldige bekende variant
    .hint = Voer de waarde opnieuw in bij Eigenschappen.

rule-ew-core-018 =
    .title = Onbekend afleidingsprofiel
    .hint = Open het project in een versie van ElektraWatt met dit profiel.

rule-ew-core-019 =
    .title = Leeslimiet overschreden
    .hint = Splits of herstel het bestand buiten ElektraWatt, en controleer waar het project vandaan komt.

rule-ew-core-021 = folio { $page } ligt buiten het foliobereik { $from }–{ $to } van sectie { $section }. Hernummer de pagina of verplaats die naar de sectie waarvan het bereik { $number } bevat.
    .title = Folio buiten zijn sectie
    .hint = Hernummer de pagina binnen het foliobereik van de sectie, of verplaats de pagina naar de sectie met het juiste bereik.

rule-ew-core-022 = { $count } pagina's hebben folio { $page } ({ $kinds }). Geef elke pagina een eigen folio.
    .title = Dubbel folio
    .hint = Open de melding om naar de pagina's te gaan. Wijzig in de eigenschappen de Folio van alle op één na.

rule-ew-core-023 = folio { $page } overschrijft de projectomschrijving in zijn titelblok met “{ $text }”
    .title = Overschrijving in het titelblok
    .hint = Verwijder de overschrijving om de gekoppelde projectwaarde weer af te drukken, of behoud die als de pagina een eigen tekst nodig heeft.

rule-ew-core-025 = het aantal pagina's van de inhoudsopgave kon niet worden bepaald. De inhoudsopgave gebruikt { $pages } pagina's, en alle overige rijen staan op de laatste pagina.
    .title = Inhoudsopgave zonder vast aantal pagina's
    .hint = Verkort de gegenereerde inhoudsopgave of de paginarijen daarin.

rule-ew-core-026 = { $family ->
        [terminal_diagram] klemmenstrook { $device } staat in geen klemmenschema
        [cable_overview_diagrams] kabel { $device } staat niet in het kabeloverzicht en de kabelschema's
       *[plc_overview] PLC-station { $device } staat in geen PLC-overzicht
    }. Voeg een rapportblok van die soort toe, of neem het op in een bestaand blok.
    .title = Rapport dekt niet alle records
    .hint = Wilt u de records niet op een rapport, sluit ze dan uit van het rapport.

rule-ew-core-027 = de lijst op pagina { $list } heeft { $pages } buiten het paginabereik { $from }–{ $to } van sectie { $section }. Vergroot het bereik van de sectie of laat de lijst op een eerdere pagina beginnen.
    .title = Lijstpagina buiten zijn sectie
    .hint = Vergroot het paginabereik van de sectie in Sectie bewerken…, of vul voor de lijst een eerdere Eerste pagina in.

rule-ew-core-028 = voorblad { $page } heeft lege cellen: { $cells }. Vul ze in met Titelblokvelden…
    .title = Lege cellen op het voorblad
    .hint = Gebruik Titelblokvelden… om de cellen in te vullen. Een waarde die daar is ingevuld, wordt op elke pagina afgedrukt.

rule-ew-core-031 = de kleur { $colour } van ader { $core } is ongeldig. { $codes } is geen IEC 60757-code en geen bedrijfscode van het kleurprofiel.
    .title = Ongeldige aderkleur
    .hint = Kies een kleurcode uit de norm voor aderkleuren, bijvoorbeeld BN in plaats van BR.

rule-ew-core-032 = ader { $core } { $form ->
        [foreign] is geen ader van het kabelartikel { $part }
        [lacking] van het kabelartikel { $part } ontbreekt in de kabel
       *[differs] wijkt af van ader { $def } van het kabelartikel { $part }: { $colour ->
            [yes] { $sep_colour }kleur { $colour_core } ≠ { $colour_part }
           *[no] {""}
        }{ $csa ->
            [yes] { $sep_csa }doorsnede { DECIMAL($csa_core) } ≠ { DECIMAL($csa_part) }
           *[no] {""}
        }{ $kind ->
            [yes] { $sep_kind }soort { $kind_core ->
                [shield] afscherming
               *[core] ader
            } ≠ { $kind_part ->
                [shield] afscherming
               *[core] ader
            }
           *[no] {""}
        }{ $pair ->
            [yes] { $sep_pair }paar { $pair_core } ≠ { $pair_part }
           *[no] {""}
        }
    }
    .title = Ader wijkt af van het artikel
    .hint = Neem de aders van het kabelartikel over, of kies het artikel dat deze ader heeft.

rule-ew-core-033 = { $cable } heeft nog geen lengte. Vul die in bij de eigenschappen, of routeer de kabel in de layout.
    .title = Kabel zonder lengte
    .hint = Vul de lengte in bij de eigenschappen van de kabel, routeer de kabel in de layout of kies een kabelartikel met een vaste lengte. Dit is alleen in de controle voor oplevering een fout.

rule-ew-core-034 = { $form ->
        [field] de { $count ->
            [one] draad
           *[many] draden
        } van { $inside } naar { $outside } { $count ->
            [one] zit niet in een kabel: { $wires }. Maak er een ader van een kabel van
           *[many] zitten niet in een kabel: { $wires }. Maak er aders van een kabel van
        }
       *[external] de externe verbinding { $far ->
            [unknown] van een onbekende locatie naar { $inside }
           *[known] { $connection }
        } heeft geen kabel: { $count ->
            [one] draad { $wires } is
           *[many] draden { $wires } zijn
        } geen kabelader. Voeg de kabel toe en wijs de aders toe
    }.
    .title = Externe verbinding zonder kabel
    .hint = Voeg de kabel toe die de locatie verlaat en wijs de aders toe aan de draden.

rule-ew-core-036 = ader { $core } is aan { $count } draden toegewezen ({ $wires }). Een ader kan maar één draad hebben.
    .title = Ader dubbel toegewezen
    .hint = Wijs de ader aan één verbinding toe, of gebruik een andere ader van de kabel.

rule-ew-core-037 = afscherming { $core } is aan geen van beide einden aangesloten. Sluit die aan één einde of aan beide einden aan.
    .title = Afscherming niet aangesloten
    .hint = Sluit de afscherming aan op een aardingspunt, of markeer die als bewust niet aangesloten.

rule-ew-core-038 = { $cable } { $by ->
        [tick] staat op Voorgemonteerd
       *[length] heeft de vaste lengte van het artikel, zoals een voorgemonteerde kabel
    }, maar artikel { $part } wordt per meter verkocht. De kabel wordt niet geknipt, en de wartel en de adereindhulzen bij de sensor staan niet in de lijsten.
    .title = Voorgemonteerde kabel van de haspel
    .hint = Zet voor een kabel van de haspel het vinkje Voorgemonteerd uit en vul de lengte in. Kies voor een kabel waarvan de fabrikant de einden heeft gemaakt een artikel dat per stuk wordt verkocht.

rule-ew-core-041 = { $device } heeft geen artikel en kan dus niet via de stuklijst worden besteld. { $form ->
        [lead] Kies er een in de eigenschappen (Artikel), of vink Voorgemonteerd aan als de kabel bij { $of } hoort.
       *[device] Kies er een in de eigenschappen (Artikel).
    }
    .title = Apparaat zonder artikel
    .hint = Open de melding om naar de eigenschappen van het apparaat te gaan. Kies daar bij Artikel een artikel uit de bibliotheek of een eigen artikel.

rule-ew-core-042 = artikel { $part } van { $device } heeft geen { $missing ->
        [description] omschrijving
        [manufacturer] fabrikant
       *[both] omschrijving en geen fabrikant
    }
    .title = Onvolledige artikelgegevens
    .hint = Vul de gegevens van het artikel aan in de bibliotheek en werk de ingebedde kopie bij.

rule-ew-core-043 = tijdelijk artikel “{ $part }” (artikelnummer TBD) wordt gebruikt door { $users }. Kies het artikel vóór de vrijgave.
    .title = Tijdelijk artikel
    .hint = Open de melding om naar de apparaten te gaan. Kies bij Artikel het echte artikel uit de bibliotheek of een eigen artikel.

rule-ew-core-044 = { $form ->
        [bus] { $end ->
            [connector] een connector
            [device] een apparaat:{ $port }
            [ip] einde { $port }
            [segment] een segmenteinde
           *[named] { $port }
        }: het stationsadres is TBD. Vul het in vóór de vrijgave
        [start] { $module }: het startadres van de { $which ->
            [input] ingangen
           *[output] uitgangen
        } is TBD. Vul het in vóór de vrijgave
       *[channel] { $module }: het adres van kanaal { $number } is TBD. Vul het in vóór de vrijgave
    }.
    .title = Open TBD-waarde
    .hint = Open de melding om naar de waarde te gaan die nog TBD is.

rule-ew-core-045 = { $form ->
        [pins] { $device } heeft { $count } contacten met dezelfde aansluitingen { $pins }. Een draad op het ene contact staat in de lijsten ook bij het andere. Geef elk contact eigen aansluitingen.
        [left] { $device } heeft een contact met de aansluitingen { $pins } dat de artikelen niet hebben.
       *[count] { $device } gebruikt { $need_no } maakcontacten, { $need_nc } verbreekcontacten en { $need_co } wisselcontacten. De artikelen hebben er { $have_no }, { $have_nc } en { $have_co }
    }
    .title = Meer hulpcontacten dan het artikel heeft
    .hint = Verwijder contacten uit de tekening, of kies een artikel met genoeg hoofd- en hulpcontacten. Hebben twee contacten dezelfde aansluitingen, kies dan een artikel met eigen aansluitingen voor elk contact, of vul andere aansluitingen in bij Eigenschappen ▸ Aansluitpunten.

rule-ew-core-047 = { $form ->
        [cable] { $device } heeft geen draden op de aders, maar telt nog mee in de lijsten. Leg draden op de aders, of verwijder de kabel.
       *[device] { $device } is op geen enkele pagina getekend. Het kenmerk toont ? in plaats van het paginanummer{ $part ->
            [yes] , en het telt nog mee in de stuklijst
           *[no] {""}
        }. Teken het op een pagina, of verwijder het als het niet nodig is.
    }
    .title = Apparaat niet getekend of niet aangesloten
    .hint = Open de melding om naar de eigenschappen van het apparaat te gaan. Sleep het apparaat vanuit de lijst Apparaten op een pagina, of verwijder het. Leg bij een kabel de aders op draden met Tekenen ▸ Verbinden ▸ Aders verbinden…, of verwijder de kabel.

rule-ew-core-085 = { $device } gebruikt variant { $variant }, die { $part } niet heeft
    .title = Variant niet in het artikel
    .hint = Kies in Eigenschappen ▸ Artikelen ▸ Variant een variant die het artikel heeft. Tot die tijd staat het artikel zelf in de lijsten.

rule-ew-core-048 = { $device } wordt { $form ->
        [covered-twice] gedekt door { $count } bestelcodes van { $assembly }. De artikelen zouden { $count } keer worden afgedrukt
       *[uncovered] door geen enkele bestelcode van { $assembly } gedekt. De eigen artikelen staan in de stuklijst van de samenstelling naast de geconfigureerde producten
    }.
    .title = Bestelcodes dekken de samenstelling niet
    .hint = Neem de ontbrekende onderliggende apparaten op in een bestelcode van de samenstelling, of verwijder ze uit de samenstelling.

rule-ew-core-051 = onderbrekingspunt { $name } { $form ->
        [no-cp] heeft geen aansluitpunt en kan geen paar vormen
        [target] op { $at } is een doel zonder bron. Plaats de bron waar de potentiaal vertrekt, of maak van deze markering de bron.
        [source] op { $at } is een bron zonder doel. Plaats een doel waar de potentiaal aankomt, of maak van deze markering een doel.
       *[unpaired] heeft geen tegenhanger, dus de draad heeft een open einde
    }
    .title = Onderbrekingspunt zonder tegenhanger
    .hint = Plaats de ontbrekende bron of het ontbrekende doel met dezelfde naam, of wijzig de Richting van deze markering in Eigenschappen.

rule-ew-core-052 = onderbrekingspunt { $name }: { $form ->
        [flagged] { $count } punten zijn als sterbron gemarkeerd. Laat de markering op één ervan staan
       *[sources] er zijn { $count } bronpunten en geen sterbron. Maak ze op één na tot doel, of markeer er één als sterbron
    }.
    .title = Dubbelzinnig onderbrekingspunt
    .hint = Open de melding om naar de onderbrekingspunten te gaan. Wijzig hun richting of Sterbron in de eigenschappen.

rule-ew-core-053 = { $item }: { $form ->
        [outside] buiten het kader. Het anker van het doel heeft geen cel
       *[empty] lege cel. In cel { $cell } is niets van het doel getekend, omdat het ankerbeleid het anker daarbuiten plaatst
    }.
    .title = Ongeldige cel voor de kruisverwijzing
    .hint = Herstel het standaardbeleid voor ankers, of verplaats het anker naar een cel waarin het doel is getekend.

rule-ew-core-061 = { $name } is { DECIMAL($height) } mm hoog, te klein om op papier te lezen. Maak de tekst minstens { DECIMAL($minimum) } mm hoog in Tekststijlen.
    .title = Tekst onder de minimale hoogte
    .hint = Open de melding om naar de stijl in Tekststijlen te gaan. Maak de stijl daar minstens 1,2 mm hoog, of kies Op 1,2 mm zetten.

rule-ew-core-062 = De tekst “{ $text }” van { $device } is te lang voor zijn cel { $place ->
        [off-grid] op folio { $page }
       *[cell] in { $cell }
    }. De tekst wordt kleiner afgedrukt dan de kleinste leesbare hoogte van { DECIMAL($minimum) } mm, of loopt buiten de cel. Maak de tekst korter, of zet een spatie in het lange woord.
    .title = Tekst te lang voor zijn cel
    .hint = Kort de functietekst in van het apparaat dat op die in- of uitgang is aangesloten, of zet een spatie waar het lange woord mag worden afgebroken. U kunt de aansluitingen van de kaart ook meer ruimte geven.

rule-ew-core-063 = een tekst op folio { $page } heeft de grootte { $style }, die niet bij een tekststijl hoort. Geef de tekst een tekststijl.
    .title = Tekstgrootte zonder tekststijl
    .hint = Geef de tekst een van de tekststijlen van het project in plaats van een vrije grootte.

rule-ew-core-065 = omschrijving “{ $text }” van artikel { $part }{ $form ->
        [rating] {" "}bevat de nominale waarde { $matches }. Verplaats die naar de technische gegevens
       *[unit-format] : onjuiste eenheidsnotatie { $matches }. Zet een spatie tussen getal en eenheid, en schrijf eenheden zoals in SI
    }.
    .title = Technische gegevens in de omschrijving
    .hint = Verplaats nominale waarden en technische gegevens uit de omschrijving naar hun eigen velden.

rule-ew-core-067 = { $line ->
        [tube] Slang
       *[wire] Draad
    } { $wire } kruist { $point ->
        [junction] de aftakking in { $pin }
        [junction-off-grid] een aftakking
       *[cp] { $pin }
    } zonder ermee verbonden te zijn, dus op papier lijkt hij aangesloten. Routeer hem opnieuw zodat hij ernaast loopt.
    .title = Draad door een aansluitpunt
    .hint = Open de melding om de draad op de pagina te selecteren. Kies Routeren, of sleep de ronde grepen zodat de draad vrij blijft van het punt.

rule-ew-core-068 = { $line ->
        [tube] Slang
       *[wire] Draad
    } { $wire } ligt over { $other } op pagina { $page }, dus op papier zijn de twee niet uit elkaar te houden. Routeer een van beide opnieuw.
    .title = Draad over een andere draad
    .hint = Open de melding om beide draden op de pagina te selecteren. Kies Routeren, of sleep de grepen van één draad, zodat elke draad een eigen lijn heeft.

rule-ew-core-069 = { $line ->
        [tube] Slang
       *[wire] Draad
    } { $wire } loopt door { $symbol ->
        [ip] onderbrekingspunt { $device }
       *[device] { $device }
    }.
    .title = Draad door een symbool
    .hint = Selecteer de draad en gebruik Routeren, of verplaats het symbool.

rule-ew-core-070 = { $line ->
        [tube] Slang
       *[wire] Draad
    } { $wire } loopt door { $owner ->
        [free-text] de vrije tekst “{ $text }”
        [structure-box] het bijschrift “{ $text }” van een structuurkader
        [ip] de tekst “{ $text }” van onderbrekingspunt { $device }
        [wire] het nummer “{ $text }” van { $device }
        [mark] de kabelmarkering “{ $text }”
       *[symbol] de tekst “{ $text }” van { $device }
    }.
    .title = Draad door een tekst
    .hint = Selecteer de draad en gebruik Routeren, of verplaats de tekst.

rule-ew-core-071 = een grafische lijn eindigt op { $cp } maar maakt geen elektrische verbinding. Teken in plaats daarvan een verbinding.
    .title = Grafische lijn op een aansluitpunt
    .hint = Vervang de grafische lijn door een verbinding.

rule-ew-core-072 = { $place ->
        [off-grid] Een aftakking op folio { $page } verbindt vier draden. Teken in plaats daarvan twee T-aftakkingen.
       *[cell] De aftakking in { $cell } verbindt vier draden. Teken in plaats daarvan twee T-aftakkingen.
    }
    .title = Vierwegaftakking
    .hint = Open de melding om naar de aftakking te gaan. Verplaats één tak een rasterstap, zodat elke aftakking drie draden verbindt.

rule-ew-core-073 = { $line ->
        [tube] Slang { $wire } heeft geen route en is als gestreepte lijn getekend.
       *[wire] Draad { $wire } heeft geen route en is als gestreepte lijn getekend.
    }
    .title = Draad zonder route
    .hint = Gebruik Routeren. Als dat geen vrije weg vindt, versleep dan de grepen van de draad of verplaats de symbolen.

rule-ew-core-074 = { $line ->
        [tube] Slangen
       *[wire] Draden
    } { $wire } en { $other } maken een bocht op hetzelfde punt { $place ->
        [off-grid] op folio { $page }
       *[cell] in { $cell }
    } zonder aftakking, dus op papier lijken ze verbonden. Routeer een van beide opnieuw.
    .title = Draden raken elkaar zonder verbinding
    .hint = Open de melding om beide draden te selecteren. Routeer er een opnieuw, of sleep een bocht een rasterstap verder.

rule-ew-core-075 = { $owner ->
        [free-text] De vrije tekst “{ $text }”
        [structure-box] Het bijschrift “{ $text }” van een structuurkader
        [ip] De tekst “{ $text }” van onderbrekingspunt { $device }
        [wire] Het nummer “{ $text }” van { $device }
        [mark] De kabelmarkering “{ $text }”
       *[symbol] De tekst “{ $text }” van { $device }
    } staat op de tekst “{ $other }” { $place ->
        [off-grid] op folio { $page }
       *[cell] in { $cell }
    }, zodat geen van beide te lezen is. Verplaats een van beide.
    .title = Overlappende teksten
    .hint = Sleep een van de teksten naar een vrije plek, of verplaats het symbool. Draadnummers en kabelteksten kunt u niet slepen. Verplaats dan de draad of de andere tekst. Een draadnummer heeft een draad nodig die langer is dan het nummer. Zet de onderdelen verder uit elkaar, of gebruik Schikken en routeren.

rule-ew-core-076 = { $owner ->
        [free-text] De vrije tekst “{ $text }”
        [structure-box] Het bijschrift “{ $text }” van een structuurkader
        [ip] De tekst “{ $text }” van onderbrekingspunt { $device }
        [wire] Het nummer “{ $text }” van { $device }
        [mark] De kabelmarkering “{ $text }”
       *[symbol] De tekst “{ $text }” van { $device }
    } staat op { $symbol ->
        [ip] onderbrekingspunt { $part }
       *[device] { $part }
    } { $place ->
        [off-grid] op folio { $page }
       *[cell] in { $cell }
    }. { $owner ->
        [wire] Verplaats het symbool of de draad.
        [mark] Verplaats het symbool of de draad.
       *[text] Verplaats de tekst of het symbool.
    }
    .title = Tekst over een symbool
    .hint = Sleep de tekst naar een vrije plek, of verplaats het symbool. Draadnummers en kabelteksten kunt u niet slepen. Verplaats dan het symbool of de draad. Een draadnummer heeft een draad nodig die langer is dan het nummer. Zet de onderdelen verder uit elkaar, of gebruik Schikken en routeren.

rule-ew-core-077 = { $symbol ->
        [ip] Onderbrekingspunt { $device }
        [sensor-mark] De markering van sensor { $device }
       *[device] { $device }
    } { $form ->
        [outside] staat buiten het tekengebied van pagina { $page }. { $symbol ->
            [sensor-mark] Sleep de markering binnen het kader.
           *[device] Verplaats het binnen het kader.
        }
        [pin] staat op { $other_symbol ->
            [ip] onderbrekingspunt { $other }
           *[device] { $other }
        }, maar op de pagina is er geen { $line ->
            [tube] slang tussen. Verplaats een van beide drie rasterstappen en teken de slang.
           *[wire] draad tussen. Verplaats een van beide drie rasterstappen en teken de draad.
        }
       *[part] overlapt { $other_symbol ->
            [ip] onderbrekingspunt { $other }
            [sensor-mark] de markering van sensor { $other }
           *[device] { $other }
        }. { $symbol ->
            [sensor-mark] Sleep de markering naar een vrije plek.
           *[device] Verplaats een van beide.
        }
    }
    .title = Overlappende symbolen
    .hint = Open de melding om de symbolen te selecteren. Sleep een van beide naar een vrije plek.

rule-ew-core-081 = vrijstelling { $waiver } voor { $rule } { $form ->
        [not-evaluated] is niet beoordeeld omdat de regel niet is uitgevoerd in schema { $scheme } ({ $mode ->
            [online] online
           *[release] vrijgave
        }modus)
       *[unmatched] hoort bij geen enkele bevinding. Verwijder de vrijstelling of corrigeer het doel.
    }
    .title = Vrijstelling zonder bevinding
    .hint = Verwijder de vrijstelling, of wijzig het doel in de bevinding waarvoor de vrijstelling bedoeld was.

rule-ew-core-083 = regel { $rule } { $form ->
        [prevent] kon de wijziging niet controleren door een interne fout, en de wijziging is niet doorgevoerd. Meld het defect
       *[scope] kon door een interne fout niet worden beoordeeld voor { $scope }, en de bevindingen daar ontbreken. Meld het defect
    }.
    .title = Regel niet uitgevoerd
    .hint = Meld het defect. De bevindingen van de regel in dat bereik ontbreken tot het is verholpen.

rule-ew-core-086 = { $form ->
        [page] Pagina { $page } heeft geen locatie, dus de apparaten die erop getekend zijn hebben er ook geen: { $devices }{ $more ->
            [none] {""}
           *[other] {" "}en nog { $more }
        }. Ze staan niet in een kastlayout, en de controle op { $rules } is voor deze apparaten niet mogelijk. Vul een locatie in bij de Eigenschappen van de pagina.
        [voltage] { $potentials }{ $more ->
            [none] {""}
           *[other] {" "}en nog { $more }
        } { $count ->
            [one] heeft
           *[many] hebben
        } geen spanning, dus de controle op { $rules } is voor het project niet mogelijk. { $how ->
            [gives] Vul in Artikelen bij de aansluitingen van de kaart de uitgangsspanning in.
            [both] Vul die in bij Spanning in de Eigenschappen van de potentiaal, of vul in Artikelen de uitgangsspanning in.
           *[voltage] Vul die in bij Spanning in de Eigenschappen van de potentiaal.
        }
       *[device] { $device } heeft geen locatie. Het staat niet in een kastlayout, en de controle op { $rules } is voor dit apparaat niet mogelijk. Vul een locatie in bij Eigenschappen, of gebruik Locatie… in de lijst Apparaten.
    }
    .title = Niet gecontroleerd
    .hint = Vul de ontbrekende gegevens in: een locatie voor de pagina of het apparaat, of een spanning voor de potentiaal.

rule-ew-fl-001 = { $form ->
        [many] { $valve }: werkpoorten { $ports } zijn open. Sluit ze aan, zet er een blindstop op of blind ze af
       *[one] { $valve }: werkpoort { $port } is open. Sluit hem aan, zet er een blindstop op of blind hem af
    }.
    .title = Werkpoort open
    .hint = Teken de werkleiding, of sluit de poort af met een blindstop, een geluiddemper of een afblinding.

rule-ew-fl-002 = { $form ->
        [excess] { $valve }: magneetspoel { $solenoid } is aan { $count } kanalen gekoppeld: { $channels }
        [undeclared] { $valve }: { $channel } is gekoppeld aan een spoel die het artikel niet heeft
       *[unbound] { $valve }: magneetspoel { $solenoid } is niet aan een PLC-uitgang gekoppeld. Koppel er een aan.
    }
    .title = Magneetspoelen en hun uitgangen
    .hint = Open de melding om naar het ventiel te gaan. Op een ventieleiland met busknooppunt is de uitgang een kanaal van het ventieleiland. Op een multipol-ventieleiland is het de uitgang die met een draad op de stekkerpen is aangesloten.

rule-ew-fl-004 = { $form ->
        [blank] { $module }: positie { $position } is afgesloten met blindplaat { $device }
       *[valve] { $module }: positie { $position } bevat reserveventiel { $device }
    }
    .title = Posities in reserve
    .hint = Laat het reserveventiel of de blindplaat staan, of plaats een ventiel dat in gebruik is op de positie.

rule-ew-fl-005 = het fluïdnet bij { $at } heeft meer dan één medium: { $media }. Gebruik één medium per net.
    .title = Twee media in één net
    .hint = Verwijder een van de mediumdefinities, of scheid de netten.

rule-ew-fl-006 = { $form ->
        [od] slang { $tube } heeft een buitendiameter van { DECIMAL($od) } mm, maar poort { $port } is voor { DECIMAL($port_od) } mm
        [thread] slang { $tube }: koppeling { $part } bij { $port } is voor { $fitting_thread }, maar de poort is { $port_thread }
        [stem] slang { $tube }: koppeling { $part } bij { $port } heeft een steeknippel van { DECIMAL($fitting_thread) } mm, maar de poort is voor { DECIMAL($port_thread) } mm
        [holds] slang { $tube }: koppeling { $part } bij { $port } is voor { DECIMAL($fitting_thread) } mm, maar de steeknippel van de poort is { DECIMAL($port_thread) } mm
        [fitting_od] slang { $tube }: koppeling { $part } bij { $port } is voor een slang van { DECIMAL($fitting_od) } mm, maar de slang is { DECIMAL($od) } mm
        [tee] het T-stuk van slangen { $tubes }: { $part } past niet op slangen van { $sizes } mm
       *[rating] slang { $tube } is berekend op { DECIMAL($rating) } bar, minder dan de { DECIMAL($pressure) } bar in het net
    }
    .title = Slang past niet
    .hint = Kies een slang die bij de poort en bij de druk van het medium past, of wijzig de koppeling in de slangentabel. De koppeling van een T-stuk wijzigt u in de eigenschappen van het T-stuk.

rule-ew-fl-007 = { $missing ->
        [material] slang { $tube } is { DECIMAL($size) } mm maar heeft geen materiaal. Stel een materiaal in voor de slang, of voor de standaardslang van het medium of het project
       *[spec] slang { $tube } heeft geen slangspecificatie. Stel een standaardslang in voor het medium of het project, of stel de specificatie in op de slang
    }.
    .title = Slang zonder specificatie
    .hint = Open de melding om naar de slang te gaan en stel die daar in, of stel één standaardslang in voor alle slangen van het medium.

rule-ew-fl-008 = { $form ->
        [gallery] { $terminal }: verdeelkanaal { $gallery } ({ $count } ontluchtingspoorten) heeft geen geluiddemper, verzamelleiding of afsluiting.
       *[ports] Ontluchting { $ports } heeft geen geluiddemper, verzamelleiding of afsluiting.
    }
    .title = Ontluchting open
    .hint = Plaats een geluiddemper, teken een verzamelleiding of sluit de ontluchting af.

rule-ew-fl-009 = { $device }: de spoel is voor { $voltage }, maar { $feeds } { $count ->
        [one] voedt
       *[many] voeden
    } hem.
    .title = Spoelspanning
    .hint = Kies een artikel met een spoel voor deze voedingsspanning, of voed de spoel uit een potentiaal met de spanning van de spoel.

rule-ew-fl-010 = { $form ->
        [valve] { $device }: er komt geen perslucht op poort { $port }. Teken de voedingsleiding erheen, of kies daar Medium aan poort definiëren.
       *[gallery] { $device }: er komt geen perslucht bij de ventielen, omdat er niets op de voeding van het ventieleiland is aangesloten. Teken de voedingsleiding naar de voedingspoort, of kies daar Medium aan poort definiëren.
    }
    .title = Geen voeding
    .hint = Open de melding om naar de poort te gaan en klik er met rechts op voor Medium aan poort definiëren.

rule-ew-fl-011 = { $valve } stuurt { $target } aan, maar de werkleidingen gaan naar { $device }
    .title = Aangestuurd apparaat wijkt af
    .hint = Koppel het ventiel aan het apparaat waar de leidingen naartoe gaan, of teken de leidingen naar het apparaat dat het ventiel aanstuurt.

rule-ew-fl-012 = { $form ->
        [role] werkpoort { $working } is verbonden met { $other } zonder ventiel ertussen
       *[valve] { $ports } zijn poorten van hetzelfde ventiel en zijn met elkaar verbonden
    }
    .title = Poortfuncties in conflict
    .hint = Open de melding om naar de slang te gaan. Verwijder die en teken elke werkleiding naar een verbruiker.

rule-ew-fl-013 = { $form ->
        [both] { $parent }: positie { $position } bevat zowel { $a } als { $b }
        [modules] { $parent }: positie { $position } bevat zowel { $a } als { $b }
        [outside] { $module }: positie { $position } ligt buiten de { $count } ventielposities
        [outside_free] { $module }: positie { $position } ligt buiten de { $count } ventielposities. Vrije posities: { $free }.
        [outside_full] { $module }: positie { $position } ligt buiten de { $count } ventielposities, en alle posities zijn bezet
       *[empty] { $module }: positie { $position } is leeg. Plaats een ventiel, of klik met rechts op de positie en kies Blindplaat.
    }
    .title = Bezetting
    .hint = Open de melding om naar het ventieleiland te gaan. Op elke positie komt één ventiel of blindplaat, en elke module heeft een eigen positie.

rule-ew-fl-014 = slang { $tube } gaat van { $from } naar { $to } zonder schotdoorvoer
    .title = Slang verlaat een locatie
    .hint = Plaats een schotdoorvoer waar de slang de locatie verlaat, of accepteer de overgang.

rule-ew-fl-016 = { $form ->
        [estimate] slang { $tube } heeft een geschatte lengte van { DECIMAL($length) } m. Vul de lengte in waarop de slang wordt geknipt.
        [no_location] slang { $tube } heeft geen lengte, en { $end } heeft geen locatie voor een schatting. Vul de lengte in de slangentabel in.
       *[missing] slang { $tube } heeft geen lengte. Vul die in de slangentabel in, of vul een schatting voor de twee locaties in bij Instellingen fluïdtechniek…
    }
    .title = Slang zonder lengte
    .hint = Vul de lengte in de slangentabel of in de eigenschappen van de slang in. Een schatting uit Instellingen fluïdtechniek… is genoeg tijdens het tekenen, maar voor een vrijgave is een ingevulde lengte nodig.

rule-ew-fl-017 = { $form ->
        [leaves] { $sensor } ({ $position } op { $actuator }) is bedraad naar { $terminals }, maar is van daar niet op een ingang in dit project aangesloten. Sluit die klemmen op een ingang aan, tenzij een andere besturing de sensor leest
       *[open] { $sensor } ({ $position } op { $actuator }) is niet op een ingang aangesloten. Steek hem in een ingang, of teken hem op een elektrische pagina en sluit hem met draden aan
    }.
    .title = Sensor zonder ingang
    .hint = Steek de sensor in een vrije ingang met de link op de rij Ingang, of teken het elektrische symbool op een elektrische pagina en sluit het met draden op een ingang aan.

rule-ew-fl-018 = { $actuator } beweegt { DECIMAL($load) } N. Dat is { $share } % van de { $force } N bij uitschuiven op { DECIMAL($pressure) } bar, boven de projectgrens van { DECIMAL($warn) } %. Kies een grotere zuiger of een hogere druk.
    .title = Last boven de waarschuwingsgrens
    .hint = Gebruik Artikel vervangen… om een cilinder met een grotere zuiger te kiezen. De waarschuwingsgrens staat in Instellingen fluïdtechniek….

rule-ew-fl-019 = { $unit } laat { $approx ->
        [yes] ≈ { DECIMAL($passes) }
       *[no] { DECIMAL($passes) }
    } Nl/min door inclusief { DECIMAL($leakage) } % lektoeslag, meer dan het nominale debiet van { DECIMAL($qn) } l/min. Kies een eenheid met een groter nominaal debiet, of verlaag de cycli.
    .title = Eenheid te klein voor het luchtdebiet
    .hint = Het debiet is het gemiddelde luchtverbruik bij de cycli die in de actuatorentabel zijn ingevuld. Het tabblad Luchtverbruik en kracht toont waaruit het bestaat.

rule-ew-fl-020 = { $actuator } heeft { $need } Nl/min nodig om met { DECIMAL($speed) } mm/s te bewegen bij { DECIMAL($pressure) } bar, maar ventiel { $valve } heeft een nominaal debiet van { DECIMAL($qn) } l/min. Kies een ventiel met een groter debiet, of een lagere snelheid.
    .title = Ventieldebiet te laag voor de snelheid
    .hint = Vergelijk het benodigde debiet met het nominale debiet van het ventiel in de actuatorentabel. De werkelijke snelheid wordt niet berekend.

rule-ew-fl-021 = { $form ->
        [area] posities { $first }–{ $last } van { $terminal } vallen buiten het tekengebied van { $page }. Er passen er maar { $fit }.{ $after_kind ->
            [none] {""}
           *[some] {" "}{ $after }
        }
        [area_none] posities { $first }–{ $last } van { $terminal } vallen buiten het tekengebied van { $page }. Geen enkele past daar.{ $after_kind ->
            [none] {""}
           *[some] {" "}{ $after }
        }
        [area_one] positie { $first } van { $terminal } valt buiten het tekengebied van { $page }{ $after_kind ->
            [none] {""}
           *[some] . { $after }
        }
        [page] { $terminal } heeft twee delen op { $page }. Elk deel moet op een eigen fluïdpagina staan.{ $after_kind ->
            [none] {""}
           *[some] {" "}{ $after }
        }
        [first] { $terminal } is getekend in één deel dat op positie { $first } begint ({ $page }). Het eerste deel van een ventieleiland moet op positie 1 beginnen.{ $after_kind ->
            [none] {""}
           *[some] {" "}{ $after }
        }
       *[order] { $terminal } is getekend in delen die niet in de volgorde van de posities staan ({ $pages }){ $after_kind ->
            [none] {""}
           *[some] . { $after }
        }
    }
    .title = Ventieleiland niet volledig getekend
    .hint = Teken elk deel van een ventieleiland op een eigen fluïdpagina. Gebruik Hier een deel beginnen op een positie in de weergave van het ventieleiland om vast te leggen waar een deel begint.

rule-ew-fl-022 = slangnummer { $number } staat op { $count } slangen: { $tubes }
    .title = Slangnummerconflict
    .hint = Houd het nummer op één van de slangen. Vul bij de andere slangen een ander Slangnummer in bij Eigenschappen, of maak het leeg.

rule-ew-fl-023 = { $device } heeft geen medium, dus de druk erachter is niet bekend. Kies een medium in de eigenschappen.
    .title = Persluchtvoeding zonder medium
    .hint = Selecteer de voeding en kies het medium in Eigenschappen, of klik er met rechts op en gebruik Medium. De krachten, het luchtverbruik en de drukklassen van de slangen zijn hierop gebaseerd.

rule-ew-fl-024 = { $form ->
        [itself] { $sensor } is op zichzelf gemonteerd, dus de montage heeft geen effect. Verwijder die
       *[round] { $sensor } is gemonteerd op { $actuator }, dat zelf van { $sensor } afhangt, dus de montage heeft geen effect. Verwijder die
    }.
    .title = Circulaire montage
    .hint = Verwijder de montage met de snelle oplossing. Gebruik Sensoren toevoegen… op de cilinder om een sensor te monteren.

rule-ew-fl-025 = { $device } heeft geen ingestelde druk, dus erachter wordt gerekend met de ingangsdruk van { DECIMAL($pressure) } bar. Vul de ingestelde druk in bij de eigenschappen.
    .title = Drukregelaar zonder ingestelde druk
    .hint = Selecteer de drukregelaar of de verzorgingseenheid en vul de ingestelde druk in bij Eigenschappen. Vul voor een regelaar die de volle druk doorlaat die druk in.

rule-ew-fl-026 = { $form ->
        [medium] { $device } is ingesteld op { DECIMAL($set) } bar, maar erachter geldt de druk van medium { $medium }. Wijzig de druk van dat medium, of kies Geen bij Medium van de slang achter { $device }
       *[inlet] { $device } is ingesteld op { DECIMAL($set) } bar, maar de ingangsdruk is slechts { DECIMAL($pressure) } bar, dus de druk erachter is { DECIMAL($pressure) } bar. Vul een lagere ingestelde druk in, of verhoog de voedingsdruk
    }.
    .title = Ingestelde druk zonder effect
    .hint = Een drukregelaar kan de druk alleen verlagen. Vul een ingestelde druk in die lager is dan de ingangsdruk, of verhoog de voedingsdruk. Is er achter de regelaar een medium ingesteld, dan geldt daar de druk van dat medium. Wijzig die druk, of kies Geen bij Medium van de slang achter de regelaar.

rule-ew-fl-027 = { $form ->
        [one] { $device }: de blindstop in poort { $ports } heeft geen artikel en staat niet op een stuklijst. Gebruik Koppelingen voorstellen… om een artikel te kiezen
       *[more] { $device }: de blindstoppen in poorten { $ports } hebben geen artikel en staan niet op een stuklijst. Gebruik Koppelingen voorstellen… om de artikelen te kiezen
    }.
    .title = Blindstop zonder artikel
    .hint = Gebruik Koppelingen voorstellen… op het tabblad Fluïdtechniek om voor elke dichte poort een blindstop te kiezen die op de schroefdraad of steekmaat past. Past er geen, maak de blindstop dan eerst in Artikelen, of kies een andere met Blindstop kiezen… op de rij van de poort in Eigenschappen.

rule-ew-fl-028 = { $sensor } zit op { $actuator }, die zonder magnetische zuiger is getekend. Een magnetische sensor schakelt daar niet.
    .title = Cilinder zonder magneet getekend
    .hint = Kijk in het datablad van de cilinder. Is de zuiger magnetisch, kies dan in Artikelen voor het artikel Magnetische dubbelwerkende cilinder.

rule-ew-fl-029 = { $form ->
        [one] { $valve }: het eigen artikel heeft { $own } voor poort { $ports }, maar het artikel van { $terminal } heeft { $base }. De lijsten gebruiken de gegevens van het ventieleiland
       *[more] { $valve }: het eigen artikel heeft { $own } voor poorten { $ports }, maar het artikel van { $terminal } heeft { $base }. De lijsten gebruiken de gegevens van het ventieleiland
    }.
    .title = Poortgegevens van ventiel en ventieleiland verschillen
    .hint = Kijk in de databladen of de poort op het ventiel zit of op het ventieleiland eronder. Maak in Artikelen de Aansluiting en de maat van die poort leeg bij het artikel dat de poort niet heeft.

rule-ew-fl-030 = { $form ->
        [one] { $device }: de slang aan poort { $ports } heeft geen koppeling voor de schroefdraad, dus de koppeling staat niet op een stuklijst. Gebruik Koppelingen voorstellen… om er een te kiezen
        [no_data_one] { $device }: het artikel heeft voor poort { $ports } geen schroefdraad en geen steekmaat, dus krijgt de slang daar geen koppeling en staat de koppeling niet op een stuklijst. Vul in Artikelen bij de poort een van de twee in
        [no_data_more] { $device }: het artikel heeft voor poorten { $ports } geen schroefdraad en geen steekmaat, dus krijgen de slangen daar geen koppelingen en staan de koppelingen niet op een stuklijst. Vul in Artikelen bij elke poort een van de twee in
       *[more] { $device }: de slangen aan poorten { $ports } hebben geen koppelingen voor de schroefdraad, dus de koppelingen staan niet op een stuklijst. Gebruik Koppelingen voorstellen… om ze te kiezen
    }.
    .title = Slang zonder koppeling aan een poort
    .hint = Gebruik Koppelingen voorstellen… op het tabblad Fluïdtechniek om voor elk slangeinde een koppeling te kiezen die bij de schroefdraad van de poort en de maat van de slang past. Past er geen, maak de koppeling dan eerst in Artikelen, of kies er een op de rij van de slang in de slangentabel. Heeft het artikel voor een poort geen schroefdraad en geen steekmaat, vul dan eerst een van de twee in bij Artikelen.
rule-ew-fl-031 = { $form ->
        [two] { $why }
        [fitting] Koppeling { $part } past niet op poort { $port } van { $device }: { $fitting ->
            [external] de koppeling heeft een buitendraad
            [internal] de koppeling heeft een binnendraad
            [stem] de koppeling heeft een steeknippel
           *[push_in] de koppeling is alleen voor slangen
        } en { $end ->
            [external] de poort heeft een buitendraad. Verwijder de koppeling en kies met Koppelingen voorstellen… een koppeling met een binnendraad.
            [internal] de poort heeft een binnendraad. Verwijder de koppeling en kies met Koppelingen voorstellen… een koppeling met een buitendraad.
            [stem] de poort is een steeknippel. Verwijder de koppeling. Een steeknippel gaat in een insteek voor een slang of in een slangverbinder.
            [push_in] de poort is een insteek voor de slang zelf. Verwijder de koppeling.
           *[barb] de poort is een slangpilaar voor de slang zelf. Verwijder de koppeling.
        }
        [round] { $end ->
            [stem] { $device } is in poort { $other_port } van { $other_device } gestoken, weg van de cilinder. Kies Omdraaien om het in poort { $actuator_port } van { $actuator } te steken.
           *[external] { $device } is in poort { $other_port } van { $other_device } geschroefd, weg van de cilinder. Kies Omdraaien om het in poort { $actuator_port } van { $actuator } te schroeven.
        }
        [back] { $end ->
            [stem] Poort { $port } van { $device } moet in een poort worden gestoken, maar zit aan poort { $other_port } van { $other_device }, weg van de cilinder. Kies Omdraaien om het in poort { $actuator_port } van { $actuator } te steken.
           *[external] Poort { $port } van { $device } moet in een poort worden geschroefd, maar zit aan poort { $other_port } van { $other_device }, weg van de cilinder. Kies Omdraaien om het in poort { $actuator_port } van { $actuator } te schroeven.
        }
        [kind] { $end ->
            [stem] { $other ->
                [barb] Poort { $port } van { $device } is een steeknippel, maar poort { $other_port } van { $other_device } is een slangpilaar. Ze passen niet op elkaar.
               *[internal] Poort { $port } van { $device } is een steeknippel, maar poort { $other_port } van { $other_device } heeft een binnendraad. Ze passen niet op elkaar.
            }
           *[external] { $other ->
                [barb] Poort { $port } van { $device } heeft een buitendraad, maar poort { $other_port } van { $other_device } is een slangpilaar. Ze passen niet op elkaar.
               *[push_in] Poort { $port } van { $device } heeft een buitendraad, maar poort { $other_port } van { $other_device } is een insteek voor een slang. Ze passen niet op elkaar.
            }
        }
        [size] { $end ->
            [stem] Poort { $port } van { $device } ({ DECIMAL($size) } mm) past niet in poort { $other_port } van { $other_device } ({ DECIMAL($other_size) } mm). De diameters verschillen.
           *[external] Poort { $port } van { $device } ({ $size }) past niet in poort { $other_port } van { $other_device } ({ $other_size }). De schroefdraad verschilt.
        }
        [tube] { $tube ->
            [none] Poort { $port } van { $device } gaat in een poort, maar er is een slang op getekend. Kies Inschroeven, of kies voor dat einde een koppeling die erop past.
           *[other] Poort { $port } van { $device } gaat in een poort, maar slang { $tube } is erop getekend. Kies Inschroeven, of kies voor dat einde een koppeling die erop past.
        }
       *[air] Poort { $port } van { $device } gaat in een poort, maar is nergens op aangesloten.
    }
    .title = Aansluitingen passen niet op elkaar
    .hint = Controleer de kolom Aansluiting bij Poorten van het artikel in Artikelen. Een buitendraad of een steeknippel gaat in de poort van een ander artikel. De andere aansluitingen zijn voor een slang of een koppeling.

rule-ew-fl-032 = { $part } ({ $uses }) telt als een onderdeel in de leiding, met een slang en een koppeling aan beide poorten. Wordt het in de cilinder geschroefd, kies dan in Artikelen Buitendraad voor die poort. Kies anders Binnendraad.
    .title = Smoorventiel in de leiding zonder soort aansluiting
    .hint = Bewerk het artikel en kies bij Poorten een waarde onder Aansluiting. De slangenlijst, de stuklijst en de koppelingen kloppen dan.

rule-ew-lay-001 = { $form ->
        [part] { $device } met artikel { $part } is niet geplaatst in de layout van { $location }. Plaats het in de paneellayout
        [loose] { $device } is niet geplaatst in de layout van { $location }. Plaats het daar. Staat het buiten de kast, geef het dan de juiste locatie, of geef de kast een eigen locatie, bij voorkeur onder { $location }
       *[device] { $device } is niet geplaatst in de layout van { $location }. Plaats het op een rail of op de montageplaat
    }.
    .title = Niet geplaatst apparaat
    .hint = Open de melding om naar het apparaat te gaan. Sleep het op de layoutpagina vanuit Ongeplaatste apparaten naar een rail of de montageplaat.

rule-ew-lay-003 = { $form ->
        [place] { $device } heeft een tweede plaatsing zonder artikel, maar het is al geplaatst. Verwijder een van de plaatsingen
       *[part] de plaatsing van { $device } gebruikt artikel { $part }, dat het apparaat niet meer heeft of dat al geplaatst is. Plaats het apparaat met een van zijn artikelen, of wijs het artikel opnieuw toe
    }.
    .title = Artikel niet op het apparaat
    .hint = Open de melding om naar de plaatsing te gaan. Verwijder die en plaats het apparaat opnieuw vanuit Ongeplaatste apparaten.

rule-ew-lay-004 = { $device } { $location ->
        [none] heeft geen locatie
       *[other] staat in { $location }
    } maar is geplaatst in de layout van { $space }. Verplaats het naar de layout van de juiste locatie, of corrigeer de locatie.
    .title = Locatie wijkt af
    .hint = Open de melding om naar het apparaat te gaan en controleer de Locatie in de eigenschappen.

rule-ew-lay-006 = { $form ->
        [placements] { $device } overlapt { $other }. Verplaats een van beide.
        [unknown_size] de maat van { $device } is niet bekend, en het vervangende blok overlapt { $other }. Vul een breedte en een hoogte in voor het artikel.
        [same] twee plaatsingen van { $device } overlappen. Verplaats een van beide.
        [limit] er overlappen nog meer apparaten op de montageplaat van { $enclosure }. Alleen de eerste { $listed } overlappingen staan vermeld.
        [duct] { $device } overlapt de kabelgoot bij { $duct }. Verplaats het apparaat of de kabelgoot.
        [door_reach] { $device } steekt { DECIMAL($take) } mm uit de montageplaat, maar de gesloten deur staat er { DECIMAL($room) } mm vanaf
        [door_meet] { $device } en { $other } in de deur raken elkaar als de deur dicht is. Ze hebben { DECIMAL($a) } mm en { DECIMAL($b) } mm nodig, maar er is { DECIMAL($room) } mm tussen montageplaat en deur.
       *[rail] de rail bij { $rail } overlapt de kabelgoot bij { $duct }. Verplaats de rail of de kabelgoot.
    }
    .title = Botsing
    .hint = Open de melding om naar de layout te gaan en sleep een van de objecten naar een vrije plek.

rule-ew-lay-010 = { $form ->
        [on_duct] { $device } is geplaatst op de kabelgoot bij { $duct }, waarop geen apparaten kunnen worden gemonteerd. Plaats het op een rail.
        [off_rail] { $device } is geplaatst op { DECIMAL($s) } mm op de rail bij { $rail }, buiten het bereik van { DECIMAL("0.0") } tot { DECIMAL($length) } mm. Verplaats het naar de rail.
        [rail_turn] { $device } is op de rail bij { $rail } gedraaid over een andere hoek dan 0° of 180°. Draai het terug.
        [off_axis] { $device } is naast de as van de rail bij { $rail } geplaatst. Verplaats het naar de rail.
        [profile] { $device } (artikel { $part }) past niet op de rail bij { $rail } ({ $profile }). Plaats het op een rail waar het op past.
        [surface_turn] { $device } is op de montageplaat gedraaid over een andere hoek dan een veelvoud van 90°. Draai het terug.
        [off_surface] { $device } ligt niet in het vlak van de montageplaat. Plaats het op de plaat.
        [surface] { $device } (artikel { $part }) kan niet rechtstreeks op de plaat worden gemonteerd. Plaats het op een rail.
        [cutout] { $device } (artikel { $part }) komt in een uitsparing van een deur of een wand. Plaats het op de pagina van de deur.
        [surface_face] { $device } (artikel { $part }) kan niet rechtstreeks op { $surface } worden gemonteerd. Plaats het op een rail.
        [overflow] { $device } beslaat { DECIMAL($from) } tot { DECIMAL($to) } mm op de rail bij { $rail }, buiten het bereik van { DECIMAL("0.0") } tot { DECIMAL($length) } mm. Maak het korter of verplaats het.
        [outside] { $device } ligt buiten het bruikbare vlak van de montageplaat. Verplaats het naar binnen.
        [outside_margin] { $device } ligt buiten { $surface } of binnen de randstrook van { DECIMAL($margin) } mm. Verplaats het naar binnen.
        [bracket_overlap] De eindsteun { $side ->
            [before] vóór
           *[after] na
        } { $device } overlapt { $other_kind ->
            [bracket] de eindsteun { $other_side ->
                [before] vóór
               *[after] na
            } { $other }
           *[placement] { $other }
        } op { $rail }. Verschuif { $device } langs { $rail } of naar een andere rail, en kies daarna Routeren.
        [bracket_outside] De eindsteun { $side ->
            [before] vóór
           *[after] na
        } { $device } steekt { DECIMAL($by) } mm voorbij { $edge ->
            [start] het begin
           *[end] het einde
        } van { $rail }. Verschuif { $device } langs { $rail } of naar een andere rail, en kies daarna Routeren.
        [path] het pad van de { $carrier ->
            [rail] rail bij { $at } is niet één horizontale of verticale lijn
            [duct] kabelgoot bij { $at } is geen lijn van horizontale en verticale stukken
           *[other] drager bij { $at } is geen lijn van horizontale en verticale stukken
        }. Pas het pad aan.
        [carrier_outside] de { $carrier ->
            [rail] rail
            [duct] kabelgoot
           *[other] drager
        } bij { $at } ligt buiten het bruikbare vlak van de montageplaat. Verplaats die naar binnen.
        [spaces] { $location } heeft een tweede layoutruimte, maar een locatie kan er maar één hebben. Verwijder deze.
        [enclosures] de layout van { $location } heeft een tweede kast, { $enclosure }, maar een layoutruimte kan er maar één hebben. Verwijder deze.
       *[plates] de kast { $enclosure } heeft een tweede montageplaat, maar een kast kan er maar één hebben. Verwijder deze.
    }
    .title = Drager past niet
    .hint = Plaats het apparaat op een drager waar het op past, binnen de drager en het bruikbare vlak van de plaat.

rule-ew-lay-016 = { $form ->
        [order] de onderliggende apparaten van { $assembly } op de rail bij { $rail } staan niet op volgorde. { $early } hoort vóór { $late }. Plaats eerst het bovenliggende apparaat, dan de onderliggende apparaten in volgorde van positie
       *[between] { $other } staat tussen onderliggende apparaten van { $assembly } op de rail bij { $rail }. Houd de onderliggende apparaten bij elkaar
    }.
    .title = Montagevolgorde
    .hint = Open de melding om naar de rail te gaan en sleep de onderliggende apparaten achter het bovenliggende apparaat, in de volgorde van hun posities.
rule-ew-lay-012 = { $form ->
        [close] { $hole } ligt { DECIMAL($gap) } mm van { $other } op { $surface }. Houd minstens { DECIMAL($web) } mm tussen gaten. Dit minimum staat in Projecteigenschappen ▸ Werkplaats ▸ Ruimte tussen gaten
        [edge] { $hole } ligt { DECIMAL($distance) } mm van de rand van { $surface }, binnen de randstrook van { DECIMAL($margin) } mm en de ruimte van { DECIMAL($web) } mm. Schuif het naar binnen
       *[off] { $hole } ligt buiten { $surface }. Schuif het op de plaat
    }.
    .title = Gaten te dicht bij elkaar
    .hint = Verschuif een gat, of houd de ruimte tussen gaten aan die de werkplaats nodig heeft.
rule-ew-lay-017 = { $form ->
        [part] Artikel { $part } van { $devices } gaat in een uitsparing of wordt vastgeschroefd, maar heeft geen gaten. Ze ontbreken in de gatentabel en op de tekeningen van { $surface }. Vul de gaten van het artikel in bij Artikelen (In de kast)
        [lost] { $device }: { $n ->
            [one] een verplaatst of weggelaten gat zit
           *[other] { $n } verplaatste of weggelaten gaten zitten
        } niet meer in artikel { $part }, dus de keuze heeft geen effect. Verwijder de keuze en kies opnieuw
       *[device] { $device } heeft geen artikel, dus de gaten op { $surface } zijn niet bekend. Kies een artikel
    }.
    .title = Gaten niet bekend
    .hint = Vul de gaten van het artikel in bij Artikelen (In de kast), of kies een artikel voor het apparaat.
rule-ew-lay-018 = { $form ->
        [no_diameter] de wartel van { $cable } is niet bekend omdat het kabelartikel geen buitendiameter heeft. Vul de diameter in, of kies de wartel in de eigenschappen van de kabel.
        [none_seals] geen wartel uit de werkplaatsvoorraad past op { $cable }, met een diameter van { DECIMAL($od) } mm. Voeg er een toe aan de voorraad, of kies de wartel in de eigenschappen van de kabel.
        [misfit] de wartel { $gland } die voor { $cable } gekozen is, klemt { DECIMAL($min) } tot { DECIMAL($max) } mm, maar de kabel is { DECIMAL($od) } mm dik. Kies een andere wartel in de eigenschappen van de kabel.
        [differs] het wartelgat van { $cable } in { $surface } is { $hole }, maar de wartel is nu { $gland }
        [no_cable] gat { $hole } in { $surface } is gemaakt voor een kabel die niet meer bestaat. Verwijder het gat, of behoud het als gewoon gat.
        [inside] wartelgat { $hole } van { $cable } in { $surface } is voor een kabel die de kast niet meer verlaat. Verwijder het gat, of behoud het als gewoon gat.
       *[unplaced] de kabelwartel van { $cable } in { $cabinet } is niet geplaatst. Plaats hem in de onderkant, de bovenkant of een zijwand van die kast. Komt de kabel die kast niet binnen, geef de kast dan een eigen locatie, bij voorkeur onder { $cabinet }.
    }
    .title = Kabelwartel
    .hint = Plaats de wartel van elke kabel waar de kabel de kast binnenkomt, en maak het gat op de maat van de wartel.

rule-ew-lay-007 = { $device } heeft { DECIMAL($need) } mm vrije ruimte nodig { $side ->
        [above] erboven
        [below] eronder
        [left] links ervan
       *[right] rechts ervan
    }, maar { $other } staat er { DECIMAL($at) } mm vanaf, { DECIMAL($short) } mm te dichtbij
    .title = Vrije ruimte geschonden
    .hint = Verplaats het apparaat, of verplaats de objecten die er te dichtbij staan. De vrije ruimte is ingesteld in het artikel.

rule-ew-lay-008 = { $duct } ({ DECIMAL($size) }) heeft op het volste punt een vulgraad van { $fill }, boven het maximum van { $limit }. Kies een bredere kabelgoot of voeg er een toe.
    .title = Vulgraad van de kabelgoot boven het maximum
    .hint = Kies een bredere kabelgoot, voeg er een tweede naast toe, of verhoog de maximale vulgraad in Projecteigenschappen ▸ Werkplaats.

rule-ew-lay-011 = { $form ->
        [moved] { $count ->
            [one] De route van 1 draad bij { $at } klopt niet meer omdat het apparaat is verplaatst. Gebruik Routeren om de draad opnieuw te leggen.
           *[other] De routes van { $count } draden bij { $at } kloppen niet meer omdat het apparaat is verplaatst. Gebruik Routeren om de draden opnieuw te leggen.
        }
        [unplaced] { $count ->
            [one] De route van 1 draad bij { $at } klopt niet meer omdat het apparaat niet meer is geplaatst. Gebruik Routeren om de draad opnieuw te leggen.
           *[other] De routes van { $count } draden bij { $at } kloppen niet meer omdat het apparaat niet meer is geplaatst. Gebruik Routeren om de draden opnieuw te leggen.
        }
        [duct] { $count ->
            [one] De route van 1 draad door { $at } klopt niet meer omdat de kabelgoot is gewijzigd. Gebruik Routeren om de draad opnieuw te leggen.
           *[other] De routes van { $count } draden door { $at } kloppen niet meer omdat de kabelgoot is gewijzigd. Gebruik Routeren om de draden opnieuw te leggen.
        }
        [gone] { $count ->
            [one] De route van 1 draad klopt niet meer omdat een kabelgoot is verwijderd. Gebruik Routeren om de draad opnieuw te leggen.
           *[other] De routes van { $count } draden kloppen niet meer omdat een kabelgoot is verwijderd. Gebruik Routeren om de draden opnieuw te leggen.
        }
        [pin] { $count ->
            [one] De route van 1 draad bij { $at } klopt niet meer omdat het artikel of de tekening is gewijzigd en de aansluiting is verplaatst. Gebruik Routeren om de draad opnieuw te leggen.
           *[other] De routes van { $count } draden bij { $at } kloppen niet meer omdat het artikel of de tekening is gewijzigd en de aansluiting is verplaatst. Gebruik Routeren om de draden opnieuw te leggen.
        }
        [front] { $count ->
            [one] De route van 1 draad loopt over de voorkant van { $at }, maar er is een andere route door de kabelgoten. Gebruik Routeren om de draad opnieuw te leggen.
           *[other] De routes van { $count } draden lopen over de voorkant van { $at }, maar er zijn andere routes door de kabelgoten. Gebruik Routeren om de draden opnieuw te leggen.
        }
        [door] { $count ->
            [one] De route van 1 draad door { $at } naar { $door } klopt niet meer omdat de kabelgoot of de deur is gewijzigd. Gebruik Routeren om de draad opnieuw te leggen.
           *[other] De routes van { $count } draden door { $at } naar { $door } kloppen niet meer omdat de kabelgoot of de deur is gewijzigd. Gebruik Routeren om de draden opnieuw te leggen.
        }
        [end_to] De route van { $at } klopt niet meer omdat het einde is verplaatst naar { $to }. Gebruik Routeren om de draad opnieuw te leggen.
        [end_from] De route van { $at } klopt niet meer omdat het einde niet meer op { $from } zit. Gebruik Routeren om de draad opnieuw te leggen.
        [end_changed] De route van { $at } klopt niet meer omdat het einde is gewijzigd. Gebruik Routeren om de draad opnieuw te leggen.
       *[end] De route van { $at } klopt niet meer omdat het einde is verplaatst van { $from } naar { $to }. Gebruik Routeren om de draad opnieuw te leggen.
    }
    .title = Verouderde draadroute
    .hint = Gebruik Routeren op de paneelpagina van de kast. De draden worden opnieuw gelegd en de lengtes worden bijgewerkt.

rule-ew-num-001 = { $frozen } is een vastgezet kenmerk en wordt niet hernummerd. Volgens het nummeringsschema zou het { $derived } zijn.
    .title = Kenmerk wijkt af van het nummeringsschema
    .hint = Er is geen actie nodig als het kenmerk zo bedoeld is. Maak het kenmerk los om dat van het schema te gebruiken.

rule-ew-plc-001 = { $form ->
        [alignment] { $channel }: het adres { $address } begint niet op een veelvoud van { $align } bytes, wat de woorduitlijning van het profiel is
       *[overlap] adressen overlappen in configuratieproject { $cfg }: { $channels }{ $more ->
            [none] {""}
           *[other] , en nog { $more } kanalen
        }. Wijzig de adressen zodat ze niet overlappen.
    }
    .title = Adresoverlap
    .hint = Wijzig de adressen van de kanalen zodat ze niet overlappen, of gebruik automatische adressen.

rule-ew-plc-002 = { $channel }: het adres { $address } ligt buiten het I/O-bereik van { $module } ({ $range ->
        [none] geen byte van gebied { $area }
       *[bytes] bytes { $first } tot en met { $last } van gebied { $area }
    })
    .title = Adres buiten de module
    .hint = Vul een adres binnen het bereik van de module in, of corrigeer het startadres van de module.

rule-ew-plc-003 = { $subject }: { $what ->
        [input] de start van de ingangen
        [output] de start van de uitgangen
       *[address] het handmatige adres
    } gebruikt bit { $bit }, maar een eenheid heeft maar { $width } bits
    .title = Bitindex buiten bereik
    .hint = Kies een bit binnen de breedte van een eenheid.

rule-ew-plc-007 = het symbool { $symbol } wordt gebruikt door { $count } kanalen van configuratieproject { $cfg }: { $channels }. Geef elk kanaal een eigen symbool.
    .title = Dubbel symbool
    .hint = Open de melding om naar de kanalen te gaan. Wijzig het symbool van alle op één na.

rule-ew-plc-008 = { $channel } is in gebruik maar heeft geen adres: { $reason ->
        [station] de module hoort niet bij een PLC-station. Plaats eerst een CPU of koppel de module aan een station
        [excluded] het is uitgesloten van adressering. Vul een adres in
       *[other] er kan geen adres voor worden berekend. Controleer het startadres van de module en de PLC-sectie van het artikel
    }.
    .title = Gebruikt kanaal zonder adres
    .hint = Geef het kanaal een adres, of markeer het als ongebruikt.

rule-ew-plc-012 = { $form ->
        [manual] { $channel }: het handmatige adres { $address } wijkt af van het berekende adres { $derived }. Zet het adres op automatisch, of behoud het handmatige adres
       *[binding] { $channel } ({ $address }) stuurt magneetspoel { $solenoid } van { $valve } aan, maar de positietoewijzing van artikel { $part } wijst die toe aan { $expected } ({ $expected_address }). Koppel de magneetspoel aan dat kanaal, of corrigeer de PLC-sectie van het artikel
    }.
    .title = Koppeling wijkt af van de positietoewijzing
    .hint = Open de melding om naar het kanaal te gaan. De positietoewijzing staat in de PLC-sectie van het artikel.

rule-ew-plc-015 = { $subject }: { $what ->
        [input] de start van de ingangen
        [output] de start van de uitgangen
       *[address] het kanaaladres
    } is TBD. Vul het in vóór de vrijgave.
    .title = Tbd-adres
    .hint = Open de melding om naar de plek te gaan waar u het adres invult.

rule-ew-plc-004 = { $form ->
        [input] { $channel }: het { $kind }-kanaal leest de spoel van { $target }, maar een ingang hoort een sensor te lezen. Controleer de bedrading of de kanaalsoort
       *[output] { $channel }: het { $kind }-kanaal stuurt het contact van { $target } aan, maar een uitgang hoort een actuator aan te sturen. Controleer de bedrading of de kanaalsoort
    }.
    .title = Kanaalsoort past niet
    .hint = Verbind het kanaal met een draad naar een functie van dezelfde soort, of wijzig de kanaalsoort.

rule-ew-plc-005 = { $channel }: het symbool { $symbol } is geen IEC 61131-3-identifier, wat configuratieproject { $cfg } vereist. Gebruik letters, cijfers en enkele underscores.
    .title = Ongeldig symbool
    .hint = Open de melding om naar het kanaal te gaan. Een symbool begint niet met een cijfer.

rule-ew-plc-009 = { $channel } heeft { $what ->
        [both] een handmatig adres en een symbool
        [address] een handmatig adres
       *[symbol] een symbool
    } maar geen verbinding. Verbind het, of markeer het als reserve of gereserveerd.
    .title = Kanaal zonder verbinding
    .hint = Open de melding om naar het kanaal te gaan. Teken er een draad naartoe, of zet het in de eigenschappen op reserve of gereserveerd.

rule-ew-plc-010 = { $channel }: het gegevenstype { $data_type } ({ $bits } bit) past niet bij het { $kind }-kanaal van { $width } bit. Kies een gegevenstype met dezelfde breedte als het kanaal.
    .title = Breedte van het gegevenstype past niet
    .hint = Open de melding om naar het kanaal te gaan en wijzig het gegevenstype in de eigenschappen.

rule-ew-plc-011 = { $form ->
        [occupied] { $module } en { $other } zitten in hetzelfde slot { $slot } van { $station }. Verplaats een van beide naar een vrij slot
        [slot] { $module } zit in slot { $slot } van { $station }, maar artikel { $part } staat slots { $allowed } toe. Verplaats het naar een toegestaan slot
        [max_modules] { $station } heeft { $have } modules, maar het artikel staat er maximaal { $limit } toe. Verwijder modules
        [input] { $station } heeft { $have } ingangsbytes, maar het artikel staat er maximaal { $limit } toe. Verwijder modules
       *[output] { $station } heeft { $have } uitgangsbytes, maar het artikel staat er maximaal { $limit } toe. Verwijder modules
    }.
    .title = Slotregels
    .hint = Open de melding om naar het station te gaan. Het rek toont elk slot, zodat u daar modules kunt verplaatsen of verwijderen.

rule-ew-plc-013 = { $form ->
        [fe] { $cp_shared ->
            [yes] { $cp_tag } aansluiting { $cp_pin } ({ $cp_nth }e)
           *[no] { $cp }
        } is de FE-aansluiting van een PLC-kaart en wordt gevoed uit de PE-potentiaal { $potential }. Sluit die aan op functionele aarde, of declareer een FE–PE-verbinding
        [unconnected] { $cp }, de { $role }-aansluiting van de { $group ->
            [electronics] elektronica-
            [load] belasting
           *[other] {""}
        }voedingsgroep, is niet aangesloten. Sluit de voeding van de kaart aan
       *[wrong] { $cp }, de { $role }-aansluiting van de { $group ->
            [electronics] elektronica-
            [load] belasting
           *[other] {""}
        }voedingsgroep, wordt gevoed uit een potentiaal van type { $type }. Voed die uit { $role }
    }.
    .title = Kaartvoeding onjuist
    .hint = Sluit elke voedingsaansluiting van de kaart aan op een potentiaal van het juiste type, en de FE-aansluiting op functionele aarde.

rule-ew-plc-014 = { $subject }: { $form ->
        [channel] de uitgang
        [group] de belastingvoedingsgroep
       *[module] de module
    } voert { $load } mA, meer dan de nominale waarde van { $limit } mA. Verdeel de belastingen of gebruik een sterkere uitgang.
    .title = Uitgangsbelasting boven de nominale waarde
    .hint = Verdeel de belastingen over meer uitgangen, of gebruik een sterkere uitgang of module.

rule-ew-plc-017 = { $device } staat als module in de PLC, maar artikel { $part } is geen PLC-module. Haal het uit het rek.
    .title = Geen PLC-module
    .hint = Wilt u een busapparaat in de PLC houden, voeg het dan vanuit het menu van het apparaat als eigen station toe.

rule-ew-plc-018 = { $device } is getekend, maar de kanalen zijn niet aan de aansluitingen gekoppeld. De adressen staan niet bij de aansluitingen, en aangesloten apparaten zijn niet aan een kanaal gekoppeld. Koppel de kanalen.
    .title = Module getekend met ongekoppelde kanalen
    .hint = Koppel de kanalen met de snelle oplossing aan de aansluitingen.

rule-ew-saf-001 = { $form ->
        [missing] { $module } is een F-module zonder F-doeladres. Vul het adres in
        [range] { $module }: het F-doeladres { $address } ligt buiten het bereik { $min }..{ $max } van de apparaatbeschrijving. Vul een adres binnen dat bereik in
       *[duplicate] het F-doeladres { $address } wordt gebruikt door { $modules }. Geef elke F-module een eigen adres
    }.
    .title = F-adres
    .hint = Open de melding om naar de module te gaan en vul het F-doeladres in de eigenschappen in.

rule-ew-saf-002 = { $form ->
        [incomplete] { $channel } is een 1oo2-kanaal dat niet wederzijds is gekoppeld. Koppel het aan het andere kanaal van de sensor
       *[devices] het 1oo2-paar { $channel } en { $other } leest twee apparaten, { $first } en { $second }. Sluit beide kanalen met draden aan op dezelfde tweekanaalssensor
    }.
    .title = 1oo2-paar
    .hint = Open de melding om naar de kanalen van het paar te gaan.

rule-ew-saf-003 = { $channel }: de sensor { $sensor } wordt niet gevoed uit de testpulsaansluiting van de module. Sluit de voeding van de sensor met een draad op die aansluiting aan.
    .title = Testpuls
    .hint = Open de melding om naar het kanaal te gaan en teken de voeding van de sensor vanaf de testpulsaansluiting van de module.

rule-ew-prc-001 = { $form ->
        [scheme] { $device }: het proceskenmerk { $tag } past niet in het schema { $scheme } van het project. Corrigeer het kenmerk
       *[duplicate] het proceskenmerk { $tag } staat op { $devices }. Houd het op één veldapparaat en volg het vanaf de andere
    }.
    .title = Schema van proceskenmerken
    .hint = Geef elk veldapparaat een eigen proceskenmerk in het schema van het project.

rule-ew-bus-001 = { $form ->
        [duplicate] { $named ->
            [none] { $untagged } poorten zonder kenmerk
           *[some] { $others ->
                [none] { $ports }
                [one] { $ports } en een poort zonder kenmerk
               *[other] { $ports } en { $untagged } poorten zonder kenmerk
            }
        }: stationsadres { $address } komt meer dan eens voor in logisch net { $net }. Geef elke poort een eigen adres
       *[tbd] { $end ->
            [connector] een connector
            [device] een apparaat:{ $port }
           *[named] { $port }
        }: het stationsadres is TBD. Vul het in vóór de vrijgave
    }.
    .title = Busadres ontbreekt of dubbel
    .hint = Vul vóór de vrijgave een stationsadres in dat uniek is in het logische net.

rule-ew-bus-004 = { $form ->
        [external] extern einde { $port } ({ $partner })
       *[other] { $end ->
            [ip] einde { $port }
            [connector] een connector
            [device] een apparaat:{ $port }
            [segment] een segmenteinde
           *[named] { $port }
        }
    }: { $form ->
        [external] de afsluiting aan het externe einde is onbekend. Controleer of de partner het segment afsluit
        [missing] er is geen afsluitend element aan dit segmenteinde. Sluit het segment hier af
        [end] de afsluiting staat uit aan het segmenteinde. Zet de afsluiting aan
        [middle] de afsluiting staat aan binnen het segment. Zet de afsluiting uit
       *[unknown] de afsluitstand komt uit een nieuwer formaat. Controleer die
    }.
    .title = Afsluiting
    .hint = Zet de afsluiting aan op beide segmenteinden en uit overal daartussen.

rule-ew-bus-002 = { $port }: het stationsadres { $address } ligt buiten { $min }..{ $max }. Vul een adres binnen het bereik in.
    .title = Adres buiten het bereik
    .hint = Open de melding om naar de poort te gaan. De bus en het artikel van de poort bepalen het bereik.

rule-ew-bus-003 = { $form ->
        [name] { $port }: de apparaatnaam { $name } is niet DNS-compatibel. Gebruik kleine letters, cijfers, koppeltekens en punten
        [subnet] { $port }: het IP-adres { $ip } ligt buiten het subnet van de master, { $master_ip } met masker { $mask }. Vul een adres in dat subnet in
        [duplicate_name] de apparaatnaam “{ $value }” wordt gebruikt door { $ports } in logisch net { $net }. Geef elke poort een eigen naam
       *[duplicate_ip] het IP-adres “{ $value }” wordt gebruikt door { $ports } in logisch net { $net }. Geef elke poort een eigen adres
    }.
    .title = PROFINET-naam of IP
    .hint = Open de melding om naar de poort te gaan en wijzig de apparaatnaam of het IP-adres in de eigenschappen.

rule-ew-bus-005 = { $port } ondersteunt { $rate } bit/s niet, de snelheid van logisch net { $net }. Kies een snelheid die elk station ondersteunt.
    .title = Snelheid niet ondersteund
    .hint = Open de melding om naar de poort te gaan. Wijzig de Snelheid van het logische net, of gebruik een artikel dat de snelheid ondersteunt.

rule-ew-bus-006 = het segment vanaf { $segment } { $form ->
        [stations] heeft { $count } stations, meer dan de { $limit } die in een PROFIBUS-segment zijn toegestaan. Splits het met een repeater
        [length] is { $metres } m lang, meer dan de { $limit } m die PROFIBUS bij { $rate } bit/s toestaat. Maak het korter of verlaag de snelheid
       *[stub] heeft een aftakking, maar PROFIBUS staat boven 1,5 Mbit/s geen aftakkingen toe. Voer de lijn door elk station
    }.
    .title = Segmentgrenzen
    .hint = Houd elk segment binnen het aantal stations, de lengte en de topologie die zijn snelheid toestaat.

rule-ew-bus-007 = logisch net { $net } heeft geen master. Kies een poort als master, of de externe partner die master is.
    .title = Geen master
    .hint = Kies de master van het logische net. Dat is een poort in het project of de externe partner.

rule-ew-bus-009 = { $form ->
        [cable] { $port } is verbonden met { $cable }, dat geen kabel voor deze bus is. Gebruik een buskabel.
       *[connector] { $port } ({ $connector }) is gekoppeld aan { $other } ({ $other_connector }), maar de connectortypen verschillen
    }
    .title = Verkeerde buskabel
    .hint = Verbind buspoorten met een kabel voor hun bus, en koppel connectoren van hetzelfde type.

rule-ew-bus-010 = de poorten die met { $port } verbonden zijn, horen bij verschillende logische netten: { $nets }. Zet elke poort van het segment in één logisch net.
    .title = Netten verschillen
    .hint = Open de melding om naar de poort te gaan en kies het logische net in de eigenschappen.

rule-ew-bus-011 = { $form ->
        [lacks] op het eigen bussymbool van { $part } ontbreekt { $missing } van de netwerkpoorten. Teken wat ontbreekt, of gebruik weer het standaardsymbool
        [extra] op het eigen bussymbool van { $part } staat { $extra }, dat de netwerkpoorten niet meer hebben. Verwijder het, of gebruik weer het standaardsymbool
       *[both] op het eigen bussymbool van { $part } ontbreekt { $missing } en staat { $extra }, dat de netwerkpoorten niet meer hebben. Corrigeer het symbool, of gebruik weer het standaardsymbool
    }.
    .title = Eigen bussymbool komt niet overeen met de poorten
    .hint = Open de melding om naar het artikel te gaan, of gebruik de snelle oplossing Het bussymbool openen.

rule-ew-iol-001 = { $form ->
        [mode] { $channel } staat in modus { $mode ->
            [deactivated] uitgeschakeld
           *[other] { $mode }
        }, maar het IO-Link-apparaat { $device } is aangesloten. Zet de poort op IO-Link
       *[class] { $channel } is een poort van klasse { $port_class }, maar { $device } heeft klasse { $device_class } nodig. Sluit het aan op een poort van klasse B
    }.
    .title = Klasse van de IO-Link-poort
    .hint = Sluit elk IO-Link-apparaat aan op een poort van zijn klasse, in IO-Link-modus.

rule-ew-iol-002 = { $channel }: { $form ->
        [window] de { $have } { $dir ->
            [input] ingangs
           *[output] uitgangs
        }bits van het apparaat zijn meer dan het poortvenster van { $room } bits. Gebruik een master met een groter venster
       *[cable] de kabel { $cable } is { $metres } m lang, meer dan de { $max } m die een IO-Link-poort toestaat. Maak de kabel korter
    }.
    .title = IO-Link-grenzen
    .hint = Houd elk IO-Link-apparaat binnen het venster en de kabellengte van zijn poort.

rule-ew-pot-001 = { $form ->
        [flow] { $device } verbindt { DECIMAL($from) } met { DECIMAL($to) }, maar een contact of een zekering kan de potentiaal niet veranderen. Corrigeer de kant die niet klopt, of zet er een voeding of een transformator tussen.
       *[attrs] { $conflicts }{ $more ->
            [none] {""}
           *[other] {" "}Nog { $more } aansluitpunten zijn op dezelfde manier bedraad.
        }
    }
    .title = Type- of spanningsconflict
    .hint = Verwijder de draad die twee verschillende potentialen verbindt, of corrigeer de definitie van een van beide. Is een 0 V met aarde verbonden, maar niet met een draad die rechtstreeks naar een aardpunt loopt, leg de verbinding dan vast met Tekenen ▸ Verbinden ▸ Potentiaalverbinding.

pot-conflict-type = { $p0 } ({ $p1 }) is verbonden met { $p2 } ({ $p3 }){ $p4 }, maar dit zijn verschillende potentialen. Heeft een van beide het verkeerde type, corrigeer dan het type. Verplaats of verwijder anders de draad.
pot-conflict-voltage = { $p0 } ({ DECIMAL($p1) }) is verbonden met { $p2 } ({ DECIMAL($p3) }){ $p4 }, maar één geleider kan geen twee spanningen voeren. Is een van de spanningen verkeerd, corrigeer die dan. Verplaats of verwijder anders de draad.
pot-conflict-voltage-more = Ook { $p0 } ({ DECIMAL($p1) }) is verbonden met { $p2 } ({ DECIMAL($p3) }).
pot-conflict-environment = { $p0 } ({ $p1 }) is verbonden met { $p2 } ({ $p3 }){ $p4 }, maar één geleider kan niet allebei zijn. Is een van de instellingen verkeerd, corrigeer die dan. Verplaats of verwijder anders de draad.
pot-conflict-class = { $p0 } ({ $p1 }) is verbonden met { $p2 } ({ $p3 }){ $p4 }, maar één geleider kan niet in twee stroomkringklassen zitten. Is een van de klassen verkeerd, corrigeer die dan. Verplaats of verwijder anders de draad.
pot-conflict-role = { $p0 } ({ $p1 }) is verbonden met { $p2 } ({ $p3 }){ $p4 }, maar dit zijn verschillende potentialen. Zit de aansluiting op de verkeerde geleider, verplaats dan de draad. Heeft { $p2 } het verkeerde type, corrigeer dan het type.
pot-conflict-roles = { $p0 } ({ $p1 }) is verbonden met { $p2 } ({ $p3 }){ $p4 }, maar dit zijn verschillende potentialen. Een van beide aansluitingen zit op de verkeerde geleider. Verplaats die draad naar de juiste geleider, of verwijder hem.
pot-conflict-earth = { $p0 } (0 V) is verbonden met de beschermingsaarde { $p2 }{ $p4 }, maar niet met een draad die rechtstreeks van de 0 V naar een aardpunt loopt. Selecteer de draad die ze verbindt en kies Tekenen ▸ Verbinden ▸ Potentiaalverbinding, of verwijder die draad.
pot-conflict-on-page = {" "}op pagina { $p0 }

rule-ew-pot-002 = { $form ->
        [selv] { $potential } is een SELV-stroomkring, maar de 0 V ervan is met de beschermingsaarde verbonden{ $bonds ->
            [one] {""}
           *[some] {" "}op { $count } plaatsen
        }. Een SELV-stroomkring mag niet worden geaard. Verwijder de verbinding, of wijzig de stroomkring in PELV.
       *[pelv] { $potential } is een PELV-stroomkring{ $bonds ->
            [none] , maar de 0 V ervan is niet met de beschermingsaarde verbonden. Teken één draad van de 0 V naar een symbool beschermingsaarde (PE) of naar de PE-rail. Hoort de stroomkring niet geaard te zijn, wijzig hem dan in SELV.
            [functional] , maar de 0 V ervan is alleen met functionele aarde (FE) verbonden, en dat is geen beschermende verbinding. Teken de draad van de 0 V in plaats daarvan naar een symbool beschermingsaarde (PE) of naar de PE-rail.
            [joined] , maar de 0 V ervan is zonder vastgelegde verbinding met de beschermingsaarde verbonden. Selecteer de draad naar aarde en kies Tekenen ▸ Verbinden ▸ Potentiaalverbinding.
           *[some] {" "}waarvan de 0 V op { $count } plaatsen met de beschermingsaarde verbonden is. Een PELV-stroomkring mag maar op één punt worden geaard. Behoud één verbinding met aarde en verwijder de andere.
        }
    }
    .title = 0 V–PE-verbinding bij PELV of SELV
    .hint = Verbind de 0 V van een PELV-stroomkring op precies één punt met de beschermingsaarde, met een draad van de 0 V naar een aardpunt. Verbind de 0 V van een SELV-stroomkring niet met aarde.

rule-ew-pot-003 = { $cp_shared ->
        [yes] { $cp_tag } aansluiting { $cp_pin } ({ $cp_nth }e)
       *[no] { $cp }
    } is een aansluiting voor functionele aarde (FE) en is aangesloten op de beschermingsaarde { $potential }. Sluit die aan op functionele aarde. Moet die met de beschermingsaarde verbonden zijn, selecteer dan de draad en kies Tekenen ▸ Verbinden ▸ Potentiaalverbinding (FE–PE).
    .title = FE-aansluiting op PE
    .hint = Open de melding om naar de pagina met de geselecteerde aansluiting te gaan.

rule-ew-mfg-004 = De merker van { $wire } op { $at } past niet op het merkerartikel. { $text } heeft { $form ->
        [chars] { $needs } tekens nodig, maar een regel heeft er { $limit }
       *[lines] { $needs } regels nodig, maar het artikel heeft er { $limit }
    }.
    .title = Merkertekst past niet
    .hint = Kies een merkerartikel uit de voorraad met langere of meer regels, stel de merker van het einde handmatig in, of merk de draad met het draadnummer.

rule-ew-mfg-024 = { $labels }{ $more ->
        [0] {""}
       *[other] {" "}en nog { $more }
    } { $count ->
        [one] past
       *[other] passen
    } niet op { $part }, met plaats voor { $form ->
        [chars] { $lines ->
            [0] een regel van
            [one] 1 regel van
           *[other] { $lines } regels van
        } { $chars ->
            [one] 1 teken
           *[other] { $chars } tekens
        }: { $count ->
            [one] nodig zijn er { $needs }
           *[other] de langste heeft er { $needs } nodig
        }
       *[lines] { $lines ->
            [one] 1 regel
           *[other] { $lines } regels
        }: nodig zijn er { $needs }
    }{ $own ->
        [strips] . De voorraad heeft geen merker voor klemmenstroken, dus wordt de klemmerker gebruikt.
        [plates] . De voorraad heeft geen merker voor frontplaatjes, dus wordt de apparaatmerker gebruikt.
       *[yes] {""}
    }
    .title = Labels passen niet
    .hint = Zet in de werkplaatsvoorraad een merker vooraan waar deze teksten op passen. Maak die in Artikelen als een artikel van soort Merker, met wat de merker merkt, het aantal regels en de tekens per regel. Klemmenstroken en frontplaatjes kunnen een eigen merker hebben.

rule-ew-mfg-001 = { $count ->
        [one] 1 draad van { $cabinet } heeft geen lengte. Gebruik Routeren, of vul de lengte in
       *[other] { $count } draden van { $cabinet } hebben geen lengte. Gebruik Routeren, of vul de lengtes in
    }.
    .title = Draden zonder lengte
    .hint = Gebruik Routeren op de paneelpagina van de kast, of vul de lengte van de draad in de tabel Verbindingen in.

rule-ew-mfg-008 = Het einde van { $wire } op { $at } kan niet worden gemaakt: { $reason ->
       *[fine_into_idc] een fijndradige draad kan niet in een snijklem worden gebruikt
    }
    .title = Einde kan niet worden gemaakt
    .hint = Kies een massief of meerdradig draadartikel voor de draad, of sluit de draad aan op een klem die geschikt is voor fijndradige draad.

rule-ew-mfg-009 = Het handmatig ingestelde einde van { $wire } op { $at } past niet: { $form ->
        [size] een adereindhuls voor { $range } mm² op een draad van { $csa }
        [twin] een twin-adereindhuls zonder tweede draad
       *[colour] een adereindhuls in de kleur { $colour }, maar die uit de voorraad is { $stock }
    }
    .title = Handmatig ingesteld einde past niet
    .hint = Gebruik Terugzetten op de standaardwaarde, kies een artikel voor de doorsnede van de draad, of gebruik ook voor de andere draad op de klem een twin-adereindhuls.

rule-ew-mfg-020 = { $strip } heeft geen eindplaat na de laatste klem { $terminal }
    .title = Klemmenstrook zonder eindplaat
    .hint = Voeg in de klemmenstrookeditor een eindplaat toe na de laatste klem, met Toebehoren toevoegen en de soort Eindplaat. Vul de eindplaat in bij Toebehoren in het artikel van de klem om elke klemmenstrook er een te geven.

rule-ew-mfg-021 = De brug { $bridge } van { $strip } (klemmen { $over ->
        [yes] { $head } en { $last }, over { $passed }
       *[no] { $first } t/m { $last }
    }) heeft geen artikel
    .title = Brug zonder artikel
    .hint = Kies een artikel in de cel Brugartikel van de klemmenstrookeditor. Het staat dan in de stuklijst en de montagelijst.

rule-ew-mfg-022 = Draad { $wire } wordt geknipt van { $part }, waarvan { $form ->
        [size] de doorsnede niet overeenkomt met de { DECIMAL($csa) } van de draad
        [colour] de kleur niet overeenkomt met het { $colour } van de draad
       *[both] doorsnede en kleur niet overeenkomen met de { DECIMAL($csa) } { $colour } van de draad
    }
    .title = Draadartikel past niet bij de draad
    .hint = Kies een artikel met de doorsnede en kleur van de draad, of laat het artikel leeg om het eerste uit de werkplaatsvoorraad te gebruiken.

rule-ew-mfg-023 = De werkplaatsvoorraad heeft geen draad van { DECIMAL($kinds) }{ $more ->
        [none] {""}
       *[other] {" "}en nog { $more }
    }, dus in de draadlijst, de afkortlijst en de bestellijst staat geen artikel voor { $count ->
        [one] 1 draad
       *[many] { $n } draden
    }.
    .title = Geen draadartikel voor een draad
    .hint = Als Algemene voorraad toevoegen hier wordt aangeboden, bevat die een draad voor een van deze doorsneden en kleuren. Voeg voor de andere een draadartikel aan de voorraad toe onder Voorraad bewerken…, of kies een artikel in de Eigenschappen van de draad.

rule-ew-pot-004 = Draad { $wire } is groen-geel maar voert { $potential }{ $typed ->
        [yes] {" "}({ $type })
       *[no] {""}
    }. Groen-geel is alleen voor PE en PEN. Is de kleur handmatig op de draad ingesteld, wis die daar dan. Kies anders een andere kleur in de Eigenschappen van de draad.
    .title = GNYE op een potentiaal die geen PE is
    .hint = Open de melding om naar de draad te gaan. De Kleur staat in de eigenschappen.

rule-ew-pot-005 = Draad { $wire } is blauw maar voert { $potential }{ $type ->
        [none] {""}
       *[other] {" "}({ $type })
    }. In een project met een nulleider is blauw voor de nulleider. Is de kleur handmatig op de draad ingesteld, wis die daar dan. Kies anders een andere kleur, of gebruik een kabel waarvan de blauwe ader de nulleider is.
    .title = BU op een geleider die geen N is
    .hint = Open de melding om naar de draad te gaan. De Kleur staat in de eigenschappen.

rule-ew-pot-006 = PE-draad { $wire } heeft { DECIMAL($pe) }, minder dan de { DECIMAL($required) } mm² die nodig is voor de lijngeleiders van { DECIMAL($line) } mm² bij { $at }{ $verified ->
        [yes] {""}
       *[no] {" "}(de dimensioneringstabel is niet getoetst aan de norm)
    }. Maak hem minstens { DECIMAL($required) } mm² in zijn Eigenschappen.
    .title = PE te klein
    .hint = Open de melding om naar de draad te gaan. De doorsnede staat in de eigenschappen.

rule-ew-pot-008 = { $form ->
        [terminal] { $terminal } is met de rail verbonden maar heeft geen locatie, terwijl het project { $locations } locaties heeft. De klem is niet verbonden met de PE van een locatie.
       *[island] De beschermingsaarde bij { $at } op pagina { $page } is niet verbonden met de inkomende PE of met een aardsymbool{ $location ->
            [main] {""}
           *[node] {" "}van { $node }
        }. Verbind die met de PE-rail of met een aardsymbool, of zet de PE-klem op een geaarde rail.
    }
    .title = PE-eiland
    .hint = Elke beschermingsaarde moet met de inkomende PE verbonden zijn. Verbind elke PE-geleider met de PE-rail of met een aardsymbool, of zet de PE-klemmen op een geaarde rail.

rule-ew-pot-009 = { $cp_shared ->
        [yes] { $cp_tag } aansluiting { $cp_pin } ({ $cp_nth }e)
       *[no] { $cp }
    } heeft geen draad{ $unused ->
        [yes] {" "}(gemarkeerd als niet gebruikt)
       *[no] { $near ->
            [yes] , en de markering { $mark } staat er vlak naast maar is niet verbonden. Verbind de twee met de snelle oplossing, of teken er een draad naartoe.
           *[no] . Teken er een draad naartoe, of klik er met rechts op en kies Markeren als niet gebruikt.
        }
    }
    .title = Niet-aangesloten aansluitpunt
    .hint = Open de melding om naar de pagina met het geselecteerde apparaat te gaan. Teken een draad naar het aansluitpunt. Wordt het niet gebruikt, klik er dan met rechts op en kies Markeren als niet gebruikt.

rule-ew-pot-010 = { $form ->
        [size] { $cp }{ $has_part ->
            [yes] { " (" }{ $part_number }{ ")" }
           *[no] { "" }
        } is geschikt voor { $range } mm², maar { $wire } van { DECIMAL($csa) } is erop aangesloten. Sluit de draad aan op een klem voor deze doorsnede.
       *[count] { $cp }{ $has_part ->
            [yes] { " (" }{ $part_number }{ ")" }
           *[no] { "" }
        } is geschikt voor { $max ->
            [one] 1 geleider
           *[other] { $max } geleiders
        }, maar er zijn er { $count } op aangesloten. Sluit er een aan op een andere klem, of gebruik een twin-adereindhuls voor twee met dezelfde doorsnede.
    }
    .title = Klemcapaciteit overschreden
    .hint = Sluit één van de draden aan op een andere klem. Twee draden met dezelfde doorsnede kunnen samen in een twin-adereindhuls als de klem daarvoor geschikt is. Een draad met een andere doorsnede hoort op een klem voor die doorsnede. Komen de twee draden bij een aftakking samen, klik dan met rechts op de aftakking en laat ze in Volgorde van aftakking… op een andere klem uitkomen.

rule-ew-pot-011 = { $potential }: het is niet duidelijk welke draad { $place ->
        [junction] de aftakking { $at ->
            [cell] in { $cell } op folio { $page }
           *[folio] op folio { $page }
        } voedt (draden { $wires })
        [ip] de onderbrekingspunten { $group } voedt (draden { $wires })
       *[other] een aftakking of een groep onderbrekingspunten voedt
    }. Teken één draad ernaartoe vanaf de voedingszijde.
    .title = Voeding van aftakking onduidelijk
    .hint = Teken de aftakking zo dat die door één draad wordt gevoed, of klik er met rechts op en stel de bedradingsvolgorde in met Volgorde van aftakking….

rule-ew-pot-012 = { $form ->
        [ring] Draad { $wire } sluit een ring en staat niet in de draadlijst. Verwijder één draad van de ring, of bevestig dat de ring bedoeld is.
       *[other] Een draad sluit een ring in de tekening en staat niet in de draadlijst. Verwijder één draad van de ring, of bevestig dat de ring bedoeld is.
    }
    .title = Draden in een ring
    .hint = Open de melding om naar de draad te gaan. Is de ring bedoeld, gebruik dan Bevinding vrijstellen….

rule-ew-pot-013 = { $device } { $form ->
        [isolating] is een N-scheidingsklem op { $from } → { $to }. Dit is correct, omdat de nulleider alleen wordt geopend om te meten.
       *[switching] opent de nulleider { $from } → { $to } zonder de fase{ $loads ->
            [one] {" "}(belasting { $load } blijft verbonden met { $line })
            [many] {" "}(deze belastingen blijven verbonden: { $stranded })
           *[none] {""}
        }. De stroomkring erachter blijft onder spanning terwijl die uitgeschakeld lijkt. Zet het contact in de fase, of gebruik een apparaat dat fase en nulleider samen opent, zoals een tweepolige automaat.
    }
    .title = Schakelen in de nulleider
    .hint = Verplaats het contact naar de lijngeleider, of gebruik een apparaat dat L en N tegelijk opent.

rule-ew-pot-014 = { $form ->
        [conductor] Een deel van draad { $wire } is op een andere kabelader getekend. De draad houdt de ader waarop hij begint. Teken de hele draad op één ader.
        [override] Een deel van draad { $wire } heeft een waarde die al in een ander deel is ingesteld. De eerste waarde geldt. Stel de waarde op één plaats in.
       *[other] Een deel van een fysieke draad botst met een ander deel ervan. Geef de draad één set eigenschappen.
    }
    .title = Conflict in een fysieke draad
    .hint = Open de melding om naar de delen van de draad te gaan en stel hun waarden in de eigenschappen in.

rule-ew-pot-015 = Draadnummer { $number } staat op { $count } draden die niet dezelfde geleider zijn
    .title = Draadnummerconflict
    .hint = Geef elke draad een eigen nummer, of verbind de draden als ze één geleider zijn. Kies Draden nummeren per potentiaal in Tekenen ▸ Verbinden ▸ Draadnummers om één nummer te gebruiken voor alle draden van een potentiaal.

rule-ew-pot-016 = Draad { $wire } heeft { $member ->
        [csa] zijn doorsnede { DECIMAL($value) }
        [colour] zijn kleur “{ $value }”
        [wire_part] zijn draadartikel
        [insulation] zijn isolatie
        [function] zijn draadfunctie
        [shielded] afgeschermd
       *[twisted] getwist
    } handmatig ingesteld, maar dit is al de standaardwaarde. Verwijder de handmatige instelling.
    .title = Overbodige overschrijving
    .hint = Verwijder de overschrijving. De draad heeft deze waarde al standaard.

rule-ew-pot-017 = { $first } heeft meer dan één naam omdat { $names } met elkaar verbonden zijn. Geef ze één naam, of verwijder de draad die ze verbindt.
    .title = Twee namen voor één potentiaal
    .hint = Open de melding om naar de pagina te gaan en wijzig de potentiaaldefinities of de namen van de onderbrekingspunten.

rule-ew-pot-021 = { $cp_shared ->
        [yes] { $cp_tag } aansluiting { $cp_pin } ({ $cp_nth }e)
       *[no] { $cp }
    } ligt op { $potential }, dat niet met een voeding is verbonden, dus de belasting heeft geen retour. Sluit de aansluiting aan op de retourgeleider (0 V, N).
    .title = Belasting zonder retour
    .hint = Verbind de retourzijde van de belasting met de retourgeleider van de voeding (0 V, N), of met de retouraansluiting van de module.

rule-ew-pot-022 = De doorsnede van draad { $wire } is handmatig ingesteld op { DECIMAL($size) }, kleiner dan de { DECIMAL($needed) } die nodig is voor de nominale stroom van { DECIMAL($current) } A van { $device } (IEC 60204-1 tabel 6, methode B2). Gebruik de voorgestelde doorsnede.
    .title = Doorsnede te klein voor de beveiliging
    .hint = Gebruik de voorgestelde doorsnede of een grotere, of beveilig de draad met een apparaat met een lagere nominale stroom.

rule-ew-pot-023 = Er is geen voeding aangesloten op { $devices }{ $more ->
        [none] {""}
       *[other] {" "}en nog { $more }
    }. { $count ->
        [one] De nominale stroom ervan
       *[many] Hun nominale stroom
    } wordt niet gebruikt voor de draaddoorsnede, en de spanning daar wordt niet gecontroleerd. Leg de voeding vast met Binnenkomende voeding markeren… op de klemmen die { $count ->
        [one] het
       *[many] ze
    } voeden.
    .title = Geen voeding
    .hint = Klik met rechts op de klemmen die het apparaat voeden en kies Binnenkomende voeding markeren…, of plaats de voeding met Tekenen ▸ Voeding….

rule-ew-pot-024 = { $form ->
        [unknown] Kabel { $cable } heeft geen doorsnede voor { $count ->
            [one] ader { $cores }
           *[many] aders { $cores }
        } en wordt daarom niet getoetst aan de nominale stroom van { DECIMAL($current) } A van { $device }. Die stroom vraagt { DECIMAL($needed) } (IEC 60204-1 tabel 6, methode B2). Vul de doorsnede van de aders in bij Artikelen, of kies een andere kabel.
       *[small] Kabel { $cable } heeft { $count ->
            [one] ader { $cores }
           *[many] aders { $cores }
        } van { DECIMAL($size) }, kleiner dan de { DECIMAL($needed) } die nodig is voor de nominale stroom van { DECIMAL($current) } A van { $device } (IEC 60204-1 tabel 6, methode B2). Kies een kabel met dikkere aders, of beveilig hem met een apparaat met een lagere nominale stroom.
    }
    .title = Kabeladers te dun of zonder doorsnede
    .hint = Kies een ander artikel voor de kabel, of beveilig de kabel met een apparaat met een lagere nominale stroom. Heeft de kabel geen artikel, gebruik dan Kabel… om de benodigde doorsnede in te vullen. Hebben de aders geen doorsnede, vul die dan in bij Artikelen.

rule-ew-pot-025 = { $protection ->
        [unrated] { $origin } heeft geen nominale stroom. De doorsnede van { $count ->
            [one] draad { $wires }
           *[many] de draden { $wires }{ $more ->
                [none] {""}
               *[other] {" "}en nog { $more }
            }
        } erachter kan niet worden gecontroleerd. { $form ->
            [bare] Kies voor { $origin } een artikel met een Nominale stroom.
           *[device] Vul de Nominale stroom van { $origin } in, bij Artikelen of in de eigenschappen.
        }
       *[supply] { $count ->
            [one] Draad { $wires } krijgt zijn
           *[many] De draden { $wires }{ $more ->
                [none] {""}
               *[other] {" "}en nog { $more }
            } krijgen hun
        } stroom van de voeding{ $supply ->
            [none] {""}
           *[named] {" "}{ $origin }
        } vóór het eerste beveiligingsapparaat. De beveiliging van die voeding is niet bekend, dus { $count ->
            [one] zijn
           *[many] hun
        } doorsnede kan niet worden gecontroleerd. { $form ->
            [project] Vul de nominale stroom van de beveiliging vóór het voedingspunt in bij Voorbeveiliging in de projecteigenschappen, of teken er een beveiligingsapparaat voor.
            [device] Vul de Uitgangsstroom van { $origin } in, in de eigenschappen of bij Artikelen, of teken er een beveiligingsapparaat voor.
            [bare] Kies voor { $origin } een artikel met een Uitgangsstroom, of teken er een beveiligingsapparaat voor.
           *[other] Teken het beveiligingsapparaat dat ervoor staat.
        }
    }
    .title = Draden waarvan de beveiliging niet bekend is
    .hint = Vul voor de voeding van het project de Voorbeveiliging in de projecteigenschappen in. Vul voor een voedingsapparaat, een accu of een transformator de Uitgangsstroom in. U kunt ook het beveiligingsapparaat vóór deze draden tekenen. Vul voor een beveiligingsapparaat de Nominale stroom van het artikel in bij Artikelen.

rule-ew-pot-026 = Klem { $clamp } voert de beschermingsaarde door naar { $lost }{ $more ->
        [none] {""}
       *[other] {" "}en nog { $more }
    }, { $count ->
        [one] die zijn aarde kwijt is
       *[many] die hun aarde kwijt zijn
    } als { $device } wordt verwijderd. Verbind de draden op { $form ->
        [named] { $join }
       *[none] een PE-klem of een PE-rail
    }, en leg van daar één draad naar { $device }.
    .title = Aarde doorgevoerd door een apparaat
    .hint = Verbind de beschermingsleidingen op een PE-klem, een PE-rail of een aardsymbool, en leg van daar één draad naar elk apparaat. Komen de draden bij een aftakking samen, open dan Volgorde van aftakking… en zet het apparaat achteraan, of schakel over op een ster.

rule-ew-pot-027 = { $device } is niet geplaatst. Daarom worden de draden op { $pin } niet gelegd en is { $first } niet meer verbonden met { $others }{ $more ->
        [none] {""}
       *[other] {" "}en nog { $more }
    }. Verplaats het uiteinde van een draad van { $device } naar het geplaatste punt ervoor{ $form ->
        [junction] , of zet { $device } achteraan of schakel over op een ster in Volgorde van aftakking….
       *[wires] {"."}
    }
    .title = Lijn onderbroken door een niet geplaatst apparaat
    .hint = De draden op een niet geplaatst apparaat worden niet gelegd, dus een lijn die erdoorheen loopt is daar onderbroken. Verplaats het uiteinde van een van de draden van het niet geplaatste apparaat naar het geplaatste apparaat ervoor, zodat het niet geplaatste apparaat achteraan in de lijn staat. Komen de draden bij een aftakking samen, open dan Volgorde van aftakking… en zet het apparaat achteraan, of schakel over op een ster.

rule-ew-rds-001 = { $device } is geen geldige IEC 81346-aanduiding: { $reason ->
        [empty] lege referentieaanduiding
        [prefix] het voorteken ontbreekt (zoals '-' of '+')
        [unexpected] onverwacht teken { $char } (U+{ $code })
        [empty-level] voorteken of scheidingsteken zonder niveau
        [invalid] teken { $char } (U+{ $code }) is hier niet toegestaan
        [whitespace] witruimte binnen de aanduiding
        [order] aspecten niet in de standaardvolgorde
        [repeated] een aspect komt meer dan eens voor
        [empty-cp] leeg aansluitpunt na ':'
        [cp-without-product] aansluitpunt zonder productaanduiding
        [empty-signal] lege signaalaanduiding na ';'
       *[other] { $detail }
    }
    .title = Ongeldige aanduiding
    .hint = Corrigeer de aanduiding volgens de syntaxis voor referentieaanduidingen van IEC 81346.

rule-ew-rds-002 = de structuurcode { $code } bevat scheidingstekens. Programma's die geëxporteerde aanduidingen lezen, kunnen de code in meerdere niveaus opsplitsen.
    .title = Scheidingsteken in een structuurcode
    .hint = Verwijder het scheidingsteken uit de code, of gebruik in plaats daarvan een structuurniveau.

rule-ew-rds-003 = { $device }: de letter { $letter } past niet bij het soort apparaat. De identificatieset { $set } stelt { $suggested } voor{ $verified ->
        [yes] {""}
       *[no] {" "}(de set is niet getoetst aan de norm)
    }.
    .title = Lettercode past niet bij de functie
    .hint = Vul de voorgestelde letter in de naam van het apparaat in bij Eigenschappen, of behoud de naam als de letter zo bedoeld is.

rule-ew-rds-004 = “{ $tag }” wordt gebruikt door { $count } apparaten
    .title = Dubbel kenmerk
    .hint = Geef een van de apparaten een ander kenmerk.

rule-ew-rds-007 = { $device }: de lettercode { $letter } gebruikt gereserveerde letters: { $io_form ->
        [none] {""}
        [one] { $io } wordt niet gebruikt in lettercodes
       *[many] { $io } worden niet gebruikt in lettercodes
    }{ $class_form ->
        [after] , en de identificatieset { $set } reserveert de klasseletter { $class }
        [alone] de identificatieset { $set } reserveert de klasseletter { $class }
       *[none] {""}
    }{ $other ->
        [yes] , en de identificatieset reserveert ze
       *[no] {""}
    }
    .title = Gereserveerde letters
    .hint = Gebruik de letters I en O niet in een lettercode. Kies een andere letter.

rule-ew-rds-009 = { $kind ->
        [letter] de lettercode
        [frozen] het vastgezette kenmerk
       *[designation] de klemaanduiding
    } { $text } van { $device } bevat niet-Latijnse tekens die op Latijnse lijken: { $chars }. Zoeken en kruisverwijzingen vinden het niet. Voer het opnieuw in met Latijnse letters.
    .title = Verwarrend teken
    .hint = Vervang het teken door de gewone Latijnse letter.

rule-ew-rds-010 = de structuurcodes { $codes } verschillen alleen in scheidingstekens of hoofdletters. Voeg ze samen tot één knooppunt en houd de andere schrijfwijzen als aliassen.
    .title = Varianten van een structuurcode
    .hint = Voeg de structuurknooppunten samen waarvan de codes alleen in spelling verschillen.

rule-ew-rel-001 = revisie { $revision }: { $form ->
        [author] er is geen auteur ingesteld. Stel die in met Controle ▸ Revisie ▸ Auteur instellen
        [checker] er is geen controleur ingesteld. De controleur moet de revisie goedkeuren
        [four-eyes] de controleur is de auteur ({ $role ->
            [customer] klant
            [end_user] eindgebruiker
            [panel_builder] paneelbouwer
            [author] auteur
            [checker] controleur
            [engineer] ontwerper
           *[other] { $role }
        }). Een andere partij moet de revisie goedkeuren
        [sign-off] de goedkeuring ontbreekt. De controleur moet de opgeslagen revisie goedkeuren
       *[stale] de inhoud is gewijzigd na de goedkeuring. Keur de revisie opnieuw goed
    }.
    .title = Vierogenprincipe
    .hint = Stel de auteur in en laat daarna een ander de opgeslagen revisie goedkeuren. Keur de revisie opnieuw goed na een inhoudelijke wijziging.

rule-ew-rel-004 = revisie { $revision }: het label van de open revisie komt niet na { $later }. Revisielabels moeten oplopen, met de open revisie als laatste.
    .title = Volgorde van de revisielabels
    .hint = Vul een label in volgens het labelformaat van het project dat na alle eerdere labels komt, of een woord zoals Concept.

rule-ew-term-001 = een klem van { $strip } heeft geen aanduiding
    .title = Klem zonder aanduiding
    .hint = Open de melding om naar de klem te gaan en vul de Aanduiding in de eigenschappen in.

rule-ew-term-002 = { $form ->
        [taken] aanduiding { $designation } is al bezet op { $end ->
            [untagged] de klemmenstrook
           *[named] { $strip }
        } ({ $count } klemmen){ $remedy ->
            [both] . Gebruik { $free } of verwissel { $old } ↔ { $designation }.
           *[free] . Gebruik { $free }.
        }
       *[used] aanduiding { $designation } wordt gebruikt door { $count } klemmen van { $end ->
            [untagged] de klemmenstrook
           *[named] { $strip }
        }
    }
    .title = Dubbele aanduiding
    .hint = Hernummer de klemmenstrook, of geef een van de klemmen een andere aanduiding.

rule-ew-term-003 = reserveklem { $terminal } is aan de veldzijde bedraad. Bedraad de klem aan de andere zijde of hef de reservestatus op.
    .title = Reserveklem aan de veldzijde bedraad
    .hint = Verwijder de draad aan de veldzijde, of hef de reservestatus van de klem op.

rule-ew-term-004 = bruggroep { $group } van { $strip } is ongeldig: { $shafts ->
        [yes] { $sep_shafts }hij loopt over { $shaft_count } brugschachten
       *[no] {""}
    }{ $reaches ->
        [yes] { $sep_reaches }hij reikt tot { $reached }
       *[no] {""}
    }{ $overlaps ->
        [yes] { $sep_overlaps }hij overlapt bruggroep { $overlapped } op dezelfde brugschacht
       *[no] {""}
    }. Een bruggroep verbindt klemmen van één klemmenstrook op één brugschacht en mag een klem ertussen overslaan.
    .title = Ongeldige bruggroep
    .hint = Verbind alleen klemmen van één klemmenstrook met een brug. Zet overlappende bruggen elk op een eigen brugschacht, of gebruik een draad.

rule-ew-term-005 = { $terminal } is met de rail verbonden maar heeft geen PE-aansluitpunt. De klem is niet verbonden met de PE van een locatie.
    .title = Railverbinding op een klem die geen PE is
    .hint = Wis de railverbinding, of maak de klem een PE-klem.

rule-ew-term-006 = { $terminal } ligt op draad { $wire } maar is er niet op aangesloten. Sluit de klem op de draad aan of verplaats de klem.
    .title = Klem op een draad maar niet aangesloten
    .hint = Sluit de klem op de draad aan, of verplaats de klem zodat die niet meer op de draad ligt.

rule-ew-term-007 = { $count ->
        [one] { $terminals } is verkeerd om gedraaid. { $wires ->
            [one] De draad naar { $far } zit
           *[many] De draden naar { $far } zitten
        } aan de kastzijde
       *[many] { $terminals } zijn verkeerd om gedraaid. Hun draden naar { $far } zitten aan de kastzijde
    }.
    .title = Klem verkeerd om gedraaid
    .hint = Wissel de zijden van de klemmen om, of zet de veldzijde van de klemmenstrook op de zijde waar de draden zitten.

## botsingen na samenvoegen

rule-ew-core-013 = { $collision } na samenvoegen. { $keeper ->
        [frozen] Het record met het vastgezette kenmerk
       *[oldest] Het oudste record
    } behoudt het, en { $others ->
        [many] de andere moeten
       *[one] het andere moet
    } wijzigen.
    .title = Botsing na samenvoegen
    .hint = Hernummer het nieuwere apparaat met de snelle oplossing, of geef een van de records een ander nummer.

## EW-IMP: de importbevindingen van het migratierapport

rule-ew-imp-001 =
    .title = Invoerlimiet overschreden, item of bestand niet geïmporteerd
    .hint = Splits de bron in kleinere bestanden, of verwijder de items boven de limiet, en importeer opnieuw.

rule-ew-imp-002 =
    .title = Onleesbaar of ongeldig item overgeslagen
    .hint = Corrigeer het item in de bron, of teken het opnieuw in dit project.

rule-ew-imp-003 =
    .title = Onoplosbare verwijzing weggelaten
    .hint = Teken de ontbrekende verbinding of koppeling opnieuw in dit project.

rule-ew-imp-004 =
    .title = Inhoud bewust weggelaten
    .hint = Er is geen actie nodig. Deze inhoud heeft geen tegenhanger in een project. Teken die opnieuw als dat nodig is.

rule-ew-imp-005 =
    .title = Afgeleid object controleren
    .hint = Controleer het afgeleide object en bevestig of splits het.

rule-ew-imp-006 =
    .title = Lettertype vervangen
    .hint = Er is geen actie nodig. Kies een andere tekststijl als het vervangende lettertype er in de afdruk anders uitziet.

rule-ew-imp-007 =
    .title = Waarde via een aliastabel omgezet
    .hint = Controleer de omgezette waarde. Klopt de alias niet, zet de waarde dan terug of kies een andere.

rule-ew-imp-008 =
    .title = Waarde die ElektraWatt niet heeft
    .hint = Volg de aanwijzing in de melding, of kies een waarde die in het project bekend is. Sommige meldingen hebben een snelle oplossing.

rule-ew-imp-009 =
    .title = Afgedrukte tekst wijkt af van de bron
    .hint = Vergelijk de berekende tekst met de afgedrukte tekst van de bron en corrigeer de verkeerde.

rule-ew-imp-010 = { $record } is in { $file } verwijderd maar blijft hier behouden. Verwijder het als het niet meer nodig is.
    .title = In de bron verwijderd, hier behouden
    .hint = Open de melding om naar het record te gaan. Houdt u het, dan hoeft u niets te doen.

rule-ew-imp-011 = { $record } is zowel in { $file } als hier gewijzigd. De versie in dit project blijft behouden.
    .title = In de bron en hier gewijzigd, hier behouden
    .hint = Vergelijk de wijziging in de bron met die in dit project en neem handmatig over wat nodig is.

rule-ew-imp-101 =
    .title = Opgeslagen label wijkt af van het formuleresultaat
    .hint = Gebruik het berekende kenmerk, of behoud het opgeslagen label als Vastgezet kenmerk in de eigenschappen.

rule-ew-imp-103 =
    .title = Label uit de tekening behouden
    .hint = Behoud het label, of gebruik de snelle oplossing om het kenmerk automatisch te nummeren.

rule-ew-imp-104 =
    .title = Conflict in een titelblokwaarde per folio
    .hint = Maak de revisies aan waarnaar de folio's verwijzen en verwijder de waarden per pagina.

rule-ew-imp-109 =
    .title = Klemmenstrookdelen samengevoegd tot één klemmenstrook
    .hint = Er is geen actie nodig. Splits de klemmenstrook als de delen aparte klemmenstroken zijn.

rule-ew-imp-115 =
    .title = Namen van een folioverwijzingspaar verschillen
    .hint = Hernoem een kant van het paar, of zet de koppeling op ketenmodus.

rule-ew-imp-116 =
    .title = Slave zonder master, of master boven zijn slaves
    .hint = Koppel de slave aan zijn master, of verminder de koppelingen van de master.

rule-ew-imp-117 =
    .title = Standaardformule voor de folio-index
    .hint = Laat de folioverwijzingen het foliolabel gebruiken.

rule-ew-imp-118 =
    .title = Bedrading van een aftakking aangenomen
    .hint = Zet de bedrading van de aftakking op Keten als die in de bron zo bedraad was.

rule-ew-imp-119 =
    .title = Element geïmporteerd als apparaatkader
    .hint = Klik op het apparaatkader op de pagina en kies Functie instellen… bij de eigenschappen, of behoud het kader.

rule-ew-imp-120 =
    .title = Dubbele element-UUID opgelost
    .hint = Er is geen actie nodig. Elke kopie heeft een eigen record.

rule-ew-imp-122 =
    .title = Element zonder label, kenmerk aangemaakt
    .hint = Geef het apparaat een label. Tot die tijd wordt het kenmerk afgedrukt als "?".

rule-ew-imp-124 = { $device } is getekend met { $drawn }, maar in de lijsten staan de aansluitingen van het artikel: { $printed }. Gebruik Symbool wisselen… om het te tekenen zoals het artikel.
    .title = Tekening en artikel hebben verschillende aansluitingen
    .hint = Het element is met deze tekening geïmporteerd. Kies Symbool wisselen… in het menu van het symbool en selecteer een symbool met de aansluitingen van het artikel. Kruisen de draden dan in het symbool, spiegel het dan boven-onder. U kunt de tekening ook laten zoals die is.

rule-ew-imp-102 =
    .title = Spellingsvarianten van een structuurcode
    .hint = Voeg de varianten samen tot één structuurcode en behoud de andere als aliassen.

rule-ew-imp-105 =
    .title = Omschrijving per folio als overschrijving behouden
    .hint = Verwijder de overschrijving om de projectomschrijving weer af te drukken, of behoud die.

rule-ew-imp-114 =
    .title = Geïmporteerde tekststijlen niet aan slotsoorten gebonden
    .hint = Pas de tekststijl toe die bij de slotsoort hoort.

# De labels van de snelle oplossingen, per sleutel (`QuickFix::key`).
fix-take-proposed-size = De voorgestelde doorsnede gebruiken
fix-take-part-cores = De aders van het kabelartikel overnemen
fix-drop-override = Overschrijving verwijderen
fix-variant-own = Het eigen nummer van het artikel gebruiken
fix-route = Routeren
fix-next-free-address = Het volgende vrije adres gebruiken, { $p0 }
fix-anchor-graphics-centre = Anker op het midden van de grafische elementen
fix-renumber-newer = Het nieuwere apparaat hernummeren
fix-unfreeze-tag = Kenmerk losmaken
fix-realise-primary-part = Het primaire artikel opnieuw plaatsen
fix-rebind-map-channel = Koppelen aan het kanaal uit de positietoewijzing
fix-declare-pelv-bond = 0 V–PE-verbinding (PELV) vastleggen
fix-mark-cp-unused = Markeren als niet gebruikt
fix-reset-end = Terugzetten op de standaardwaarde
fix-add-end-plate = Eindplaat { $p0 } toevoegen na { $p1 }
fix-plug-sensor = In { $p0 } van { $p1 } steken
fix-remove-mount = Montage verwijderen
fix-join-mark = Aansluiting en markering verbinden
fix-plc-take-out = Uit het rek halen
fix-plc-part-use-clear = De PLC-gegevens gebruiken van het eerste artikel dat ze heeft
plc-part-use-none = { $p0 } staat als module in de PLC, maar de PLC-gegevens komen van een artikel dat het apparaat niet heeft
fix-plc-bind-pins = De kanalen aan hun aansluitingen koppelen
fix-blank-position = Blindplaat op positie { $p0 }
fix-edit-part = Artikel bewerken…
fix-open-bus-symbol = Het bussymbool openen
fix-choose-part = Artikel kiezen…
fix-place-gland-bottom = Op de onderkant plaatsen
fix-choose-gland = Wartel kiezen…
fix-open-cable = De kabel openen…
fix-junction-sequence = Volgorde van aftakking…
fix-say-supply = Binnenkomende voeding markeren…
fix-open-project-supply = Projecteigenschappen openen
fix-type-output-current = Uitgangsstroom invullen…
fix-type-rated-current = Nominale stroom invullen…
fix-edit-stock = Voorraad bewerken…
fix-add-generic-stock = Algemene voorraad toevoegen
fix-make-cable = Maak er een kabel van…
fix-make-cable-one = Maak er een kabel van…
fix-take-gland = { $p0 } gebruiken
fix-remove-hole = Het gat verwijderen
fix-swap-sides = Zijden wisselen
fix-workshop-stock = Werkplaatsvoorraad…
fix-field-side = De veldzijde van { $p1 } op zijde { $p0 } zetten
fix-drop-lost-choices = De keuzes zonder gat verwijderen
fix-draw-valves = De ventielen in het ventieleiland tekenen
fix-continue-drawing = De tekening voortzetten
fix-number-by-potential = Draden nummeren per potentiaal
fix-turn-round = Omdraaien
fix-screw-in = Inschroeven
fix-take-fitting-off = Koppeling verwijderen
fix-number-tubes-anew = De andere hernummeren
fix-take-tube-number-off = Het nummer bij de andere verwijderen
terminal-parts-no-folio = De sectie heeft na { $p0 } geen vrij paginanummer.
fix-plug-open-ports = Blindstoppen op de open poorten zetten
fix-text-style-minimum = Op 1,2 mm zetten

# De woorden die een regel afdrukt waar een record geen eigen naam heeft, per sleutel; een regel geeft ze
# bij hun sleutel aan zijn patroon door.
title-field-object = Naam op de tekeningen
title-field-document-title = Ondertitel
title-field-description = Projectomschrijving
title-field-long-description = Lange omschrijving
title-field-drawing-id = Tekeningnummer
title-field-reference = Opdrachtnummer
title-field-created = Aangemaakt
title-field-customer = Klant
title-field-end-user = Eindgebruiker
title-field-panel-builder = Paneelbouwer
title-field-author = Getekend
title-field-checker = Controleur
title-field-engineer = Ontwerper
word-cable = kabel
word-without-a-tag = zonder kenmerk
word-assembly = samenstelling
word-a-location = een locatie
word-a-device-without-designation = een apparaat zonder aanduiding
word-a-missing-part = een ontbrekend artikel
word-an-unknown-profile = een onbekend profiel
word-a-connector = een connector
# A scope of EW-CORE-083 by its name.
word-scope-folio = folio { $p0 }
word-scope-row = { $p0 }, rij { $p1 }
word-scope-potential = potentiaal { $p0 }
word-scope-configuration-project = configuratieproject { $p0 }
word-scope-logical-net = logisch net { $p0 }
word-scope-physical-net = fysiek net { $p0 }
word-scope-of-kind = een bereik van soort { $p0 }
# A load a contact leaves connected (EW-POT-013), and a character that looks like a Latin one (EW-RDS-009).
word-stranded-load = { $p0 } → { $p1 }
word-lookalike = { $p0 } → { $p1 }
word-none = geen
word-the-rail-at = de rail bij { $p0 }
word-a-surface = een vlak
word-hole-of = { $p0 } ({ $p1 })
word-terminal = klem
word-strip = klemmenstrook
word-external-end = extern punt { $p0 }
word-another-strip = een andere klemmenstrook
word-valve = ventiel
word-the-valve = het ventiel
word-a-module = een module
word-a-role-of-a-newer-format = een rol uit een nieuwer formaat
word-a-drawn-page = een getekende pagina
word-a-section-divider = een sectiescheiding
word-a-report-page = een rapportpagina
word-the-strip = de klemmenstrook
word-a-device-that-is-not-a-terminal = een apparaat dat geen klem is
word-the-project = het project
word-a-logical-bus-net = een logisch busnet
word-a-physical-bus-net = een fysiek busnet
word-a-connection-point-of-another-page = een aansluitpunt op een andere pagina
word-its-target = zijn doel
word-the-station = het station
word-a-station = een station
word-an-f-module = een F-module
word-the-sensor = de sensor
word-the-cable = de kabel
word-the-device = het apparaat
word-current-newer = een stroomsoort uit een nieuwer formaat
word-earthing-floating = zwevend
word-earthing-newer = een aardingssoort uit een nieuwer formaat

rule-ew-imp-251 =
    .title = Tekening zonder eenheid, in de gekozen eenheid gelezen
    .hint = Controleer de afmetingen van de tekening. Kloppen die niet, importeer de tekening dan opnieuw in de juiste eenheid.

rule-ew-imp-252 =
    .title = SHX-lettertype vervangen door een meegeleverd lettertype
    .hint = Controleer de teksten. De breedte kan afwijken van het oorspronkelijke SHX-lettertype.

rule-ew-imp-253 =
    .title = Tekeningelement niet geïmporteerd
    .hint = Teken het ontbrekende element handmatig, of importeer een 2D-export van de tekening.

rule-ew-imp-254 =
    .title = Extern bestand niet geopend
    .hint = Plaats het externe bestand handmatig als het op de pagina nodig is.

rule-ew-imp-255 =
    .title = Arceerpatroon teruggebracht tot de omtrek
    .hint = Teken de vulling van de arcering handmatig als die op de pagina nodig is.

rule-ew-imp-257 =
    .title = DWG omgezet door de ODA File Converter
    .hint = Vergelijk de pagina met de DWG.
rule-ew-plc-016 = configuratieproject { $cfg } is gewijzigd sinds de { $format ->
        [aml] AML
        [tia_xlsx] PLC-tagtabel
        [plcopen] PLCopen
       *[other] PLC
    }-{ $direction ->
        [import] import
       *[export] export
    }{ $date ->
        [none] {""}
       *[other] {" "}van { $date }
    }. { $count } object(en) wijken af ({ $objects }{ $more ->
        [none] {""}
       *[other] {" "}en nog { $more }
    }). Exporteer het opnieuw, of importeer het bestand van de PLC-software.
    .title = Project gewijzigd sinds de laatste uitwisseling
    .hint = Exporteer het configuratieproject opnieuw, of importeer het bestand van de PLC-software.

rule-ew-prc-002 = { $form ->
        [device] instrumentkenmerk { $tag } heeft geen apparaat meer. Pas de instrumentenlijst opnieuw toe, of verwijder het kenmerk uit de lijst
       *[channel] instrumentkenmerk { $tag } ({ $signal }) heeft geen kanaal omdat er geen reserve-{ $signal }-kanaal vrij was. Voeg een module toe of maak een kanaal vrij, en pas de instrumentenlijst dan opnieuw toe
    }.
    .title = Instrumentkenmerk niet toegewezen
    .hint = Gebruik Instrumentenlijst importeren… om de lijst opnieuw toe te passen.

rule-ew-imp-206 =
    .title = Rapportkolom niet gekoppeld
    .hint = Koppel de kolom in de kolomkoppeling van het rapport en importeer het rapport opnieuw, of laat de kolom weg.

rule-ew-imp-207 =
    .title = Klemmen met meerdere etages samengevoegd
    .hint = Controleer de etages van de klem aan de hand van het rapport.

## Words another part of the program wrote: the store's integrity findings, the text an importer stored, an importer's quick fix

words-as-written = { $p0 }
# A finding's subject in words (what the message is about), rendered where the message is.
subject-waiver = vrijstelling { $p0 }
subject-ip = onderbrekingspunt { $p0 }
subject-tbd = TBD { $p0 }
subject-toc = inhoudsopgave
subject-folio-style = folio { $p0 }: { $p1 }
subject-pair = { $p0 } { $p1 }
subject-revision = revisie { $p0 }
subject-cp = { $p0 }:{ $p1 }
subject-bridge-group = { $p0 } bruggroep { $p1 }
subject-rail-at = de rail bij { $p0 }
subject-duct-at = de kabelgoot bij { $p0 }
subject-carrier-at = de drager bij { $p0 }
subject-conflict-target = { $target ->
        [project] het project
        [device] apparaat { $tag }
        [page] folio { $page }
        [function] een functie van apparaat { $tag }
        [connection-on] verbinding van { $from } naar { $to } op folio { $page }
        [connection] verbinding van { $from } naar { $to }
       *[other] { $kind }
    }
subject-conflict-file = { $file ->
        [page] het bestand van folio { $name }
        [layout] het layoutbestand van { $name }
        [a-layout] een layoutbestand
        [a-page] een paginabestand
        [import] een importbestand
       *[path] { $name }
    }

## The words that join the items of a list in a finding

join-comma = {", "}
join-and = {" en "}
join-wire = –
join-connection = {" → "}
join-sentence = {" "}
# Between two reserved letters I and O (EW-RDS-007): the Dutch names them together.
join-reserved-letters = {", "}
