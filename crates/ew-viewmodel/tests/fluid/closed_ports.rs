// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A closed port in Properties and on the valve's menu (doc 11 §8.4 rules 4 and 10): what its row says, Choose plug…
//! and Open the port of its actions menu, Open port 2 of the valve's; and a function text edited beside a value the
//! program prints under it.

use crate::common;

use common::{Tmp, done, tables, toast};
use ew_viewmodel::command_bar::{MenuSpot, canvas_menu};
use ew_viewmodel::properties::{RowMenuItem, find_row, menu_label, value_text};
use ew_viewmodel::shell::parts::dialogs::PartsDialog;
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellModel};
use serde_json::json;

fn select(s: &mut ShellModel, tag: &str) {
    done(s, "select.set", json!({"refs": [format!("tag:{tag}")]}));
}

/// The key of the row of port `port` on show in Properties, and what it says.
fn port(s: &ShellModel, port: &str) -> (String, String) {
    let sheet = s.property_grid().sheet().expect("a sheet");
    let row = (sheet.sections.iter().flat_map(|x| &x.rows))
        .find(|r| {
            r.key.starts_with("device/derived.port[")
                && matches!(&r.value, ew_api::output::RowValue::One { json, .. } if json["designation"] == port)
        })
        .unwrap_or_else(|| panic!("port {port}"));
    (row.key.clone(), value_text(row))
}

/// The entries of the port's actions menu that are a closed port's.
fn entries(s: &ShellModel, row: &str) -> Vec<&'static str> {
    (s.row_menu(row).into_iter())
        .filter(|i| matches!(i, RowMenuItem::ChoosePlug | RowMenuItem::OpenPort))
        .map(menu_label)
        .collect()
}

fn choose(s: &mut ShellModel, row: &str, item: RowMenuItem) {
    let index = s
        .row_menu(row)
        .iter()
        .position(|i| *i == item)
        .expect("the entry");
    done(s, "props.row", json!({"to": row}));
    done(s, "props.row_menu", json!({}));
    done(s, "props.choose", json!({"index": index}));
}

/// The tip of a port says what screws into it: a fitter read "-201K1:3 · Valve terminal supply plate" and could not tell
/// whether his silencer fits.
#[test]
fn the_tip_of_a_port_says_its_thread() {
    let tmp = Tmp::new("port-tip");
    let s = tmp.sample_in(Mode::Headless, true, "201");
    let page = s.canvas().expect("the page").page();
    let tip = |label: &str| {
        let cp = page.cps.iter().find(|c| c.label == label).expect("the port");
        ew_viewmodel::canvas::cp_tip(page, cp)
    };
    assert!(
        tip("-201K1:3").ends_with("port thread G1/4"),
        "{}",
        tip("-201K1:3")
    );
    let port = tip("-201K1-Q1:2");
    assert!(port.ends_with("a push-in port of 6 mm"), "{port}");
}

#[test]
fn a_closed_port_s_row_chooses_its_plug_and_opens_it() {
    let tmp = Tmp::new("closed-port-row");
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    done(&mut s, "props.show", json!({"on": true}));
    select(&mut s, "-201K1-Q3");
    let (row, said) = port(&s, "2");
    assert_eq!(
        said,
        "closed with plug EW-GEN-STP-2 \u{b7} behind it Compressed air, 6 bar"
    );
    assert_eq!(entries(&s, &row), ["Choose plug…", "Open the port"]);

    choose(&mut s, &row, RowMenuItem::ChoosePlug);
    let chooser = |s: &ShellModel| match s.dialog() {
        Some(Dialog::Parts(PartsDialog::PartChoose(c))) => (**c).clone(),
        other => panic!("the part dialog: {other:?}"),
    };
    let c = chooser(&s);
    assert_eq!(c.title(), "Another part for port 2 of -201K1-Q3");
    let offered = |number: &str| {
        let at = c.offers.iter().position(|o| o.part_number == number);
        at.unwrap_or_else(|| panic!("{number} is offered"))
    };
    let (fits, other) = (offered("EW-GEN-STP-2"), offered("EW-GEN-STP-1"));
    assert!(fits < other, "the one that fits first");
    assert_eq!(c.misfit(fits), None);
    assert_eq!(
        c.misfit(other).as_deref(),
        Some("It is a plug for port thread G1/8, but this is a push-in port of 6 mm.")
    );
    done(&mut s, "part.pick", json!({"part": "EW-GEN-STP-1"}));
    assert!(s.dialog().is_none());
    assert_eq!(toast(&s), "Plugged port 2 of -201K1-Q3 with EW-GEN-STP-1.");
    assert_eq!(
        port(&s, "2").1,
        "closed with plug EW-GEN-STP-1 \u{b7} behind it Compressed air, 6 bar"
    );

    choose(&mut s, &row, RowMenuItem::OpenPort);
    let (row, said) = port(&s, "2");
    assert_eq!(said, "Compressed air, 6 bar");
    assert_eq!(entries(&s, &row), [""; 0]);
    let drawn = (tables(&s).cps.iter())
        .find(|c| c.label.ends_with("-201K1-Q3:2"))
        .map(|c| c.rep.to_string())
        .expect("the valve's symbol");
    done(&mut s, "select.set", json!({"ids": [drawn]}));
    // The valve's menu: a plug for the open port, Open port for the closed one.
    let labels = |s: &ShellModel| -> Vec<String> {
        (canvas_menu(s, MenuSpot::Object, None).into_iter())
            .map(|i| i.label)
            .filter(|l| l.contains(" port "))
            .collect()
    };
    let open = |s: &mut ShellModel, label: &str| {
        let menu = canvas_menu(s, MenuSpot::Object, None);
        let item = menu.into_iter().find(|i| i.label == label).expect("the entry");
        assert_eq!(s.dispatch(item.id, &item.params), Outcome::Done);
    };
    assert_eq!(labels(&s), ["Plug port 2", "Open port 4"]);
    open(&mut s, "Plug port 2");
    assert_eq!(toast(&s), "Plugged port 2 of -201K1-Q3 with EW-GEN-STP-2.");
    open(&mut s, "Open port 4");
    assert_eq!(labels(&s), ["Plug port 4", "Open port 2"]);
    s.shutdown();
}

/// Rule 4: a cylinder's sizes stand under its function text on the page; the editor of the text opens on the person's
/// words alone, and what is typed there replaces them alone (the page's two lines: `fluid_printed.rs` of ew-api).
#[test]
fn a_function_text_is_edited_without_the_value_under_it() {
    let tmp = Tmp::new("function-text-value");
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    done(&mut s, "props.show", json!({"on": true}));
    select(&mut s, "-201M1");
    const ROW: &str = "device/function_text";
    let shown = |s: &ShellModel| {
        let sheet = s.property_grid().sheet().expect("a sheet");
        value_text(find_row(sheet, ROW).expect("Function text").1)
    };
    let was = shown(&s);
    assert!(!was.contains('\n') && !was.contains(" mm"), "{was}");
    done(&mut s, "props.edit", json!({"row": ROW}));
    assert_eq!(s.property_grid().edit().expect("the editor").buffer, was);
    done(&mut s, "props.input", json!({"text": "Lifting"}));
    done(&mut s, "props.commit", json!({}));
    assert_eq!(shown(&s), "Lifting");
    s.shutdown();
}

/// The fittings of a tube have one name a language: a field of the tube is called what the Tube table and the tube list
/// head its column with.
#[test]
fn a_tube_s_fittings_are_named_as_their_columns() {
    let named = |path: &str| ew_viewmodel::strings::field_label_texts("connection", path);
    for (path, words) in [
        ("fitting_a", ["Fitting at From", "Koppeling van"]),
        ("fitting_b", ["Fitting at To", "Koppeling naar"]),
    ] {
        assert_eq!(named(path), words);
        assert_eq!(named(&format!("kind.fluid.{path}")), words);
    }
}

/// Rule 11: the window says that the plug goes when a tube is drawn to its port, with Undo.
#[test]
fn a_tube_drawn_to_a_closed_port_says_that_its_plug_goes() {
    let tmp = Tmp::new("closed-port-tube");
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    done(&mut s, "tool.wire", json!({}));
    for pin in ["-201K1-Q3:2", "-201K1-Q4:4"] {
        done(&mut s, "cursor.set", json!({"pin": pin}));
        done(&mut s, "canvas.activate", json!({}));
    }
    let said = (s.notifications().visible().into_iter())
        .find(|n| {
            n.text
                .contains("The plug in port 2 of -201K1-Q3 is removed because a tube now starts there.")
        })
        .expect("the toast");
    assert!(
        said.text
            .contains("The plug in port 4 of -201K1-Q4 is removed because"),
        "{}",
        said.text
    );
    assert!(said.actions().contains(&"undo"), "{:?}", said.actions());
    s.shutdown();
}
