// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cabinet layout of a new project, walked as a panel builder does it (the enclosure made from a schematic page
//! is drawn on the layout page afterwards). Off a panel layout page the Create enclosure dialog says that it draws
//! nothing there and
//! offers to make the layout page; on the layout page it offers to draw the location's enclosure that exists; then a
//! rail, a duct, the cabinet's devices placed on the rail and item numbers.

use crate::common;

use common::{Tmp, at, done};
use ew_api::output::PanelTables;
use ew_viewmodel::dialogs::{DialogAnswer, spec};
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellModel};
use serde_json::json;

/// A new project with the multi-line page 101 and a breaker and a switch on it, at no location.
fn project(tmp: &Tmp) -> ShellModel {
    let config = tmp.config();
    let mut s = ShellModel::new(Mode::Gui, config);
    crate::common::make_project(&mut s, &tmp.0.join("cab.ew"), &[]);
    done(
        &mut s,
        "page.new",
        json!({"folio": "101", "type": "multi_line", "title": "Supply"}),
    );
    done(&mut s, "page.goto", json!({"folio": "101"}));
    for (part, k) in [("EW-GEN-MCB-1", (20, 20)), ("EW-GEN-SW-1", (40, 20))] {
        done(&mut s, "place.pick", json!({"part": part, "template": 0}));
        let sn = &s.canvas().unwrap().page().snapper;
        let p = sn.page_to_sheet((sn.page_of_index(k.0), sn.page_of_index(k.1)));
        common::click(&mut s, p, json!({"alt": true}));
        done(&mut s, "tool.select", json!({}));
    }
    s
}

fn panel(s: &ShellModel) -> std::sync::Arc<PanelTables> {
    s.panel_tables().expect("the page shows a mounting plate")
}

/// A click at the surface point (mm) of the plate shown.
pub(crate) fn click_mm(s: &mut ShellModel, u: i128, v: i128) {
    let t = panel(s);
    let p = s
        .canvas()
        .unwrap()
        .page()
        .snapper
        .page_to_sheet(t.to_page((u * 1_000_000, v * 1_000_000)));
    done(s, "canvas.pointer", at(p, json!({})));
    common::click(s, p, json!({}));
}

/// The dialog's buttons by their labels: the Primary first.
fn buttons(s: &ShellModel) -> Vec<String> {
    let d = spec(s.dialog().expect("a dialog"), s);
    std::iter::once(d.primary.label)
        .chain(d.secondary.into_iter().map(|b| b.label))
        .collect()
}

/// Create enclosure… proposes the location that most devices on the wiring pages carry, never the one a supply comes
/// from: with no other it starts with a new one, as in a project without a location. Where the project has another that no
/// device has, its location is empty, with what to do under it and on its button.
#[test]
fn create_enclosure_proposes_the_devices_location_and_never_a_supplys() {
    let proposed = |s: &mut ShellModel| {
        done(s, "layout.enclosure_new", json!({}));
        let form = common::form(s);
        let f = form
            .fields
            .iter()
            .find(|f| f.name == "location")
            .expect("its location");
        let words = f
            .options
            .iter()
            .find(|(v, _)| *v == f.value)
            .map(|(_, w)| w.clone());
        let offered: Vec<String> = f.options.iter().map(|(_, w)| w.clone()).collect();
        let why = spec(s.dialog().unwrap(), s).primary.disabled;
        done(s, "ui.dismiss", json!({}));
        (words, why, offered)
    };
    let tmp = Tmp::new("cabinet-proposed");
    let mut s = project(&tmp);
    assert_eq!(proposed(&mut s).0.as_deref(), Some("New location"));
    // The mains comes from +Supply, the project's only location.
    done(&mut s, "tool.ip", json!({}));
    done(&mut s, "ip.name", json!({"text": "L1"}));
    let p = common::grid_point(&s, (60, 40));
    common::click_at(&mut s, p);
    done(&mut s, "tool.select", json!({}));
    let point = (common::tables(&s).reps.iter())
        .find(|r| r.ip.is_some())
        .map(|r| r.id.to_string());
    common::select_ids(&mut s, &[point.expect("the point")]);
    done(
        &mut s,
        "ip.supply_in",
        json!({"location": "Supply", "device": "-X0"}),
    );
    let (words, _, offered) = proposed(&mut s);
    assert_eq!(words.as_deref(), Some("New location"));
    assert_eq!(offered, ["New location", "+Supply"], "it can still be chosen");
    // A location that no device has is not guessed.
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "AREA"}),
    );
    let (words, why, _) = proposed(&mut s);
    assert_eq!((words, why.as_deref()), (None, Some("Choose a location")));
    done(&mut s, "layout.enclosure_new", json!({}));
    let under = s.form_note(&common::form(&s), "location");
    assert_eq!(under.as_deref(), Some("Choose a location"));
    done(&mut s, "ui.dismiss", json!({}));
    // One device in the area, which stands before the cabinet, and two in the cabinet: the cabinet's.
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-SW-1", "template": 0}),
    );
    let sn = &s.canvas().unwrap().page().snapper;
    let p = sn.page_to_sheet((sn.page_of_index(80), sn.page_of_index(20)));
    common::click(&mut s, p, json!({"alt": true}));
    done(&mut s, "tool.select", json!({}));
    let devices: Vec<String> = (common::tables(&s).reps.iter())
        .filter(|r| r.device.is_some())
        .map(|r| r.id.to_string())
        .collect();
    assert_eq!(devices.len(), 3);
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "CAB1"}),
    );
    for (code, of) in [("AREA", &devices[..1]), ("CAB1", &devices[1..])] {
        common::select_ids(&mut s, of);
        done(
            &mut s,
            "props.set",
            json!({"row": "device/derived.structure.location", "value": format!("+{code}")}),
        );
    }
    assert_eq!(proposed(&mut s).0.as_deref(), Some("+CAB1"));
    s.shutdown();
}

/// The part `part` placed free at the grid point `k` of page 101; the ID of its symbol.
pub(crate) fn put(s: &mut ShellModel, part: &str, k: (i64, i64)) -> String {
    let before: Vec<_> = common::tables(s).reps.iter().map(|r| r.id).collect();
    done(s, "place.pick", json!({"part": part, "template": 0}));
    let sn = &s.canvas().unwrap().page().snapper;
    let p = sn.page_to_sheet((sn.page_of_index(k.0), sn.page_of_index(k.1)));
    common::click(s, p, json!({"alt": true}));
    done(s, "tool.select", json!({}));
    let new = (common::tables(s).reps.iter())
        .find(|r| !before.contains(&r.id))
        .map(|r| r.id.to_string());
    new.expect("placed")
}

/// Wires the pins `idx` of two symbols, pin to pin; in a cable where `cable`.
pub(crate) fn wired(s: &mut ShellModel, a: (&str, &[u16]), b: (&str, &[u16]), cable: bool) {
    let of = |s: &ShellModel, rep: &str, i: u16| {
        let t = common::tables(s);
        let cp = (t.cps.iter())
            .filter(|c| c.rep.to_string() == rep)
            .nth(usize::from(i));
        let cp = cp.unwrap_or_else(|| panic!("pin {i} of {rep}"));
        json!({"cp": {"function": cp.function.to_string(), "idx": cp.idx}})
    };
    let before: Vec<_> = common::tables(s).connections.iter().map(|c| c.id).collect();
    let page = common::page_id(s, "101");
    for (i, k) in a.1.iter().zip(b.1) {
        let (a, b) = (of(s, a.0, *i), of(s, b.0, *k));
        let params = json!({"a": a, "b": b, "page": page});
        done(
            s,
            "command.run",
            json!({"cmd": "connection.draw", "params": params}),
        );
    }
    if cable {
        let new: Vec<String> = (common::tables(s).connections.iter())
            .filter(|c| !before.contains(&c.id))
            .map(|c| c.id.to_string())
            .collect();
        common::select_ids(s, &new);
        done(s, "cable.from_wires", json!({"type": "2x1.5", "cores": "BN BU"}));
    }
}

/// The rows of the form of `action`, each with whether it starts ticked.
pub(crate) fn ticks(s: &mut ShellModel, action: &str) -> Vec<(String, bool)> {
    done(s, action, json!({}));
    let rows = common::form(s).table.expect("the devices").rows;
    done(s, "ui.dismiss", json!({}));
    rows.into_iter()
        .map(|r| (r.key, r.cells[0] == ew_viewmodel::shell::TICKED))
        .collect()
}

/// A device that only a cable reaches from the cabinet stands outside it, as a motor does: Give location… leaves it
/// unticked, and so does Auto-fill rail… though its part goes on a rail. The devices at the cable's other end, which have
/// wires of their own, are ticked.
#[test]
fn a_device_at_the_far_end_of_a_cable_starts_unticked() {
    let tmp = Tmp::new("cabinet-cable");
    let mut s = cabled(&tmp);
    let offered = |tag: &str, on: bool| (tag.to_owned(), on);
    let want = [
        offered("-101F1", true),
        offered("-101M1", false),
        offered("-101S1", true),
        offered("-101S2", false),
    ];
    assert_eq!(ticks(&mut s, "layout.locate_devices"), want);
    let on_rail = ticks(&mut s, "layout.auto_fill_rail");
    for (tag, on) in [("-101F1", true), ("-101S1", true), ("-101S2", false)] {
        assert!(on_rail.contains(&offered(tag, on)), "{tag} {on}: {on_rail:?}");
    }
    s.shutdown();
}

/// The bottom of a cabinet no cable leaves says how one comes to leave it, with Give location… as its button while a
/// device has no location; with every device in the cabinet it names Properties, without a button.
#[test]
fn a_bottom_that_no_cable_leaves_leads_to_give_location() {
    let tmp = Tmp::new("cabinet-no-gland");
    let mut s = cabled(&tmp);
    done(&mut s, "layout.surface_page", json!({"surface": "bottom"}));
    let words = |s: &ShellModel| {
        s.gland_note()
            .map(|n| (n.summary, n.cure))
            .expect("why no gland waits")
    };
    let (summary, cure) = words(&s);
    assert!(
        summary.ends_with("Give the devices outside the cabinet their location."),
        "{summary}"
    );
    let cure = cure.expect("the button");
    assert_eq!(cure.label, "Give location\u{2026}");
    done(&mut s, cure.action, cure.params);
    for i in 0..common::form(&s).table.expect("the devices").rows.len() {
        s.set_form_table_cell(i, Some(0), ew_viewmodel::shell::TICKED);
    }
    assert_eq!(s.submit_form(), Outcome::Done, "all in the cabinet");
    let (summary, cure) = words(&s);
    assert!(summary.ends_with("Location in Properties."), "{summary}");
    assert_eq!(cure, None);
    let Outcome::Refused { reason } = s.dispatch("layout.glands_place", &json!({})) else {
        panic!("no gland to place")
    };
    assert_eq!(ew_viewmodel::strings::render(&reason), summary);
    s.shutdown();
}

/// The project with a third switch and a motor, each on a cable of its own from a device of the cabinet, and the
/// enclosure of +CAB1; no device has a location.
fn cabled(tmp: &Tmp) -> ShellModel {
    let mut s = project(tmp);
    let reps: Vec<String> = common::tables(&s).reps.iter().map(|r| r.id.to_string()).collect();
    wired(&mut s, (&reps[0], &[1]), (&reps[1], &[0]), false);
    let far = put(&mut s, "EW-GEN-SW-1", (20, 60));
    wired(&mut s, (&reps[1], &[1, 0]), (&far, &[0, 1]), true);
    let motor = put(&mut s, "EW-GEN-MOT-1", (60, 60));
    wired(&mut s, (&reps[0], &[0, 1]), (&motor, &[0, 1]), true);
    let enclosure =
        json!({"location": "new", "new_location": "CAB1", "part": "EW-GEN-ENC-1", "new_page": true});
    done(&mut s, "layout.enclosure_new", enclosure);
    s
}

#[test]
fn an_enclosure_made_elsewhere_is_drawn_on_the_layout_page_and_the_cabinet_is_filled() {
    let tmp = Tmp::new("cabinet-walk");
    let mut s = project(&tmp);
    // Off a layout page the dialog says what it does, and Create only makes the enclosure without drawing it.
    done(&mut s, "layout.enclosure_new", json!({}));
    let d = spec(s.dialog().unwrap(), &s);
    assert!(
        d.body
            .iter()
            .any(|l| l.starts_with("This page is not a panel layout page.")),
        "{:?}",
        d.body
    );
    assert_eq!(
        buttons(&s),
        [
            "Create and draw on a new panel layout page",
            "Create only",
            "Cancel"
        ]
    );
    let pages = s.page_rows().len();
    assert_eq!(s.submit_form(), Outcome::Done, "Create only");
    assert_eq!(s.page_rows().len(), pages, "no page made");
    // The layout page made afterwards: the dialog draws the enclosure that +CAB1 has, instead of refusing it.
    done(
        &mut s,
        "page.new",
        json!({"folio": "301", "type": "panel_layout", "title": "Cabinet layout"}),
    );
    assert!(s.panel_tables().is_none());
    common::enclosure_at(&mut s, "+CAB1");
    assert_eq!(buttons(&s)[0], "Draw -UC1 of +CAB1 on this page");
    assert_eq!(
        spec(s.dialog().unwrap(), &s).body,
        ["+CAB1 has the enclosure -UC1 already, part EW-GEN-ENC-1: the button draws it as it is."]
    );
    assert_eq!(s.submit_form(), Outcome::Done);
    assert!(s.dialog().is_none(), "the dialog closes");
    assert_eq!(panel(&s).location, "+CAB1");
    assert!(
        s.notifications()
            .entries()
            .any(|n| n.text == "Drew -UC1 of +CAB1 on page 301."),
        "the toast says where"
    );
    // A rail and a duct on the plate (520 × 720 mm).
    done(&mut s, "tool.rail_draw", json!({}));
    click_mm(&mut s, 40, 500);
    click_mm(&mut s, 480, 500);
    done(&mut s, "tool.duct_draw", json!({}));
    click_mm(&mut s, 40, 600);
    click_mm(&mut s, 480, 600);
    done(&mut s, "tool.finish", json!({}));
    done(&mut s, "tool.select", json!({}));
    assert_eq!(panel(&s).carriers.len(), 2, "a rail and a duct");
    // The devices have no location yet: Auto-fill rail offers them ticked (their parts go on a rail), and Fill gives
    // them the cabinet's and places them.
    done(&mut s, "layout.auto_fill_rail", json!({}));
    assert_eq!(s.submit_form(), Outcome::Done);
    assert!(panel(&s).placements.len() >= 2, "the breaker and the switch");
    // The page numbers its items.
    assert!(panel(&s).numbered);
    s.shutdown();
}

/// Off a layout page, the dialog's Primary makes the panel layout page after the page shown and draws there: the
/// enclosure made with it, then an enclosure the location has.
#[test]
fn off_a_layout_page_the_enclosure_is_drawn_on_a_new_layout_page() {
    let tmp = Tmp::new("cabinet-new-page");
    let mut s = project(&tmp);
    done(&mut s, "layout.enclosure_new", json!({}));
    let DialogAnswer::Action(action, params) = spec(s.dialog().unwrap(), &s).primary.answer else {
        panic!("the Primary is its own action")
    };
    assert_eq!(s.dispatch(action, &params), Outcome::Done);
    assert_eq!(s.current_folio(), Some("102"), "the page after 101");
    assert_eq!(
        ew_viewmodel::ew_api::output::page_kind_name(&s.page_rows()[s.page_index()].kind),
        "panel_layout"
    );
    assert_eq!(panel(&s).location, "+CAB1");
    // Back on 101 the location's enclosure, chosen, is offered to be drawn on another new page.
    done(&mut s, "page.goto", json!({"folio": "101"}));
    common::enclosure_at(&mut s, "+CAB1");
    assert_eq!(
        buttons(&s),
        [
            "Draw -UC1 of +CAB1 on a new panel layout page",
            "Change its cabinet…",
            "Cancel"
        ]
    );
    let DialogAnswer::Action(action, params) = spec(s.dialog().unwrap(), &s).primary.answer else {
        panic!("the Primary is its own action")
    };
    assert_eq!(s.dispatch(action, &params), Outcome::Done);
    assert_eq!(s.current_folio(), Some("103"));
    assert_eq!(panel(&s).location, "+CAB1");
    s.shutdown();
}

/// A second cabinet, started from the page that shows the first: that page keeps what it shows, so the dialog offers a
/// new page as off a layout page and says why; the enclosure was made and drawn nowhere without a word. On a layout
/// page that shows nothing yet the dialog says that the enclosure is drawn there.
#[test]
fn the_enclosure_dialog_says_on_which_page_it_draws() {
    let tmp = Tmp::new("cabinet-where");
    let mut s = project(&tmp);
    done(
        &mut s,
        "page.new",
        json!({"folio": "301", "type": "panel_layout", "title": "Cabinet layout"}),
    );
    done(&mut s, "layout.enclosure_new", json!({}));
    assert_eq!(buttons(&s), ["Create", "Cancel"]);
    assert_eq!(
        spec(s.dialog().unwrap(), &s).body,
        ["The enclosure is drawn on this page, which shows its mounting plate."]
    );
    assert_eq!(s.submit_form(), Outcome::Done);
    let first = panel(&s).surface;
    // The page is taken: a second cabinet gets a page of its own.
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "FB"}),
    );
    let location = |s: &ShellModel, code: &str| {
        let Some(Dialog::Form(f)) = s.dialog() else {
            panic!("the dialog");
        };
        let options = &f.fields[0].options;
        options.iter().find(|(_, c)| c == code).expect(code).0.clone()
    };
    done(&mut s, "layout.enclosure_new", json!({}));
    let fb = location(&s, "+FB");
    s.set_form_field("location", &fb);
    assert_eq!(
        buttons(&s),
        [
            "Create and draw on a new panel layout page",
            "Create only",
            "Cancel"
        ]
    );
    let d = spec(s.dialog().unwrap(), &s);
    assert!(
        d.body[0].starts_with("This page shows ") && d.body[0].contains("-UC1"),
        "{:?}",
        d.body
    );
    let DialogAnswer::Action(action, params) = d.primary.answer else {
        panic!("the button draws on a new page");
    };
    done(&mut s, action, params);
    assert_ne!(s.current_folio(), Some("301"));
    assert_eq!(panel(&s).location, "+FB");
    done(&mut s, "page.goto", json!({"folio": "301"}));
    assert_eq!(panel(&s).surface, first, "301 shows what it showed");
}
