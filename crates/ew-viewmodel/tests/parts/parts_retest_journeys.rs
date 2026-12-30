// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The designer who brings his own parts in, as the re-test saw him (doc 07 §5.4, §5.9, §5.10), at the layer of the
//! window's actions and with parts made in the test: (a) the workshop stock ordered from the Parts place, his wire, his
//! ferrule and his marker before the generic ones; (b) three terminals given a rail at once and saved, the window
//! saying how many are saved, what waits and for what; (c) a terminal's sheet naming the assembly list for its width,
//! and a ferrule brought in by a table without its cross-sections said to lack them where it is read, saved and used.

use crate::common::{Tmp, done};
use ew_viewmodel::shell::outputs::dialogs::OutputsDialog;

use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::ew_api::part_fields::Feature;
use ew_viewmodel::ew_api::parts::PartScope;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// A shell in the window's mode whose person has his user folder (My parts) under `tmp`, no project open.
fn with_my_parts(tmp: &Tmp) -> ShellModel {
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    ShellModel::new(Mode::Gui, tmp.config().with_libraries(Some(mine)))
}

/// A new project at `name` under `tmp` from the built-in template.
fn new_project(s: &mut ShellModel, tmp: &Tmp, name: &str) {
    done(
        s,
        "file.new",
        json!({"dir": tmp.0.join(name), "template": "builtin", "discard": true}),
    );
}

/// Makes part `number` of maker Example from the card `start` with `fields`, and saves it.
fn make(s: &mut ShellModel, start: &str, number: &str, fields: &[(&str, &str)]) {
    done(s, "parts.new", json!({"start": start}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", number)]
        .iter()
        .chain(fields)
    {
        done(s, "parts.field", json!({"field": field, "value": value}));
    }
    done(s, "parts.save", json!({}));
}

/// The part as the list of Parts names it (`id:…`, `lib:…/…`), found by its number among the rows shown now.
fn param(s: &ShellModel, number: &str) -> String {
    s.parts_place()
        .and_then(|p| p.found.iter().find(|f| f.offer.part_number == number))
        .map(ew_viewmodel::ew_api::parts::PartFound::param)
        .unwrap_or_else(|| panic!("{number} is not in the list"))
}

/// The stock's part numbers of kind `kind`, in its order, as the Workshop stock tab lists them.
fn stock_of(s: &ShellModel, kind: &str) -> Vec<String> {
    let place = s.parts_place().expect("Parts");
    assert_eq!(place.scope, PartScope::Stock, "the Workshop stock shows");
    place
        .found
        .iter()
        .filter(|f| f.offer.kind == kind)
        .map(|f| f.offer.part_number.clone())
        .collect()
}

/// He looks for where parts are made: the left rail names Parts, the command search leads with the Parts place before
/// the panel of that name, and the right rail's Device browser on the title page says where a part is seen and made.
#[test]
fn a_person_who_looks_for_parts_finds_the_parts_place() {
    let tmp = Tmp::new("retest-rail");
    let mut s = tmp.sample_in(Mode::Gui, true, "1");
    let rail = ew_viewmodel::rail::rail(&s);
    let parts = rail
        .left
        .iter()
        .find(|b| b.word == "parts")
        .expect("the rail's Parts");
    assert_eq!(parts.label, "Parts");
    done(&mut s, "tools.palette", json!({}));
    s.set_palette_query("parts");
    let entries = s.palette_entries();
    assert_eq!(
        entries.first().map(|e| e.id.as_str()),
        Some("parts.open"),
        "the place leads"
    );
    assert!(entries.iter().any(|e| e.id == "parts"), "the panel is found too");
    done(&mut s, "ui.dismiss", json!({}));
    let reason = match s.dispatch("tool.place_part", &json!({})) {
        ew_viewmodel::shell::Outcome::Refused { reason } => ew_viewmodel::strings::render(&reason),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        reason,
        "Devices cannot be placed on a title page. Place them on a schematic page. To see or create a part, open Project ▸ Parts."
    );
}

/// (a) From the Parts place he tells the program that the shop keeps his wire, his ferrule and his marker, before
/// the generic ones. Edit stock… from the command search lands on the stock whatever the list showed (three terminals
/// selected, the list narrowed to terminals); the tab offers his parts of each kind the stock holds; each added stands
/// first of its kind, and his part's own banner says where Add to the stock puts it.
#[test]
fn a_shop_keeps_his_wire_ferrule_and_marker_before_the_generic_ones() {
    let tmp = Tmp::new("retest-stock");
    let mut s = with_my_parts(&tmp);
    new_project(&mut s, &tmp, "p.ew");
    done(&mut s, "parts.open", json!({}));
    make(
        &mut s,
        "wire",
        "H07-1.5-BU",
        &[("sections.wire.csa", "1.5"), ("sections.wire.colour", "BU")],
    );
    make(
        &mut s,
        "ferrule",
        "FER-1.5-BK",
        &[
            ("sections.ferrule.csa_min", "1.5"),
            ("sections.ferrule.csa_max", "1.5"),
        ],
    );
    make(&mut s, "marker", "WM-12", &[("sections.marker.marks", "wire")]);
    for n in ["T-1", "T-2", "T-3"] {
        make(&mut s, "terminal", n, &[]);
    }
    // Three terminals selected, the list narrowed to terminals, as he had it.
    done(&mut s, "parts.find", json!({"scope": "mine", "kind": "terminal"}));
    let rows: Vec<String> = ["T-1", "T-2", "T-3"].iter().map(|n| param(&s, n)).collect();
    done(&mut s, "parts.open", json!({"part": rows[0]}));
    done(&mut s, "parts.open", json!({"part": rows[1], "add": true}));
    done(&mut s, "parts.open", json!({"part": rows[2], "add": true}));
    assert!(s.many_sheet().is_some());
    // Edit stock… from the command search, while Parts is open.
    done(&mut s, "parts.stock", json!({}));
    let place = s.parts_place().expect("Parts");
    assert_eq!(place.scope, PartScope::Stock);
    assert!(
        place.found.iter().any(|f| f.offer.kind == "wire"),
        "the stock shows whole, not narrowed to terminals"
    );
    assert!(
        place.many.is_none() && place.sheet.is_none(),
        "the stock is what shows"
    );
    assert!(!place.found.is_empty(), "the generic stock of a new project");
    // The tab offers his parts of each kind, and takes them there, each first of its kind.
    for (kind, number) in [
        ("wire", "H07-1.5-BU"),
        ("ferrule", "FER-1.5-BK"),
        ("marker", "WM-12"),
    ] {
        let offers = s.stock_offers(kind);
        let offer = offers
            .iter()
            .find(|o| o.offer.part_number == number)
            .unwrap_or_else(|| panic!("the {kind}s offered hold {number}"));
        assert!(
            offers.iter().all(|o| o.offer.kind == kind),
            "only {kind}s are offered for the {kind}s"
        );
        let part = offer.param();
        // His part's own banner says where Add to the stock puts it.
        if kind == "marker" {
            done(&mut s, "parts.open", json!({"part": part}));
            assert!(
                matches!(
                    s.open_stock_place(),
                    Some(ew_viewmodel::shell::parts::stock::StockPlace::Out { .. })
                ),
                "{number} is not in the stock yet"
            );
            done(&mut s, "parts.stock", json!({}));
        }
        done(&mut s, "parts.stock", json!({"op": "add", "part": part}));
        assert_eq!(
            stock_of(&s, kind).first().map(String::as_str),
            Some(number),
            "{number} stands first of its kind"
        );
        assert!(
            s.parts_place().is_some_and(|p| p.sheet.is_none()),
            "the stock stays in view"
        );
        assert!(
            s.stock_offers(kind).iter().all(|o| o.offer.part_number != number),
            "a part in the stock is offered no more"
        );
    }
    // Moved down and back up, and taken out, from the tab.
    let wire = param(&s, "H07-1.5-BU");
    done(
        &mut s,
        "parts.stock",
        json!({"op": "move", "part": wire, "to": 2}),
    );
    assert_eq!(stock_of(&s, "wire")[1], "H07-1.5-BU");
    done(
        &mut s,
        "parts.stock",
        json!({"op": "move", "part": wire, "to": 1}),
    );
    assert_eq!(stock_of(&s, "wire")[0], "H07-1.5-BU");
    let marker = param(&s, "WM-12");
    done(&mut s, "parts.stock", json!({"op": "remove", "part": marker}));
    assert!(!stock_of(&s, "marker").contains(&"WM-12".to_owned()));
    // A command of the project's window from the command search while Parts shows: the window comes back to show it.
    done(&mut s, "messages.show", json!({"on": true}));
    assert_eq!(
        s.screen(),
        ew_viewmodel::shell::Screen::Project,
        "the Messages panel shows"
    );
}

/// (b) Three terminals of his, one of which the project holds, given a rail at once, as Save is one step (doc 07
/// §5.4): a rail changes nothing drawn, so Save writes them and the project's copy at once; nothing waits, the status
/// line says nothing waits, and the toast says how many.
#[test]
fn three_terminals_given_a_rail_are_saved_in_one_step() {
    let tmp = Tmp::new("retest-many");
    let mut s = with_my_parts(&tmp);
    // Two made with no project open (My parts alone), the third in the project, which takes it.
    done(&mut s, "parts.open", json!({}));
    make(&mut s, "terminal", "DL-2.5", &[]);
    make(&mut s, "terminal", "FT-4", &[]);
    done(&mut s, "parts.back", json!({}));
    new_project(&mut s, &tmp, "p.ew");
    done(&mut s, "parts.open", json!({}));
    make(&mut s, "terminal", "SM-TB-25-2L", &[]);
    done(&mut s, "parts.find", json!({"scope": "mine", "kind": "terminal"}));
    let rows: Vec<String> = ["SM-TB-25-2L", "DL-2.5", "FT-4"]
        .iter()
        .map(|n| param(&s, n))
        .collect();
    done(&mut s, "parts.open", json!({"part": rows[0]}));
    done(&mut s, "parts.open", json!({"part": rows[1], "add": true}));
    done(&mut s, "parts.open", json!({"part": rows[2], "add": true}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "mech.mount_kind", "value": "ts35x7_5"}),
    );
    let save = || ew_viewmodel::actions::find("parts.save").expect("Save");
    assert!(save().enabled_now(&s).is_ok(), "the typed rail can be saved");
    assert_eq!(ew_viewmodel::status::waiting_text(&s), None);
    done(&mut s, "parts.save", json!({}));
    assert!(s.property_grid().card().is_none(), "nothing waits");
    assert_eq!(ew_viewmodel::status::waiting_text(&s), None);
    assert!(
        crate::common::toast(&s).starts_with("3 parts saved to My parts."),
        "{}",
        crate::common::toast(&s)
    );
    assert!(s.many_sheet().is_some_and(|m| !m.changed), "nothing waits");
    assert!(save().enabled_now(&s).is_err(), "nothing is left to save");
}

/// Every field that names another part offers the parts it can name: his cabinet's mounting plate offers his plate
/// (and no terminal), his terminal's Accessories row his end plate; chosen, it goes into the field by its number, with
/// its maker before it where another maker's part has that number, and the field takes each choice as it stands. A
/// terminal's sheet says under Technical data where its clamps' cross-sections are given.
#[test]
fn a_field_that_names_a_part_offers_the_parts_it_can_name() {
    let tmp = Tmp::new("retest-pickers");
    let mut s = with_my_parts(&tmp);
    new_project(&mut s, &tmp, "p.ew");
    done(&mut s, "parts.open", json!({}));
    make(&mut s, "plate", "SM-MP-7090", &[]);
    make(&mut s, "accessory", "SM-EP-25", &[]);
    for maker in ["Acme", "Borealis"] {
        make(&mut s, "accessory", "EP 9", &[("manufacturer", maker)]);
    }
    make(&mut s, "enclosure", "SM-WC-8010", &[]);
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("the cabinet");
    let plates: Vec<String> = open
        .offers("sections.enclosure.plate")
        .iter()
        .map(|(n, _)| n.clone())
        .collect();
    assert_eq!(
        plates.first().map(String::as_str),
        Some("SM-MP-7090"),
        "his plate first: {plates:?}"
    );
    assert!(!plates.iter().any(|p| p == "SM-EP-25"), "only plates: {plates:?}");
    done(
        &mut s,
        "parts.field",
        json!({"field": "sections.enclosure.plate", "value": plates[0]}),
    );
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("the cabinet");
    assert_eq!(open.sheet.text("sections.enclosure.plate"), "SM-MP-7090");
    done(&mut s, "parts.save", json!({}));
    make(&mut s, "terminal", "SM-TB-25-2L", &[]);
    done(&mut s, "parts.row", json!({"table": "accessories"}));
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("the terminal");
    let brought: Vec<&str> = open
        .offers("accessories[0].part")
        .iter()
        .map(|(n, _)| n.as_str())
        .collect();
    let his = ["SM-EP-25", "Acme EP 9", "Borealis EP 9"];
    assert!(
        his.iter().all(|n| brought[..his.len()].contains(n)),
        "his end plates first: {brought:?}"
    );
    assert!(
        ew_viewmodel::shell::parts::parts_place::group_note(
            ew_viewmodel::ew_api::part_fields::Group::Technical,
            &open.sheet
        )
        .is_some_and(|n| n.contains("Connection points")),
        "Technical data says where the clamps are given"
    );
    for chosen in his {
        done(
            &mut s,
            "parts.field",
            json!({"field": "accessories[0].part", "value": chosen}),
        );
    }
}

/// (c) A terminal made in the window without a width: its sheet names the assembly list among what it lacks, as the
/// cabinet's sheet names the layout. A ferrule brought in by a table without the cross-sections it takes: What was
/// read says that it lacks them as its sheet would; in the stock, first of its kind, the package names it as what the
/// wire list cannot choose.
#[test]
fn a_terminal_and_a_ferrule_say_what_the_lists_need_of_them() {
    let tmp = Tmp::new("retest-lists");
    let mut s = with_my_parts(&tmp);
    new_project(&mut s, &tmp, "p.ew");
    done(&mut s, "parts.open", json!({}));
    make(
        &mut s,
        "terminal",
        "SM-TB-25-2L",
        &[("mech.mount_kind", "ts35x7_5")],
    );
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("the saved terminal");
    let width = open
        .lacks
        .iter()
        .find(|l| l.feature == Feature::AssemblyList)
        .expect("the assembly list is named among what it lacks");
    assert!(
        width.fields.iter().any(|f| f.path == "mech.width"),
        "{:?}",
        width.fields
    );
    // A ferrule brought in by a table without its cross-sections.
    let table = tmp.0.join("ferrules.csv");
    std::fs::write(
        &table,
        "Maker;Part number;Kind;Description\nExample;FER-1.5-BK;ferrule;Ferrule 1.5 mm2, black\n",
    )
    .unwrap();
    done(&mut s, "parts.import", json!({"path": table.to_string_lossy()}));
    let set = s
        .parts_place()
        .and_then(|p| p.set.as_deref())
        .and_then(|s| s.set.as_ref())
        .expect("the set");
    assert!(set.rows.iter().any(|r| r.number == "FER-1.5-BK"), "the row");
    let shown = (s.parts_place().and_then(|p| p.set.as_deref())).expect("the set");
    let said: Vec<_> = (ew_viewmodel::shell::parts::what_was_read(shown).into_iter())
        .map(|l| l.text)
        .collect();
    let said = said.join(" ");
    assert!(
        said.contains("A ferrule without cross-sections is not chosen for any wire end."),
        "{said}"
    );
    s.shutdown();
    // The sample's wires, his ferrule first among the stock's ferrules.
    let mut s = tmp.sample_in(Mode::Gui, true, "907");
    done(&mut s, "parts.open", json!({}));
    make(&mut s, "ferrule", "FER-1.5-BK", &[]);
    done(&mut s, "parts.stock", json!({"op": "add"}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "package.export", json!({}));
    let lines: Vec<String> = match s.dialog() {
        Some(ew_viewmodel::shell::Dialog::Outputs(OutputsDialog::Package(d))) => d
            .rows
            .iter()
            .flat_map(|r| &r.lacks)
            .filter(|l| l.text.starts_with("FER-1.5-BK: "))
            .map(|l| format!("{} [{}]", l.text, l.action.1["field"]))
            .collect(),
        other => panic!("no Package… dialog: {other:?}"),
    };
    assert_eq!(
        lines,
        [
            "FER-1.5-BK: A ferrule without cross-sections is not chosen for any wire end. \
             [\"sections.ferrule.csa_min\"]"
        ]
    );
    s.shutdown();
}

/// A part opened lately is one row of the list: under Recently opened, and not again under its kind.
#[test]
fn a_part_opened_lately_is_one_row_of_the_list() {
    let tmp = Tmp::new("retest-recent");
    let mut s = with_my_parts(&tmp);
    new_project(&mut s, &tmp, "p.ew");
    done(&mut s, "parts.open", json!({}));
    make(&mut s, "accessory", "SM-EP-25", &[]);
    done(&mut s, "parts.find", json!({"scope": "mine"}));
    let place = s.parts_place().expect("Parts");
    let at = place
        .found
        .iter()
        .position(|f| f.offer.part_number == "SM-EP-25")
        .expect("his end plate in the list");
    let groups = place.list_groups();
    let shown: Vec<_> = groups
        .iter()
        .filter(|(_, rows, _)| rows.contains(&at))
        .map(|(g, _, _)| g.id().to_owned())
        .collect();
    assert_eq!(shown, ["recent"], "once, under Recently opened");
    // Among the starter's accessories, his end plate is left out of their rows and counted at their heading.
    done(&mut s, "parts.find", json!({"scope": "all"}));
    let place = s.parts_place().expect("Parts");
    let group = ew_viewmodel::shell::parts_place_state::ListGroup::Kind("accessory".to_owned());
    let (_, rows, _) = (place.list_groups().into_iter())
        .find(|(g, _, _)| *g == group)
        .expect("the accessories");
    let kind = place.found.iter().filter(|f| f.offer.kind == "accessory").count();
    assert_eq!(rows.len() + 1, kind, "his end plate stands under Recently opened");
    assert_eq!(
        place.group_count(&group, rows.len()),
        kind,
        "the heading counts the whole kind"
    );
}

/// Save of three terminals while the bottom dock holds Messages and History, Messages in front: Save saves in one step
/// and Parts stays, asking nothing (Save is the place's own). A command of the
/// project's window that changes what is in front (History) brings the window back.
#[test]
fn a_save_with_two_bottom_tabs_stays_in_parts() {
    use ew_viewmodel::layout::PaneKind;
    use ew_viewmodel::navigators::NavKind;
    let tmp = Tmp::new("retest-two-tabs");
    let mut s = with_my_parts(&tmp);
    new_project(&mut s, &tmp, "p.ew");
    let messages = PaneKind::Navigator(NavKind::Messages);
    done(&mut s, "messages.show", json!({"on": true}));
    done(&mut s, "history.show", json!({}));
    done(&mut s, "messages.show", json!({"on": true}));
    assert_eq!(
        s.layout().shown_in_place_of(messages),
        Some(messages),
        "Messages in front"
    );
    assert!(
        s.layout().panes().contains(&PaneKind::History),
        "History behind it"
    );
    done(&mut s, "parts.open", json!({}));
    for n in ["T-1", "T-2", "T-3"] {
        make(&mut s, "terminal", n, &[]);
    }
    done(&mut s, "parts.find", json!({"scope": "mine", "kind": "terminal"}));
    let rows: Vec<String> = ["T-1", "T-2", "T-3"].iter().map(|n| param(&s, n)).collect();
    done(&mut s, "parts.open", json!({"part": rows[0]}));
    done(&mut s, "parts.open", json!({"part": rows[1], "add": true}));
    done(&mut s, "parts.open", json!({"part": rows[2], "add": true}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "mech.mount_kind", "value": "ts35x7_5"}),
    );
    done(&mut s, "parts.save", json!({}));
    assert!(s.dialog().is_none(), "nothing asks to leave: {:?}", s.dialog());
    assert_eq!(s.screen(), ew_viewmodel::shell::Screen::Parts);
    assert!(
        s.property_grid().card().is_none(),
        "nothing waits beside the sheet"
    );
    done(&mut s, "history.show", json!({"on": true}));
    assert_eq!(s.screen(), ew_viewmodel::shell::Screen::Project, "History shows");
}

/// Under Incomplete a row says what its part lacks, each feature with its fields, its part's own lacks before those
/// every device of one's own shares (its clamps), and its line opens the sheet at the first field it names, ringed in its
/// group; a part he cannot edit opens where Make my own stands. Without Incomplete no row has the line.
#[test]
fn lacks_something_says_what_each_part_lacks_and_opens_it_there() {
    use ew_viewmodel::ew_api::part_fields::{Group, word};
    let tmp = Tmp::new("retest-lack-line");
    let mut s = with_my_parts(&tmp);
    new_project(&mut s, &tmp, "p.ew");
    done(&mut s, "parts.open", json!({}));
    // A device for a door cut-out with what it is, without its sizes and its holes.
    done(&mut s, "parts.new", json!({"start": "device"}));
    done(&mut s, "parts.row", json!({"table": "pieces"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "SM-PB-1"),
        ("pieces[0].what", "ew.fn.contact-no"),
        ("pieces[0].pins", "13, 14"),
        ("mech.mount_kind", "door_cutout"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.find", json!({"scope": "all"}));
    let place = s.parts_place().expect("Parts");
    let row = (place.found.iter())
        .find(|f| f.offer.part_number == "SM-PB-1")
        .expect("his part");
    assert_eq!(place.lack_line(row), None, "no line without Incomplete");
    done(&mut s, "parts.find", json!({"scope": "all", "lacking": true}));
    let place = s.parts_place().expect("Parts");
    let row = (place.found.iter())
        .find(|f| f.offer.part_number == "SM-PB-1")
        .expect("his part lacks something");
    // It lacks its holes for the hole table, its sizes for the cabinet's features and its clamps, among more than two
    // features: the line names two, the hole table among them, each with its fields, then how many more; the clamps
    // every device of his lacks stand among those.
    let features: Vec<Feature> = (row.lacks.iter())
        .filter(|l| l.is_warning())
        .map(|l| l.feature)
        .collect();
    assert!(
        [Feature::Footprint, Feature::HoleTable, Feature::ClampFit]
            .iter()
            .all(|f| features.contains(f)),
        "{features:?}"
    );
    let line = place.lack_line(row).expect("its line");
    let named = |f: Feature| {
        line.items
            .contains(&format!("{}: ", ew_viewmodel::strings::render(&word(f.word()))))
    };
    assert!(named(Feature::HoleTable) && !named(Feature::ClampFit), "{line:?}");
    assert!(
        line.more
            .as_ref()
            .is_some_and(|m| m.starts_with("and ") && m.ends_with(" more")),
        "{line:?}"
    );
    let field = line.field.expect("his own part opens at its field");
    let group = Group::of(field);
    let part = row.param();
    done(&mut s, "parts.open", json!({"part": part, "field": field}));
    let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("the sheet");
    assert_eq!((open.group, open.field), (group, Some(field)));
    // An accessory for a door cut-out has no clamps: it lacks its width first, and the line opens the cabinet's group at
    // the width.
    make(
        &mut s,
        "accessory",
        "SM-BOX-1",
        &[("mech.mount_kind", "door_cutout")],
    );
    done(&mut s, "parts.find", json!({"scope": "all", "lacking": true}));
    let place = s.parts_place().unwrap();
    let row = (place.found.iter())
        .find(|f| f.offer.part_number == "SM-BOX-1")
        .expect("the box lacks something");
    let line = place.lack_line(row).expect("its line");
    assert!(line.items.contains("width"), "{line:?}");
    let field = line.field;
    let part = row.param();
    done(&mut s, "parts.open", json!({"part": part, "field": field}));
    let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("the sheet");
    assert_eq!(
        (open.group, open.field),
        (Some(Group::Cabinet), Some("mech.width"))
    );
    // A part of a library he cannot edit: its line opens it without a field, where Make my own stands.
    let place = s.parts_place().unwrap();
    let line = (place.found.iter())
        .filter(|f| matches!(f.lives, ew_viewmodel::ew_api::parts::Lives::NotMine { .. }))
        .find_map(|row| place.lack_line(row))
        .expect("a starter part that lacks something");
    assert_eq!(line.field, None);
}

/// The Workshop stock tab is not narrowed by the list's search, Kind, Manufacturer or Incomplete, and a part moved up
/// goes to its place in the stock itself: the third marker moved up stands second.
#[test]
fn the_stock_tab_is_not_narrowed_and_moves_by_the_stock() {
    let tmp = Tmp::new("retest-stock-filters");
    let mut s = with_my_parts(&tmp);
    new_project(&mut s, &tmp, "p.ew");
    done(&mut s, "parts.open", json!({}));
    done(&mut s, "parts.stock", json!({}));
    let markers = stock_of(&s, "marker");
    assert!(markers.len() >= 3, "the generic stock's markers: {markers:?}");
    for filter in [
        json!({"text": "line"}),
        json!({"kind": "ferrule"}),
        json!({"maker": "Nobody"}),
        json!({"lacking": true}),
    ] {
        done(&mut s, "parts.find", filter.clone());
        assert_eq!(stock_of(&s, "marker"), markers, "{filter} narrows nothing");
    }
    // Up on the third marker, by its place in the stock.
    let third = (s.parts_place().unwrap().found.iter())
        .find(|f| f.offer.part_number == markers[2])
        .map(|f| (f.param(), f.copy))
        .expect("the third marker");
    let (place, of) = s.stock_place_of(third.1).expect("in the stock");
    assert_eq!((place, of), (3, markers.len()));
    done(
        &mut s,
        "parts.stock",
        json!({"op": "move", "part": third.0, "to": place - 1}),
    );
    let mut moved = markers.clone();
    moved.swap(1, 2);
    assert_eq!(stock_of(&s, "marker"), moved);
    // Back on In this project, the search typed stands as it was.
    done(&mut s, "parts.find", json!({"scope": "project"}));
    assert_eq!(s.parts_place().unwrap().query, "line");
}

/// The order list's toast where parts have no order number offers Parts on In this project, narrowed by Lacks
/// something to the one thing it lacks, the order number, with the first such part open at its Order number; a click
/// on the narrowed chip takes it off. The part without one is made and placed here.
#[test]
fn the_order_lists_toast_opens_parts_on_the_parts_without_an_order_number() {
    use ew_viewmodel::ew_api::parts::Lacking;
    let tmp = Tmp::new("retest-order-toast");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    done(&mut s, "parts.new", json!({"start": "device"}));
    done(&mut s, "parts.row", json!({"table": "pieces"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "OWN-NO-ORDER"),
        ("pieces[0].what", "ew.fn.contact-no"),
        ("pieces[0].pins", "13, 14"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    while s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "OWN-NO-ORDER"}));
    done(&mut s, "cursor.set", json!({"x_mm": 100.0, "y_mm": 100.0}));
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "lists.order", json!({}));
    let toast = s.toast().cloned().expect("the order list's toast");
    assert!(toast.actions().contains(&"parts"), "{:?}", toast.actions());
    done(
        &mut s,
        "notifications.run",
        json!({"entry": toast.serial, "action": "parts"}),
    );
    let place = s.parts_place().expect("Parts");
    assert_eq!(place.scope, PartScope::Project);
    assert!(
        matches!(place.lacking, Lacking::Field(f) if f.path == "order_number"),
        "{:?}",
        place.lacking
    );
    assert!(
        place.found.iter().any(|f| f.offer.part_number == "OWN-NO-ORDER"),
        "the part made here is among them"
    );
    let open = place.sheet.as_ref().expect("the first of them open");
    assert_eq!(open.field, Some("order_number"));
    assert_eq!(open.sheet.text("order_number"), "", "it lacks the order number");
    // The narrowed chip is Incomplete's: a click takes it off.
    done(&mut s, "parts.find", json!({"lacking": false}));
    assert_eq!(s.parts_place().unwrap().lacking, Lacking::Off);
}

/// A wire of a table that has its colour and no column for its cross-section: What was read names the field he has to
/// give by its word, and no column, as the file has none.
#[test]
fn a_row_refused_at_a_field_without_a_column_names_the_field_by_its_word() {
    let tmp = Tmp::new("retest-no-column");
    let mut s = with_my_parts(&tmp);
    new_project(&mut s, &tmp, "p.ew");
    let table = tmp.0.join("wires.csv");
    std::fs::write(&table, "Maker;Part number;Kind;Colour\nExample;W-BU;wire;BU\n").unwrap();
    done(&mut s, "parts.open", json!({}));
    done(&mut s, "parts.import", json!({"path": table.to_string_lossy()}));
    let shown = (s.parts_place().and_then(|p| p.set.as_deref())).expect("the set");
    let said: Vec<_> = (ew_viewmodel::shell::parts::what_was_read(shown).into_iter())
        .map(|l| l.text)
        .collect();
    assert_eq!(
        said,
        [
            "Row 2 cannot be imported: Cross-section: Enter cross-section too. The part cannot be saved with only the other values."
        ]
    );
    s.shutdown();
}
