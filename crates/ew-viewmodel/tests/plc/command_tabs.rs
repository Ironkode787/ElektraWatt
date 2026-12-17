// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The PLC and Fluid tabs of the command bar and the workspace switch (the owner's F3): the PLC and fluid
//! commands have buttons of their own instead of hiding in menus and row menus, each tab switches to its workspace,
//! and the tab row shows which workspace is active.

use crate::common::{Tmp, done, new_project};
use ew_viewmodel::actions::ACTIONS;
use ew_viewmodel::command_bar::{ButtonKind, CommandButton, Tab, command_bar_of, workspace_choices};
use ew_viewmodel::shell::{Mode, ShellModel};
use ew_viewmodel::strings;
use serde_json::json;

/// The buttons of `tab` in the state of `s`.
fn buttons(s: &ShellModel, tab: Tab) -> Vec<CommandButton> {
    command_bar_of(s, tab)
        .groups
        .into_iter()
        .flat_map(|g| g.buttons)
        .collect()
}

fn button(s: &ShellModel, tab: Tab, id: &str) -> CommandButton {
    buttons(s, tab)
        .into_iter()
        .find(|b| b.id == id)
        .unwrap_or_else(|| panic!("{id} has no button on {tab:?}"))
}

/// Every command of the PLC, bus and fluid power that a person starts by hand has a button on the PLC or the Fluid
/// tab; the settings of one module, one channel or one fluid line, a bus device given to a PLC and Drive a cylinder…
/// (on a valve, a cell or a range, doc 11 §7.1 rule 14) stay on that thing's own menu, and Put a station on this page
/// heads the list of Place port's button. The exchange with PLC software moved from Output to PLC, and each tab ends
/// with its workspace and its guide.
#[test]
fn every_plc_and_fluid_command_has_a_button_on_its_tab() {
    const ROW_ONLY: [&str; 6] = [
        "plc.module_safety",
        "plc.channel_settings",
        "fluid.set_medium",
        "plc.add_to_plc",
        "bus.put_station",
        "fluid.drive",
    ];
    for a in ACTIONS.iter().filter(|a| !a.hidden && !a.headless_only) {
        let discipline = ["plc.", "bus.", "fluid."].iter().any(|p| a.id.starts_with(p))
            || matches!(a.id, "tool.fluid_line" | "project.plc_addresses_at_terminals");
        if !discipline || ROW_ONLY.contains(&a.id) {
            continue;
        }
        let on_tab = |id: &str| {
            ACTIONS.iter().any(|m| {
                m.id == id
                    && m.placement
                        .is_some_and(|p| matches!(p.tab, Tab::Plc | Tab::Fluid))
            })
        };
        // A command in the split of a button there counts as its button's (Air consumption in Actuators').
        let in_split = ew_viewmodel::command_bar::SPLITS
            .iter()
            .any(|(main, variants)| variants.contains(&a.id) && on_tab(main));
        assert!(
            on_tab(a.id) || in_split,
            "{} has no button on the PLC or the Fluid tab",
            a.id
        );
    }
    let tmp = Tmp::new("tabs-placed");
    let mut s = new_project(&tmp);
    assert!(buttons(&s, Tab::Output).iter().all(|b| b.id != "plc.export"));
    for id in ["plc.export", "plc.import", "plc.workspace", "plc.guide"] {
        button(&s, Tab::Plc, id);
    }
    for id in ["tool.fluid_line", "fluid.workspace", "fluid.guide"] {
        button(&s, Tab::Fluid, id);
    }
    // The tabs stand between Draw and Check.
    let tabs: Vec<Tab> = command_bar_of(&s, Tab::Draw)
        .tabs
        .iter()
        .map(|(t, _)| *t)
        .collect();
    let at = |t: Tab| tabs.iter().position(|x| *x == t).unwrap();
    assert!(at(Tab::Draw) < at(Tab::Plc) && at(Tab::Plc) < at(Tab::Fluid) && at(Tab::Fluid) < at(Tab::Check));
    s.shutdown();
}

/// The workspace switch: PLC workspace on the PLC tab loads the PLC workspace and shows as on, a second press goes
/// back to Schematic; the tab row's switch marks the active one, and a saved workspace by its name while it is active.
#[test]
fn the_workspace_switch_shows_the_active_workspace() {
    let tmp = Tmp::new("tabs-workspace");
    let mut s = new_project(&tmp);
    let active = |s: &ShellModel| -> Vec<(String, bool)> {
        workspace_choices(s)
            .into_iter()
            .map(|c| (c.label, c.active))
            .collect()
    };
    assert_eq!(
        active(&s),
        [
            ("Schematic".to_owned(), true),
            ("PLC".to_owned(), false),
            ("Fluid power".to_owned(), false)
        ]
    );
    assert!(!button(&s, Tab::Plc, "plc.workspace").checked);
    done(&mut s, "plc.workspace", json!({}));
    assert_eq!(s.workspace(), "PLC");
    assert!(button(&s, Tab::Plc, "plc.workspace").checked);
    assert!(!button(&s, Tab::Fluid, "fluid.workspace").checked);
    assert_eq!(active(&s)[1], ("PLC".to_owned(), true));
    done(&mut s, "plc.workspace", json!({}));
    assert_eq!(s.workspace(), "Schematic");
    done(&mut s, "fluid.workspace", json!({}));
    assert!(button(&s, Tab::Fluid, "fluid.workspace").checked);
    done(&mut s, "view.workspace_save", json!({"name": "Bench"}));
    let shown = active(&s);
    assert_eq!(shown.last(), Some(&("Bench".to_owned(), true)));
    assert_eq!(shown.iter().filter(|(_, on)| *on).count(), 1, "{shown:?}");
    s.shutdown();
}

/// A rack run: Valve terminal and Air supply were greyed on a page that is no fluid page and did not say why.
/// The Fluid tab's place buttons work from any page: on a project without a fluid page Air supply makes one, says so
/// and opens the device browser there; from another page they go to the fluid page. The Tube, a tool of the page in
/// front, is greyed elsewhere with the fluid page as its reason.
#[test]
fn the_fluid_buttons_find_or_make_their_fluid_page() {
    let tmp = Tmp::new("tabs-fluid");
    let mut s = new_project(&tmp);
    for id in ["fluid.symbol", "fluid.air_supply", "fluid.valve_terminal"] {
        assert!(button(&s, Tab::Fluid, id).enabled, "{id}");
    }
    let tube = button(&s, Tab::Fluid, "tool.fluid_line");
    assert!(!tube.enabled);
    assert_eq!(
        tube.reason.as_deref(),
        Some(strings::text(ew_viewmodel::key!("reason-not-fluid-page")))
    );
    let first = s.current_folio().map(str::to_owned);
    done(&mut s, "fluid.air_supply", json!({}));
    let made = s.current_folio().map(str::to_owned);
    assert_ne!(made, first, "a fluid page made and shown");
    assert_eq!(
        s.page_rows()
            .get(s.page_index())
            .map(|r| ew_viewmodel::ew_api::output::page_kind_name(&r.kind))
            .as_deref(),
        Some("fluid")
    );
    assert!(s.picker().is_some(), "the device browser is open");
    let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(toast.starts_with("Fluid page"), "{toast}");
    assert!(button(&s, Tab::Fluid, "tool.fluid_line").enabled);
    // From another page Fluid symbol goes back to it, making no second one.
    done(&mut s, "ui.dismiss", json!({}));
    done(
        &mut s,
        "page.goto",
        json!({"folio": first.clone().unwrap_or_default()}),
    );
    let pages = s.page_rows().len();
    done(&mut s, "fluid.symbol", json!({}));
    assert_eq!(s.current_folio().map(str::to_owned), made);
    assert_eq!(s.page_rows().len(), pages, "no second fluid page");
    s.shutdown();
}

/// The PLC tab's menu buttons list their targets: Rack lists the stations, and a choice opens that station's view in a
/// tab beside the page; without a station the button is greyed with the reason. The view's commands act on the
/// module under its cursor: refused with the reason until the cursor stands on one.
#[test]
fn the_rack_button_lists_the_stations() {
    let tmp = Tmp::new("tabs-rack");
    let mut empty = new_project(&tmp);
    let rack = button(&empty, Tab::Plc, "plc.rack_editor");
    assert!(!rack.enabled);
    assert_eq!(
        rack.reason.as_deref(),
        Some(strings::text(ew_viewmodel::key!("reason-no-station")))
    );
    empty.shutdown();
    let tmp = Tmp::new("tabs-rack-sample");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    let rack = button(&s, Tab::Plc, "plc.rack_editor");
    let ButtonKind::Menu(items) = rack.kind else {
        panic!("Rack is a menu button")
    };
    let first = items.first().expect("a station");
    assert!(first.enabled && !first.label.is_empty(), "{first:?}");
    done(&mut s, first.id, first.params.clone());
    assert!(s.dialog().is_none(), "no dialog lies over the window");
    assert!(
        s.station_tab().is_some_and(|t| t.station.is_some()),
        "the station's view is on show"
    );
    let tabs = s.area().expect("the canvas area").focused_group().tabs.len();
    assert_eq!(tabs, 2, "beside the page's tab");
    // The view opens with the station selected, its cursor on the head, which stays where it is.
    let station = s.station_tab().and_then(|t| t.station).expect("the station");
    assert_eq!(s.selection().items, vec![ew_dl::EntityRef(station)]);
    let remove = ew_viewmodel::actions::find("plc.module_remove").expect("Remove module");
    assert_eq!(
        (remove.enabled)(&s),
        Err(ew_viewmodel::key!("reason-rack-head").into())
    );
    done(&mut s, "plc.rack_select", json!({"slot": 1}));
    assert_eq!((remove.enabled)(&s), Ok(()));
    // The module is the window's selection, as a click on a page selects a device.
    let module = s.station_device().expect("the module in slot 1");
    assert_eq!(s.selection().items, vec![ew_dl::EntityRef(module)]);
    s.shutdown();
}

/// A PLC programmer's run: Attach modules stood greyed on the PLC tab and said nothing of why. Every greyed button of
/// every tab, and every greyed entry of a button's menu, carries its reason, which its tooltip and a click say (the
/// frames show the persona never pointed at it); on the sample, whose cards all sit in a station, Attach modules says
/// that no module waits for one and where a module is added to a station: its Rack.
#[test]
fn every_greyed_button_says_why() {
    let tmp = Tmp::new("tabs-greyed-why");
    let mut s = tmp.sample_in(Mode::Gui, true, "104");
    for tab in Tab::ALL {
        for b in buttons(&s, tab) {
            if !b.enabled {
                assert!(
                    b.reason.as_deref().is_some_and(|r| !r.is_empty()),
                    "{} on {tab:?} is greyed without a reason",
                    b.id
                );
            }
            if let ButtonKind::Menu(items) | ButtonKind::Split(items) = &b.kind {
                for i in items.iter().filter(|i| !i.enabled && !i.params.is_null()) {
                    assert!(
                        i.reason.as_deref().is_some_and(|r| !r.is_empty()),
                        "{} › {} on {tab:?} is greyed without a reason",
                        b.id,
                        i.label
                    );
                }
            }
        }
    }
    let attach = button(&s, Tab::Plc, "plc.attach_cards");
    assert!(!attach.enabled);
    assert_eq!(
        attach.reason.as_deref(),
        Some(
            "No PLC module waits for a station: a module is added to a station in its rack, with Rack on the PLC tab"
        )
    );
    s.shutdown();
}
