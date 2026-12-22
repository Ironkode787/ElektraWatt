// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Move layout to another location… (doc 12 §2.2) where the cabinet is: the location's row, the layout page's row and
//! its background each open the same form with the layout filled in; New location makes the node and moves the layout
//! in one undo step named as the move, Cancel takes the node back; the card says what prints otherwise; Merge into… shows its card
//! before Apply; the refusals change nothing; his own enclosure moves whole.

use crate::common::{Tmp, done, form};

use ew_api::output::Uuid;
use ew_viewmodel::command_bar::{MenuSpot, canvas_menu, navigator_row_menu, pages_tree_menu};
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::json;

/// The project as the shell has it now: saved, and read from its folder.
fn saved(s: &mut ShellModel, tmp: &Tmp) -> ew_api::Session {
    done(s, "file.save", json!({}));
    ew_api::Session::open_read_only(&tmp.sample_copy(), "test")
        .expect("the saved copy")
        .0
}

/// The sample's one layout space, of +CAB, and its location.
fn cab_space(session: &ew_api::Session) -> (Uuid, Uuid) {
    let (space, _, location) = session
        .layout_spaces()
        .into_iter()
        .next()
        .expect("the sample's layout");
    (space, location.expect("its location"))
}

/// The location node coded `code`, if the project has one.
fn location(session: &ew_api::Session, code: &str) -> Option<Uuid> {
    (session.structure_nodes(ew_api::Aspect::Location).into_iter())
        .find(|n| n.designation == format!("+{code}"))
        .map(|n| n.id)
}

/// The location the layout space `space` lays out.
fn space_location(session: &ew_api::Session, space: Uuid) -> Option<Uuid> {
    (session.layout_spaces().into_iter())
        .find(|(id, _, _)| *id == space)?
        .2
}

/// Every placement of the panel page shown with its pose and footprint.
fn placements(s: &ShellModel) -> Vec<(Uuid, (i64, i64, u8), String)> {
    let panel = s.panel_tables().expect("a panel page");
    let mut out: Vec<_> = (panel.placements.iter())
        .map(|p| (p.id, p.pose, format!("{:?}", p.footprint)))
        .collect();
    out.sort();
    out
}

/// The menu entry of Move layout to another location… among `items`, by its parameters.
fn move_entry(items: &[ew_viewmodel::actions::ActionItem]) -> Option<serde_json::Value> {
    (items.iter())
        .find(|i| i.id == "structure.move_layout")
        .map(|i| i.params.clone())
}

/// The location's row, the layout page's row and the layout page's background each offer Move layout to another
/// location… with the layout filled in, and the entry opens the one form with it; New location, typed, makes the node
/// under the old one's parent and moves the layout there; the card says what prints otherwise; Apply's toast names the
/// move, its placements stand where they stood, and one Undo takes back the move and the node.
#[test]
fn the_cabinet_offers_its_move_and_a_new_location_is_one_undo_step() {
    let tmp = Tmp::new("move-layout-doors");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    let (space, old) = cab_space(&saved(&mut s, &tmp));
    let filled = json!({ "space": space.to_string() });

    done(&mut s, "structure.show", json!({}));
    let _ = s.shown_rows(NavKind::Structure);
    let table = s
        .nav(NavKind::Structure)
        .and_then(|n| n.table())
        .expect("Project structure");
    let row = (table.nodes.iter())
        .find(|n| n.role == NavRole::StructureNode && n.records.first() == Some(&old))
        .cloned()
        .expect("the +CAB row");
    let on_location = navigator_row_menu(&s, NavKind::Structure, &row);
    assert_eq!(
        move_entry(&on_location),
        Some(filled.clone()),
        "the location's row"
    );
    let page = (s.shown_rows(NavKind::Pages).into_iter())
        .find(|r| r.role == NavRole::Page.word() && r.label.starts_with("902"))
        .expect("the layout page's row");
    assert_eq!(
        move_entry(&pages_tree_menu(&s, &page)),
        Some(filled.clone()),
        "the page's row"
    );
    let background = canvas_menu(&s, MenuSpot::Sheet, None);
    assert_eq!(
        move_entry(&background),
        Some(filled.clone()),
        "the layout's background"
    );
    // A schematic page's row does not offer it.
    let schematic = (s.shown_rows(NavKind::Pages).into_iter())
        .find(|r| r.role == NavRole::Page.word() && r.label.starts_with("101"))
        .expect("a schematic page's row");
    assert_eq!(move_entry(&pages_tree_menu(&s, &schematic)), None);

    // The form: the layout filled in, the locations without a layout, New location last; its code under it.
    let before = placements(&s);
    let rev = s.revision();
    done(&mut s, "structure.move_layout", filled);
    let f = form(&s);
    assert_eq!(f.action, "structure.move_layout");
    assert_eq!(f.fields[0].value, space.to_string());
    let to = &f.fields[1];
    assert!(
        !to.options.iter().any(|(v, _)| *v == old.to_string()),
        "{:?}",
        to.options
    );
    assert_eq!(to.options.last().map(|(_, l)| l.as_str()), Some("New location"));
    let new = to.options.last().map(|(v, _)| v.clone()).unwrap_or_default();
    s.set_form_field("location", &new);
    assert!(
        form(&s).fields.iter().any(|f| f.name == "new_location"),
        "the code's field comes"
    );
    s.set_form_field("new_location", "CAB2");
    assert!(matches!(s.submit_form(), Outcome::Done));

    // The node is made at once; the move waits on its card, which says what prints otherwise.
    let notices = s.preview_pane().notice_words();
    let session = saved(&mut s, &tmp);
    let made = location(&session, "CAB2").expect("+CAB2 made");
    let parent_of = |id: Uuid| {
        let q = session.query();
        q.structure_nodes()
            .iter()
            .find(|(n, _)| n.as_uuid() == id)
            .and_then(|(_, n)| n.parent)
    };
    assert_eq!(parent_of(made), parent_of(old), "under the old one's parent");
    assert_eq!(
        space_location(&session, space),
        Some(old),
        "nothing moves before Apply"
    );
    let at = notices
        .iter()
        .position(|n| n == "What prints otherwise")
        .expect("the section");
    let prints = &notices[at + 1..];
    assert!(
        prints
            .iter()
            .any(|n| n.starts_with("Pages ") && n.ends_with(" print +CAB2 in the title block's location.")),
        "{notices:?}"
    );
    assert!(
        prints
            .iter()
            .any(|n| n.ends_with(" print +CAB2 where their tag prints its location.")),
        "{notices:?}"
    );
    // Every page and device of +CAB goes along: it is left empty, and may go.
    assert_eq!(
        prints.last().map(String::as_str),
        Some("+CAB is left without devices or pages; delete it on its row when you like.")
    );

    done(&mut s, "preview.apply", json!({}));
    assert_eq!(
        s.toast().map(|t| t.text.clone()).as_deref(),
        Some("Moved the layout of +CAB to +CAB2.")
    );
    assert_eq!(space_location(&saved(&mut s, &tmp), space), Some(made));
    assert_eq!(placements(&s), before, "the placements stand where they stood");

    // One Undo: the layout back at +CAB, +CAB2 gone; the step is the move's, not the node's.
    done(&mut s, "edit.undo", json!({}));
    let undone = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(
        undone.starts_with("Undone: Move layout") && !undone.contains("structure node"),
        "{undone}"
    );
    let session = saved(&mut s, &tmp);
    assert_eq!(space_location(&session, space), Some(old));
    assert_eq!(
        location(&session, "CAB2"),
        None,
        "the node made for the move goes with it"
    );
    assert_eq!(
        s.revision(),
        rev.map(|r| r + 3),
        "two steps made, one undone as one"
    );
    s.shutdown();
}

/// Cancel on the card of a move to a new location takes the node back: nothing is left of it.
#[test]
fn cancel_takes_back_the_new_location() {
    let tmp = Tmp::new("move-layout-cancel");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    let (space, old) = cab_space(&saved(&mut s, &tmp));
    let rev = s.revision();
    done(
        &mut s,
        "structure.move_layout",
        json!({ "space": space.to_string(), "location": "new", "new_location": "CAB5" }),
    );
    assert_eq!(s.revision(), rev.map(|r| r + 1), "the node is made");
    done(&mut s, "preview.cancel", json!({}));
    let session = saved(&mut s, &tmp);
    assert_eq!(location(&session, "CAB5"), None);
    assert_eq!(space_location(&session, space), Some(old));
    s.shutdown();
}

/// His own enclosure part, a cabinet of his own on a layout page of its own: the layout moves whole to a new location,
/// its page prints it, and its placements keep their places; the location it left holds nothing, which the card says.
#[test]
fn his_own_enclosure_moves_whole() {
    let tmp = Tmp::new("move-layout-own");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");
    crate::common::own_of(&mut s, "EW-GEN-ENC-1", "ENC-OWN-600");
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "+CAB7"}),
    );
    done(
        &mut s,
        "page.new",
        json!({"folio": "950", "type": "panel_layout", "title": "Second cabinet"}),
    );
    done(
        &mut s,
        "props.set",
        json!({"row": "page/structure.location", "value": "+CAB7"}),
    );
    done(
        &mut s,
        "layout.enclosure_new",
        json!({"location": "+CAB7", "part": "ENC-OWN-600"}),
    );
    let session = saved(&mut s, &tmp);
    let seven = location(&session, "CAB7").expect("+CAB7");
    let space = (session.layout_spaces().into_iter())
        .find(|(_, _, l)| *l == Some(seven))
        .map(|(id, _, _)| id)
        .expect("the layout of +CAB7");
    let before = placements(&s);
    done(
        &mut s,
        "structure.move_layout",
        json!({ "space": space.to_string(), "new_location": "CAB8" }),
    );
    let notices = s.preview_pane().notice_words();
    assert!(
        notices.contains(&"Page 950 prints +CAB8 in the title block's location.".to_owned()),
        "{notices:?}"
    );
    assert!(
        notices.contains(
            &"+CAB7 is left without devices or pages; delete it on its row when you like.".to_owned()
        ),
        "{notices:?}"
    );
    done(&mut s, "preview.apply", json!({}));
    let session = saved(&mut s, &tmp);
    let eight = location(&session, "CAB8").expect("+CAB8");
    assert_eq!(space_location(&session, space), Some(eight));
    let page = (s.page_rows().iter())
        .find(|r| r.folio == "950")
        .map(|r| r.id)
        .unwrap();
    assert_eq!(session.page_structure(page).0, Some(eight));
    assert_eq!(placements(&s), before);
    s.shutdown();
}

/// What is refused changes nothing, and says what to do: a location with a layout of its own, a function where the
/// location belongs, and a merge of two locations that each have a layout.
#[test]
fn the_refusals_name_the_way_out_and_change_nothing() {
    let tmp = Tmp::new("move-layout-refused");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "+CAB3"}),
    );
    let session = saved(&mut s, &tmp);
    let (space, _) = cab_space(&session);
    let three = location(&session, "CAB3").unwrap();
    done(
        &mut s,
        "command.run",
        json!({"cmd": "layout.space.create", "params": {"location": three.to_string()}}),
    );
    done(
        &mut s,
        "structure.new",
        json!({"kind": "function", "designation": "=A1"}),
    );
    let rev = s.revision();
    let failed =
        |s: &mut ShellModel, action: &str, params: serde_json::Value| match s.dispatch(action, &params) {
            Outcome::Failed { message } => message,
            other => panic!("{action} refused: {other:?}"),
        };
    let taken = failed(
        &mut s,
        "structure.move_layout",
        json!({"space": space.to_string(), "location": "+CAB3"}),
    );
    assert_eq!(
        taken,
        "+CAB3 has a layout of its own. Choose a location without one, or merge +CAB into +CAB3."
    );
    let function = failed(
        &mut s,
        "structure.move_layout",
        json!({"space": space.to_string(), "location": "=A1"}),
    );
    assert_eq!(function, "=A1 is a function, not a location.");
    let both = failed(
        &mut s,
        "structure.merge",
        json!({"from": "+CAB", "into": "+CAB3"}),
    );
    assert!(
        both.contains("Both locations have a layout. Move one with Move layout to another location… first."),
        "{both}"
    );
    assert_eq!(s.revision(), rev, "nothing changed");
    assert!(s.property_grid().card().is_none(), "no card");
    s.shutdown();
}

/// Merge into… shows its card before Apply: what moves, and that the node merged is deleted; Apply merges and its
/// toast says so.
#[test]
fn merge_shows_its_card_before_it_deletes() {
    let tmp = Tmp::new("move-layout-merge");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "+CAB4"}),
    );
    let rev = s.revision();
    done(
        &mut s,
        "structure.merge",
        json!({"from": "+CAB", "into": "+CAB4"}),
    );
    assert_eq!(s.revision(), rev, "nothing merged before Apply");
    // The lead stands alone: the records the merge writes count only the devices whose own location it sets, which
    // the Devices line, every device that goes along, would contradict.
    let summary = s.preview_summary().expect("the card");
    assert_eq!(summary, "Merges +CAB into +CAB4");
    let notices = s.preview_pane().notice_words();
    assert_eq!(
        notices.last().map(String::as_str),
        Some("+CAB is deleted."),
        "{notices:?}"
    );
    assert!(
        notices.iter().any(|n| n.starts_with("Pages moved: ")),
        "{notices:?}"
    );
    assert!(
        notices.iter().any(|n| n.starts_with("Panel layout moved: ")),
        "{notices:?}"
    );
    assert!(
        notices.iter().any(|n| n.starts_with("Devices moved: ")),
        "{notices:?}"
    );
    let estimates = (notices.iter()).position(|n| n.starts_with("Estimated lengths moved: "));
    assert!(
        estimates.is_some_and(|i| i + 1 < notices.len()),
        "the estimates' line before the last: {notices:?}"
    );
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(
        s.toast().map(|t| t.text.clone()).as_deref(),
        Some("Merged +CAB into +CAB4.")
    );
    assert_eq!(location(&saved(&mut s, &tmp), "CAB"), None, "+CAB merged away");
    s.shutdown();
}

/// Some devices, not the whole cabinet: the layout page's selection offers Move to location…, which gives the devices
/// selected the location and leaves their placements.
#[test]
fn a_selection_on_the_layout_moves_to_another_location() {
    let tmp = Tmp::new("move-layout-some");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "+CAB6"}),
    );
    let six = location(&saved(&mut s, &tmp), "CAB6").unwrap();
    let first = s.panel_tables().unwrap().placements[0].clone();
    done(
        &mut s,
        "select.set",
        json!({"refs": [format!("id:{}", first.id)]}),
    );
    let menu = canvas_menu(&s, MenuSpot::Object, None);
    let entry = (menu.iter())
        .find(|i| i.id == "devices.set_location")
        .expect("Move to location…");
    assert_eq!(entry.label, "Move to location…");
    let mut params = entry.params.clone();
    params["location"] = json!(six.to_string());
    done(&mut s, "devices.set_location", params);
    let session = saved(&mut s, &tmp);
    let tag = session
        .run_query("device_tag", &format!("id:{}", first.device), false)
        .expect("its tag");
    assert!(
        tag.output["full"].as_str().unwrap_or_default().contains("+CAB6"),
        "{:?}",
        tag.output
    );
    assert!(
        s.panel_tables()
            .unwrap()
            .placements
            .iter()
            .any(|p| p.id == first.id),
        "its placement stays"
    );
    s.shutdown();
}

/// The new location of a moved layout goes beside the old one: a location of its code below another one is not it.
#[test]
fn a_new_location_is_made_where_only_a_nested_one_has_the_code() {
    let tmp = Tmp::new("move-layout-nested-code");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");
    for (code, parent) in [("MA", ""), ("JB1", "MA")] {
        done(
            &mut s,
            "structure.new",
            json!({"kind": "location", "designation": code, "parent": parent}),
        );
    }
    let session = saved(&mut s, &tmp);
    let (space, _) = cab_space(&session);
    let nested = (session.layout_locations().into_iter())
        .find(|(_, c)| c == "+MA+JB1")
        .expect("+MA+JB1")
        .0;
    done(
        &mut s,
        "structure.move_layout",
        json!({ "space": space.to_string(), "location": "new", "new_location": "JB1" }),
    );
    done(&mut s, "preview.apply", json!({}));
    let session = saved(&mut s, &tmp);
    let at = space_location(&session, space).expect("a location");
    assert_ne!(at, nested);
    let codes = session.layout_locations();
    assert_eq!(
        codes.iter().find(|(l, _)| *l == at).map(|(_, c)| c.as_str()),
        Some("+JB1")
    );
    s.shutdown();
}
