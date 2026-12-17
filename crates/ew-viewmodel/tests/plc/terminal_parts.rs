// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A valve terminal drawn in parts over several fluid pages in the window (doc 11 §3.2, *A terminal over several
//! pages*): a terminal of the starter part EW-GEN-VTM-2 with 24 positions, too many for its page, placed in parts from
//! the proposal the pointer shows (rule 10), its parts changed from its station view (rules 12 and 13), and two parts
//! on one page found and mended from Messages (rule 13).

use crate::common::{Tmp, click_at, done, grid_point, make_project, page_id};
use ew_viewmodel::actions::{MenuEntry, station_menu};
use ew_viewmodel::ew_api::output::Uuid;
use ew_viewmodel::shell::plc::station::TodoFix;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::{Value, json};

/// A new project with fluid page 102, EW-GEN-VTM-2 on the pointer with 24 positions: the shell.
fn hanging(tmp: &Tmp) -> ShellModel {
    let mut s = tmp.empty_shell(Mode::Headless);
    make_project(&mut s, &tmp.0.join("new.ew"), &[("102", "fluid", "Fluid")]);
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-VTM-2", "template": 0}),
    );
    done(&mut s, "fluid.positions", json!({"text": "24"}));
    s
}

/// The folios of the project's pages.
fn folios(s: &ShellModel) -> Vec<String> {
    s.page_rows().iter().map(|r| r.folio.clone()).collect()
}

/// The valve terminal drawn as its positions on the page on show.
fn terminal_on_show(s: &ShellModel) -> Uuid {
    let canvas = s.canvas().expect("a page");
    let reps = &canvas.page().tables.reps;
    reps.iter()
        .find(|r| r.black_box.as_ref().is_some_and(|b| !b.cells.is_empty()))
        .and_then(|r| r.device)
        .expect("the terminal's box")
}

/// The cells of each part of `terminal`, as its station view names them.
fn parts(s: &ShellModel, terminal: Uuid) -> Vec<std::ops::Range<usize>> {
    let view = s.rack_view(terminal).expect("its view");
    view.parts.into_iter().map(|p| p.cells).collect()
}

/// The entries of the station view's right click, each its words with whether it acts and why not.
fn menu(s: &ShellModel) -> Vec<(String, bool, Option<String>)> {
    station_menu(s)
        .into_iter()
        .filter_map(|e| match e {
            MenuEntry::Item(i) => Some((i.label, i.enabled, i.reason)),
            MenuEntry::Submenu { label, .. } => Some((label, true, None)),
            _ => None,
        })
        .collect()
}

/// The entry of the station view's right click labelled `label`: its action and parameters.
fn entry(s: &ShellModel, label: &str) -> (String, Value) {
    station_menu(s)
        .into_iter()
        .find_map(|e| match e {
            MenuEntry::Item(i) if i.label == label => Some((i.id.to_owned(), i.params)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{label} in {:?}", menu(s)))
}

/// The cursor of the view to position `n` of `terminal`.
fn select(s: &mut ShellModel, terminal: Uuid, n: usize) {
    done(
        s,
        "plc.rack_select",
        json!({"module": terminal.to_string(), "position": n}),
    );
}

/// Rule 10: a terminal too wide for its page proposes its first part where the pointer is and says where the rest
/// goes; the click draws the rest on new pages after it in the same step, the toast names them, and one undo takes it
/// all back.
#[test]
fn a_terminal_too_wide_for_its_page_is_placed_in_parts() {
    let tmp = Tmp::new("terminal-parts-place");
    let mut s = hanging(&tmp);
    let at = grid_point(&s, (10, 10));
    crate::common::cursor(&mut s, at);
    let prompt = ew_viewmodel::command_bar::hud(&s).prompt;
    let plan = prompt
        .split_once("EW-GEN-VTM-2: positions 1–")
        .map(|(_, p)| p)
        .unwrap_or_else(|| panic!("the plan: {prompt}"));
    let (k, rest) = plan.split_once(" here, ").expect("the first part");
    let k: usize = k.parse().expect("the first part's last position");
    let pages = 24usize.div_ceil(k) - 1;
    let new = if pages == 1 {
        "a new page".to_owned()
    } else {
        format!("{pages} new pages")
    };
    assert_eq!(rest, format!("{}–24 on {new} after 102.", k + 1));
    done(&mut s, "canvas.activate", json!({}));
    let t = terminal_on_show(&s);
    let drawn = parts(&s, t);
    assert_eq!((drawn.len(), drawn[0].clone()), (pages + 1, 0..k), "{drawn:?}");
    assert_eq!(
        folios(&s).len(),
        pages + 2,
        "page 1, 102 and the new pages: {:?}",
        folios(&s)
    );
    let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(toast.contains(" is drawn on 102"), "{toast}");
    done(&mut s, "edit.undo", Value::Null);
    assert_eq!(
        folios(&s).len(),
        2,
        "one undo takes it all back: {:?}",
        folios(&s)
    );
}

/// Rules 12 and 13: the station view's right click on a position of a terminal placed in parts holds Start a part
/// here and Move part to page, on a part's edge Move to the next part and Move to the part before, greyed with rule 8's
/// sentence where a full part would take more, and on the head Join the drawing, greyed as its positions do not fit
/// on 102. Start a part here previews its step and Apply draws it, one undo step. Valves too wide for their part are
/// listed under To do with Continue the drawing, which mends it.
#[test]
fn the_station_view_changes_the_parts() {
    let tmp = Tmp::new("terminal-parts-view");
    let mut s = hanging(&tmp);
    let at = grid_point(&s, (10, 10));
    click_at(&mut s, at);
    let t = terminal_on_show(&s);
    done(&mut s, "plc.rack_editor", json!({"station": t.to_string()}));
    let before = parts(&s, t);
    let k = before[0].end;
    select(&mut s, t, k);
    let at_end = menu(&s);
    let next = at_end
        .iter()
        .find(|(l, ..)| l == "Move to the next part")
        .expect("on the part's last cell");
    assert!(!next.1, "the next part is full");
    assert!(
        next.2
            .as_deref()
            .is_some_and(|why| why.contains("do not fit on 103")),
        "{next:?}"
    );
    for label in ["Start a part here", "Move part to page"] {
        assert!(
            at_end.iter().any(|(l, on, _)| l == label && *on),
            "{label}: {at_end:?}"
        );
    }
    select(&mut s, t, k + 1);
    let at_start = menu(&s);
    assert!(
        at_start
            .iter()
            .any(|(l, on, _)| l == "Move to the part before" && !on),
        "{at_start:?}"
    );
    assert!(
        !at_start.iter().any(|(l, ..)| l == "Start a part here"),
        "a part begins there: {at_start:?}"
    );
    done(&mut s, "plc.rack_select", json!({"head": true}));
    let join = menu(&s)
        .into_iter()
        .find(|(l, ..)| l == "Join the drawing")
        .expect("on the head");
    assert!(
        !join.1
            && join
                .2
                .as_deref()
                .is_some_and(|why| why.starts_with("Positions 1–24 of ")),
        "{join:?}"
    );
    select(&mut s, t, 2);
    let (id, params) = entry(&s, "Start a part here");
    done(&mut s, &id, params);
    assert_eq!(parts(&s, t), before, "a preview changes nothing");
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(parts(&s, t)[0], 0..1, "{:?}", parts(&s, t));
    let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(toast.contains(" is drawn on 102"), "{toast}");
    done(&mut s, "edit.undo", Value::Null);
    assert_eq!(parts(&s, t), before, "one undo step");
    // A script names the terminal by its tag, and is refused in the entry's words.
    let tag = toast.split(" is drawn on ").next().unwrap_or_default();
    let why = crate::common::failed(
        &mut s,
        "fluid.parts",
        json!({"terminal": format!("tag:{tag}"), "op": "join"}),
    );
    assert!(why.starts_with("Positions 1–24 of "), "{why}");
    // Rule 13: 5/3 valves, whose cells are wider, filled into the first part take it past its page.
    select(&mut s, t, 1);
    done(
        &mut s,
        "plc.rack_select",
        json!({"module": t.to_string(), "position": k, "to": true}),
    );
    let shown = s.station_shown().expect("the view");
    let v53 = (shown.catalogue.iter())
        .find(|p| p.number == "EW-GEN-VLV-53")
        .map(|p| p.copy)
        .expect("the 5/3 valve");
    done(
        &mut s,
        "plc.rack_positions",
        json!({"op": "fill", "part": v53.to_string()}),
    );
    done(&mut s, "preview.apply", json!({}));
    let fix = s.station_todo().into_iter().find_map(|t| match t.fix {
        Some(TodoFix::Action {
            label,
            action,
            params,
        }) if label == "Continue the drawing" => Some((action, params)),
        _ => None,
    });
    let (action, params) = fix.unwrap_or_else(|| panic!("To do: {:?}", s.station_todo()));
    done(&mut s, action, params);
    done(&mut s, "preview.apply", json!({}));
    assert!(parts(&s, t)[0].end < k, "{:?}", parts(&s, t));
    assert!(
        !s.station_todo().iter().any(
            |t| matches!(&t.fix, Some(TodoFix::Action { label, .. }) if label == "Continue the drawing")
        ),
        "{:?}",
        s.station_todo()
    );
}

/// Rule 12 and the fault of a gap: Move part to page ▸ a new page after the page before, on the last part, which stands
/// alone on its page, counts that page free, as it then holds nothing: the part goes on a new page of the same number,
/// no gap stays, and the toast names the page.
#[test]
fn a_part_moved_to_a_new_page_takes_the_number_of_the_page_it_leaves() {
    let tmp = Tmp::new("terminal-parts-new-page");
    let mut s = hanging(&tmp);
    let at = grid_point(&s, (10, 10));
    click_at(&mut s, at);
    let t = terminal_on_show(&s);
    let pages = folios(&s);
    let last = parts(&s, t).last().map(|p| p.start).expect("its last part");
    done(
        &mut s,
        "fluid.parts",
        json!({"terminal": t.to_string(), "op": "page", "first": last + 1}),
    );
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(
        folios(&s),
        pages,
        "the page left goes, the new one takes its number"
    );
    let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    let on = pages.last().expect("the last part's page");
    assert!(toast.trim_end_matches('.').ends_with(on.as_str()), "{toast}");
}

/// The open EW-FL-021 rows of the Messages pane: each its key and message.
fn not_whole(s: &ShellModel) -> Vec<(String, String)> {
    let table = s
        .nav(ew_viewmodel::navigators::NavKind::Messages)
        .and_then(|n| n.table())
        .cloned()
        .expect("the Messages pane");
    (table.nodes.iter())
        .filter(|n| n.role == ew_viewmodel::navigators::NavRole::Finding && n.cells[1] == "EW-FL-021")
        .map(|n| (n.key.clone(), n.cells[2].clone()))
        .collect()
}

/// Rule 13, EW-FL-021's third form in the window: the box of a terminal's third part moved onto the page of its second
/// by a script's `rep.move` (Move to page… offers no fluid page) is listed in Messages, "… has two parts on 103: …";
/// opening the row shows 103 with that box selected; its fix Continue the drawing previews and draws the part on a page
/// of its own, and the row is gone.
#[test]
fn two_parts_on_one_page_are_listed_shown_and_mended() {
    let tmp = Tmp::new("terminal-parts-one-page");
    let mut s = hanging(&tmp);
    let at = grid_point(&s, (10, 10));
    click_at(&mut s, at);
    let t = terminal_on_show(&s);
    let view = s.rack_view(t).expect("its view");
    let (second, third) = (view.parts[1].folio.clone(), view.parts[2].folio.clone());
    done(&mut s, "page.goto", json!({"folio": third}));
    let (part, height) = {
        let canvas = s.canvas().expect("a page");
        let reps = &canvas.page().tables.reps;
        let r = (reps.iter())
            .find(|r| r.black_box.as_ref().is_some_and(|b| !b.cells.is_empty()))
            .expect("the third part's box");
        let ys = || r.black_box.iter().flat_map(|b| b.outline.iter().map(|p| p.1));
        (r.id, ys().max().unwrap_or(0) - ys().min().unwrap_or(0))
    };
    // Under the second part's box on its page.
    let to = page_id(&s, &second);
    done(
        &mut s,
        "command.run",
        json!({"cmd": "rep.move", "params": {"reps": [part.to_string()], "page": to, "delta": [0, 2 * height]}}),
    );
    done(&mut s, "messages.show", json!({"on": true}));
    let rows = not_whole(&s);
    assert_eq!(rows.len(), 1, "{rows:?}");
    let (key, message) = rows[0].clone();
    assert!(
        message.ends_with(&format!(
            " has two parts on {second}: each part stands on a fluid page of its own"
        )),
        "{message}"
    );
    done(&mut s, "navigator.open", json!({"kind": "messages", "key": key}));
    assert_eq!(s.current_folio(), Some(second.as_str()));
    let selected: Vec<Uuid> = s.selection().items.iter().map(|e| e.0).collect();
    assert_eq!(selected, [part]);
    done(&mut s, "messages.fix", json!({"key": key}));
    done(&mut s, "preview.apply", json!({}));
    let mut pages: Vec<String> = s
        .rack_view(t)
        .expect("its view")
        .parts
        .into_iter()
        .map(|p| p.folio)
        .collect();
    let all = pages.len();
    pages.dedup();
    assert_eq!(pages.len(), all, "each part on a page of its own: {pages:?}");
    assert_eq!(not_whole(&s), Vec::<(String, String)>::new());
}
