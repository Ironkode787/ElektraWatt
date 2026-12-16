// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A strip's accessories in the window (doc 16 §5.2), headless on copies of the sample with a bridge part imported:
//! the row menus of an accessory of the strip's own and of one its terminals' parts bring, each item one undo step;
//! an end bracket of one's own chosen on an End bracket row; Properties' Accessories row; and Parts' Show where it is
//! used and Replace in this project….

use crate::common;

use common::{Tmp, done, strip_at, strip_column, strip_row};
use ew_viewmodel::command_bar::navigator_row_menu;
use ew_viewmodel::navigators::{NavKind, NavNode, NavRole};
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::{Value, json};

fn steps(s: &ShellModel) -> usize {
    s.recorded_commands().len()
}

/// A writable copy of the sample on folio 102 with the bridge part imported.
fn sample(tmp: &Tmp) -> ShellModel {
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    common::import_parts(&mut s, tmp, common::ACCESSORY_PARTS);
    s
}

/// [`sample`] with the strip editor open on -X1021.
fn editor(tmp: &Tmp) -> ShellModel {
    let mut s = sample(tmp);
    done(&mut s, "strip.edit", json!({"strip": "-X1021"}));
    s
}

fn node(s: &ShellModel, kind: NavKind, key: &str) -> NavNode {
    s.nav(kind)
        .and_then(|n| n.node_of(key))
        .map(|(_, n)| n.clone())
        .unwrap_or_else(|| panic!("no row {key}"))
}

/// The row menu of the strips table's row `key`: (action, parameters).
fn menu(s: &ShellModel, key: &str) -> Vec<(&'static str, Value)> {
    navigator_row_menu(s, NavKind::Strips, &node(s, NavKind::Strips, key))
        .into_iter()
        .map(|i| (i.id, i.params))
        .collect()
}

fn ids(menu: &[(&'static str, Value)]) -> Vec<&'static str> {
    menu.iter().map(|(id, _)| *id).collect()
}

/// The strips table's rows of what the terminals' parts bring and the rail gives (`derived:`), on show: (key,
/// label, Part cell, badges).
fn derived(s: &ShellModel) -> Vec<(String, String, String, Vec<String>)> {
    let n = s.nav(NavKind::Strips).expect("the strips navigator");
    let t = n.table().expect("its table");
    let part = t.columns.iter().position(|c| c.key == "part").expect("Part");
    n.visible()
        .iter()
        .map(|r| &t.nodes[r.node as usize])
        .filter(|n| n.key.contains("/derived:"))
        .map(|n| {
            (
                n.key.clone(),
                n.label.clone(),
                n.cells[part].clone(),
                n.badges.clone(),
            )
        })
        .collect()
}

/// The Part cell of the own row at Pos `pos`.
fn part_at(s: &ShellModel, pos: &str) -> String {
    let key = strip_row(s, "Pos", pos);
    strip_column(s, "Part")
        .into_iter()
        .find(|(k, _)| *k == key)
        .expect("the row")
        .1
}

fn has_pos(s: &ShellModel, pos: &str) -> bool {
    strip_column(s, "Pos").iter().any(|(_, p)| p == pos)
}

/// Rule 6: an end plate added after terminal 3 (Pos 3.1) offers Replace part…, Move up, Move down, Take off and Add
/// accessory after…; Move down and Move up pass one terminal, Replace part takes the part picked, Take off removes it;
/// each one undo step.
#[test]
fn an_own_accessory_rows_menu_does_each_thing_in_one_step() {
    let tmp = Tmp::new("strip-acc-own-menu");
    let mut s = editor(&tmp);
    let k3 = strip_row(&s, "Terminal", "3");
    strip_at(&mut s, &k3);
    done(&mut s, "strip.add_accessory", json!({}));
    let own = strip_row(&s, "Pos", "3.1");
    let items = menu(&s, &own);
    for id in [
        "part.choose",
        "strip.move_up",
        "strip.move_down",
        "strip.take_off",
        "strip.add_accessory",
    ] {
        assert!(ids(&items).contains(&id), "{id}: {items:?}");
    }
    assert!(!ids(&items).contains(&"strip.take_again"), "{items:?}");

    for (step, lands) in [("strip.move_down", "4.1"), ("strip.move_up", "2.1")] {
        strip_at(&mut s, &own);
        let n = steps(&s);
        done(&mut s, step, json!({}));
        assert_eq!(steps(&s), n + 1, "move {step}: one step");
        assert!(has_pos(&s, lands) && !has_pos(&s, "3.1"), "move {step}");
        done(&mut s, "edit.undo", json!({}));
        assert!(has_pos(&s, "3.1") && !has_pos(&s, lands), "move {step}: undone");
    }

    strip_at(&mut s, &own);
    let n = steps(&s);
    done(&mut s, "part.choose", json!({"target": "accessory_part"}));
    done(&mut s, "part.pick", json!({"part": "BRIDGE-1"}));
    assert_eq!(steps(&s), n + 1, "Replace part: one step");
    assert_eq!(part_at(&s, "3.1"), "BRIDGE-1");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(part_at(&s, "3.1"), "EW-GEN-EP-1");

    strip_at(&mut s, &own);
    let n = steps(&s);
    done(&mut s, "strip.take_off", json!({}));
    assert_eq!(steps(&s), n + 1, "Take off: one step");
    assert!(!has_pos(&s, "3.1"));
    done(&mut s, "edit.undo", json!({}));
    assert!(has_pos(&s, "3.1"));
    s.shutdown();
}

/// Rule 7: the end plate -X1021's terminals bring offers Replace part…, Leave off and Add accessory after…, no move;
/// Leave off keeps its row, marked left off, which then offers Take again; each one undo step.
#[test]
fn a_derived_rows_menu_leaves_it_off_and_takes_it_again() {
    let tmp = Tmp::new("strip-acc-derived-menu");
    let mut s = editor(&tmp);
    let plate = derived(&s)
        .into_iter()
        .find(|(_, label, _, _)| label == "End plate")
        .expect("the end plate the terminals bring")
        .0;
    let items = menu(&s, &plate);
    for id in ["part.choose", "strip.take_off", "strip.add_accessory"] {
        assert!(ids(&items).contains(&id), "{id}: {items:?}");
    }
    for id in ["strip.move_up", "strip.move_down", "strip.take_again"] {
        assert!(!ids(&items).contains(&id), "{id}: {items:?}");
    }
    strip_at(&mut s, &plate);
    let n = steps(&s);
    done(&mut s, "strip.take_off", json!({}));
    assert_eq!(steps(&s), n + 1, "Leave off: one step");
    let row = |s: &ShellModel| {
        derived(s)
            .into_iter()
            .find(|(_, label, _, _)| label == "End plate")
            .expect("the row stays")
    };
    assert!(!row(&s).3.is_empty(), "marked left off: {:?}", row(&s));
    let left = row(&s).0;
    let items = menu(&s, &left);
    assert!(ids(&items).contains(&"strip.take_again"), "{items:?}");
    strip_at(&mut s, &left);
    done(&mut s, "strip.take_again", json!({}));
    assert_eq!(steps(&s), n + 2, "Take again: one step");
    assert!(row(&s).3.is_empty(), "{:?}", row(&s));
    s.shutdown();
}

/// His own part: an end bracket made from the starter's in Parts, chosen on -X1021's End bracket row (Replace part…),
/// is both bracket rows' part, chosen for the strip, in one step.
#[test]
fn an_end_bracket_of_ones_own_is_chosen_on_the_bracket_row() {
    let tmp = Tmp::new("strip-acc-own-bracket");
    let mut s = sample(&tmp);
    common::own_of(&mut s, "EW-GEN-EB-1", "OWN-EB-8");
    done(&mut s, "strip.edit", json!({"strip": "-X1021"}));
    let bracket = derived(&s)
        .into_iter()
        .find(|(_, label, _, _)| label == "End bracket")
        .expect("an End bracket row")
        .0;
    assert!(ids(&menu(&s, &bracket)).contains(&"part.choose"));
    strip_at(&mut s, &bracket);
    let n = steps(&s);
    done(&mut s, "part.choose", json!({"target": "accessory_part"}));
    done(&mut s, "part.pick", json!({"part": "OWN-EB-8"}));
    assert_eq!(steps(&s), n + 1, "one step");
    let brackets: Vec<String> = derived(&s)
        .into_iter()
        .filter(|(_, label, _, _)| label == "End bracket")
        .map(|(_, _, part, _)| part)
        .collect();
    assert_eq!(brackets, ["OWN-EB-8", "OWN-EB-8"]);
    let d = s.describe();
    assert_eq!(d.matches("chosen for -X1021").count(), 2, "{d}");
    s.shutdown();
}

/// Rule 8: Properties' Accessories row of -X1021 reads what it carries by kind, in en-GB and nl-NL, as a link that
/// opens the strips table on the strip with the cursor on its first accessory row.
#[test]
fn properties_accessories_row_counts_by_kind_and_opens_the_strip() {
    let tmp = Tmp::new("strip-acc-props");
    let mut s = sample(&tmp);
    done(&mut s, "select.set", json!({"refs": ["tag:-X1021"]}));
    let link = |s: &ShellModel| {
        let sheet = s.property_grid().sheet().expect("a sheet");
        sheet
            .sections
            .iter()
            .flat_map(|x| &x.rows)
            .find(|r| r.path == "strip.accessories")
            .and_then(|r| r.link.clone())
            .expect("the Accessories row's link")
    };
    let words = ew_viewmodel::strings::render(&link(&s).label);
    assert!(
        words.contains(" end bracket") && words.ends_with(" · 1 end plate"),
        "{words}"
    );
    done(&mut s, "view.language", json!({"value": "nl"}));
    let dutch = ew_viewmodel::strings::render(&link(&s).label);
    assert!(
        dutch.contains(" eindsteun") && dutch.ends_with(" · 1 eindplaat"),
        "{dutch}"
    );
    done(&mut s, "view.language", json!({"value": "en"}));
    for (action, params) in link(&s).actions {
        done(&mut s, action, params);
    }
    let header = common::lines_with(&s, "navigator \"Terminal strips\"");
    assert!(header[0].contains("filter \"strip:-X1021\""), "{header:?}");
    let n = s.nav(NavKind::Strips).expect("open");
    let t = n.table().expect("table mode");
    let first = n
        .visible()
        .iter()
        .map(|r| &t.nodes[r.node as usize])
        .find(|n| n.role == NavRole::Accessory)
        .map(|n| n.key.clone());
    assert_eq!(n.cursor_key(), first);
    s.shutdown();
}

/// Rule 9: Parts' row of the end plate the strips carry offers Show where it is used and Replace in this project…;
/// the replace shows a card first, then changes every strip that carries it in one step.
#[test]
fn replace_in_this_project_changes_every_strip_that_carries_it_in_one_step() {
    let tmp = Tmp::new("strip-acc-replace-all");
    let mut s = sample(&tmp);
    let carried = |s: &mut ShellModel, number: &str| {
        done(s, "navigator.show", json!({"kind": "strips"}));
        done(s, "navigator.table", json!({"kind": "strips", "on": true}));
        done(s, "navigator.filter", json!({"kind": "strips", "text": ""}));
        let t = s.nav(NavKind::Strips).and_then(|n| n.table()).expect("the table");
        let part = t.columns.iter().position(|c| c.key == "part").expect("Part");
        (t.nodes.iter())
            .filter(|n| n.role == NavRole::Accessory && n.cells.get(part).is_some_and(|c| c == number))
            .count()
    };
    let before = carried(&mut s, "EW-GEN-EP-1");
    assert!(before >= 2, "the sample's strips carry it: {before}");
    done(&mut s, "navigator.show", json!({"kind": "parts"}));
    let row = s
        .nav(NavKind::Parts)
        .and_then(|n| n.table())
        .and_then(|t| {
            t.nodes
                .iter()
                .find(|n| n.role == NavRole::Part && n.label == "EW-GEN-EP-1")
                .cloned()
        })
        .expect("the end plate's row");
    let items: Vec<(&str, Value)> = navigator_row_menu(&s, NavKind::Parts, &row)
        .into_iter()
        .map(|i| (i.id, i.params))
        .collect();
    assert!(
        items.contains(&("strip.edit", json!({"part": "EW-GEN-EP-1"}))),
        "Show where it is used: {items:?}"
    );
    let replace = items
        .iter()
        .find(|(id, _)| *id == "part.replace")
        .cloned()
        .expect("Replace in this project…");
    let n = steps(&s);
    done(&mut s, replace.0, replace.1);
    done(&mut s, "part.pick", json!({"part": "BRIDGE-1"}));
    assert_eq!(steps(&s), n, "a card first");
    assert!(s.property_grid().card().is_some(), "the card lists the strips");
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(steps(&s), n + 1, "one step");
    assert_eq!(carried(&mut s, "EW-GEN-EP-1"), 0);
    assert_eq!(carried(&mut s, "BRIDGE-1"), before);
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(carried(&mut s, "EW-GEN-EP-1"), before, "one undo step");
    s.shutdown();
}

/// Show where it is used of an accessory part of his own whose number holds spaces (`EP 9 X`): the strips table shows
/// that part's rows and no other, filtered on the whole number.
#[test]
fn where_used_of_a_part_number_with_spaces_shows_its_rows() {
    let tmp = Tmp::new("strip-acc-space");
    let mut s = sample(&tmp);
    common::own_of(&mut s, "EW-GEN-EP-1", "EP 9 X");
    done(&mut s, "strip.edit", json!({"strip": "-X1021"}));
    done(
        &mut s,
        "strip.add_accessory",
        json!({"kind": "end_plate", "part": "EP 9 X", "after": "3"}),
    );
    done(&mut s, "navigator.show", json!({"kind": "parts"}));
    done(&mut s, "strip.edit", json!({"part": "EP 9 X"}));
    let parts = common::strip_texts(&s, "Part");
    assert!(
        !parts.is_empty() && parts.iter().all(|p| p == "EP 9 X"),
        "{parts:?}"
    );
    s.shutdown();
}

/// Add accessory of an end plate after terminal 3 of -X1021 makes the strip longer: its toast says what that pushes
/// along the rail and the ways that no longer hold (Replace's reading, `Session::layout_plan`), and its Undo names
/// the step Add accessory, not its command's Set property.
#[test]
fn add_accessory_says_what_it_pushes_and_its_undo_names_it() {
    let tmp = Tmp::new("strip-acc-follows");
    let mut s = sample(&tmp);
    done(&mut s, "strip.edit", json!({"strip": "-X1021"}));
    done(
        &mut s,
        "strip.add_accessory",
        json!({"kind": "end_plate", "part": "EW-GEN-EP-1", "after": "3"}),
    );
    let said = common::toast(&s);
    assert!(
        said.starts_with("Added end plate EW-GEN-EP-1 after terminal 3 of -X1021.")
            && said.contains("-102Q1")
            && said.contains("along their rail, to make room."),
        "{said}"
    );
    done(&mut s, "edit.undo", json!({}));
    assert!(
        common::toast(&s).starts_with("Undone: Add accessory"),
        "{}",
        common::toast(&s)
    );
    s.shutdown();
}

/// Replace part… on an End bracket row of -X1021 with an end bracket of his own of 13.7 mm: What follows says before
/// it that the wider brackets overlap their neighbours, as the check then reports; the toast says it again, and the
/// Undo names the step Replace part.
#[test]
fn replace_part_on_a_bracket_row_says_the_overlap_before_it() {
    let tmp = Tmp::new("strip-acc-bracket-follows");
    let mut s = sample(&tmp);
    done(&mut s, "parts.open", json!({"part": "EW-GEN-EB-1"}));
    done(&mut s, "parts.own", json!({}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "OWN-EB-13.7"),
        ("mech.width", "13.7"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "strip.edit", json!({"strip": "-X1021"}));
    let bracket = derived(&s)
        .into_iter()
        .find(|(_, label, _, _)| label == "End bracket")
        .expect("an End bracket row")
        .0;
    strip_at(&mut s, &bracket);
    done(&mut s, "part.choose", json!({"target": "accessory_part"}));
    done(
        &mut s,
        "part.search",
        json!({"text": "OWN-EB-13.7", "fits": false}),
    );
    let index = match s.dialog() {
        Some(ew_viewmodel::shell::Dialog::Parts(
            ew_viewmodel::shell::parts::dialogs::PartsDialog::PartChoose(c),
        )) => (c.offers.iter())
            .position(|o| o.part_number == "OWN-EB-13.7")
            .expect("his bracket offered"),
        other => panic!("the part dialog: {other:?}"),
    };
    done(&mut s, "part.search", json!({"row": index + 1}));
    let words = s.part_replace_words(index).expect("what follows");
    assert!(
        words
            .layout
            .iter()
            .any(|l| l.marked && l.text.contains(" overlaps ")),
        "{:?}",
        words.layout
    );
    done(&mut s, "part.pick", json!({"part": "OWN-EB-13.7"}));
    let said = common::toast(&s);
    assert!(
        said.starts_with("Replaced the end bracket of -X1021 with OWN-EB-13.7. ")
            && said.contains(" overlaps "),
        "{said}"
    );
    done(&mut s, "edit.undo", json!({}));
    assert!(
        common::toast(&s).starts_with("Undone: Replace part"),
        "{}",
        common::toast(&s)
    );
    s.shutdown();
}

/// Add accessory's form in the window (doc 16 §5.2): with a cover of his own, Part for a cover offers it first and
/// takes it; the bridge that says no kind stands under "Kind not said" and is not the default; his end plate and the
/// starter's are not offered for a cover. With no partition plate in Parts, Part has no default and points to the
/// parts under Kind not said, and OK without a choice is refused asking for a part, nothing added.
#[test]
fn add_accessorys_form_offers_the_kind_first_and_says_when_there_is_none() {
    let tmp = Tmp::new("strip-acc-form-kind");
    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    common::import_parts(&mut s, &tmp, common::ACCESSORY_PARTS);
    for (number, kind) in [("OWN-COV-1", "cover"), ("OWN-EP-9", "end_plate")] {
        done(&mut s, "parts.open", json!({"part": "EW-GEN-EP-1"}));
        done(&mut s, "parts.own", json!({}));
        for (field, value) in [
            ("manufacturer", "Example"),
            ("part_number", number),
            ("accessory_kind", kind),
        ] {
            done(&mut s, "parts.field", json!({"field": field, "value": value}));
        }
        done(&mut s, "parts.save", json!({}));
        done(&mut s, "parts.back", json!({}));
    }
    done(&mut s, "strip.edit", json!({"strip": "-X1021"}));
    done(&mut s, "strip.add_accessory", json!({}));
    s.set_form_field("kind", "cover");
    let f = common::form(&s);
    let part = f.fields.iter().find(|f| f.name == "part").expect("Part");
    let words: Vec<&str> = part.options.iter().map(|(_, w)| w.as_str()).collect();
    assert!(
        words.first().is_some_and(|w| w.starts_with("OWN-COV-1")),
        "{words:?}"
    );
    assert_eq!(part.value, part.options[0].0, "his cover is the default");
    assert_eq!(s.form_option_heading(&f, "part", &part.options[0].0), None);
    let bridge = (part.options.iter())
        .find(|(_, w)| w.starts_with("BRIDGE-1"))
        .expect("the bridge, which says no kind");
    assert_eq!(
        s.form_option_heading(&f, "part", &bridge.0).as_deref(),
        Some("Kind not said")
    );
    assert!(
        !words
            .iter()
            .any(|w| w.starts_with("OWN-EP-9") || w.starts_with("EW-GEN-EP-")),
        "{words:?}"
    );
    assert_eq!(s.form_note(&f, "part"), None);
    s.set_form_field("kind", "partition");
    let f = common::form(&s);
    let part = f.fields.iter().find(|f| f.name == "part").expect("Part");
    assert_eq!(part.value, "", "no default");
    assert!(
        part.options.iter().any(|(v, _)| *v == bridge.0),
        "the bridge is still offered"
    );
    // Parts holds the bridge, which says no kind: the line never denies it.
    let none = "No part in Parts says it is a partition plate. Choose one under Kind not said, or set its Accessory \
                kind in Parts.";
    assert_eq!(s.form_note(&f, "part").as_deref(), Some(none));
    let n = steps(&s);
    let out = s.submit_form();
    assert!(
        format!("{out:?}").contains("No part in Parts says it is a partition plate. Name a part"),
        "{out:?}"
    );
    assert_eq!(steps(&s), n, "nothing added");
    s.shutdown();
}

/// Replace part… on an end plate row by the number of a cover of his own, which its list does not offer: refused in
/// the words of the chooser's rule, nothing changed.
#[test]
fn replace_part_by_the_number_of_another_kind_is_refused() {
    let tmp = Tmp::new("strip-acc-other-kind");
    let mut s = sample(&tmp);
    done(&mut s, "parts.open", json!({"part": "EW-GEN-EP-1"}));
    done(&mut s, "parts.own", json!({}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "RV-CV-2"),
        ("accessory_kind", "cover"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "strip.edit", json!({"strip": "-X1021"}));
    done(
        &mut s,
        "strip.add_accessory",
        json!({"kind": "end_plate", "part": "EW-GEN-EP-1", "after": "3"}),
    );
    let row = strip_row(&s, "Pos", "3.1");
    strip_at(&mut s, &row);
    done(&mut s, "part.choose", json!({"target": "accessory_part"}));
    let n = steps(&s);
    match s.dispatch("part.pick", &json!({"part": "RV-CV-2"})) {
        ew_viewmodel::shell::Outcome::Failed { message } => {
            assert!(
                message.contains("RV-CV-2 is a cover, not an end plate."),
                "{message}"
            )
        }
        other => panic!("refused: {other:?}"),
    }
    assert_eq!(steps(&s), n, "nothing changed");
    assert_eq!(part_at(&s, "3.1"), "EW-GEN-EP-1");
    s.shutdown();
}
