// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Edit part… from an outcome (doc 07 §5.7): a finding or a refusal that comes from a part's missing datum offers Edit
//! part…, which opens Parts on that part at the field, ringed while the part lacks it. Each journey with a part the
//! person made: his own pilot lamp without holes in the door, his own cabinet without a depth.

use crate::common::{Tmp, done, form};

use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::ew_api::part_fields::Group;
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::parts_place_state::{Origin, SaysKind};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::json;

/// The open part's number and the field it was opened at.
fn opened_at(s: &ShellModel) -> (String, Option<&'static str>) {
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("Parts on a part");
    (open.sheet.text("part_number").to_owned(), open.field)
}

/// Journey 2 of the design: his own pilot lamp, made from the starter's and without its hole, is given to the sample's
/// -102E1 in the door; the check's finding about it offers Edit part…, which opens his lamp at its holes with the strip
/// "Opened from a finding on page 904 …" and Back to Messages. A hole typed and saved, the finding is gone.
#[test]
fn a_finding_about_his_lamp_without_holes_opens_parts_at_the_holes() {
    let tmp = Tmp::new("edit-part-finding");
    let mut s = tmp.sample_in(Mode::Gui, true, "904");
    crate::common::own_of(&mut s, "EW-GEN-LMP-1", "PL-22-GN");
    done(&mut s, "parts.open", json!({"part": "PL-22-GN"}));
    done(&mut s, "parts.row", json!({"table": "mech.holes", "remove": 1}));
    save(&mut s);
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "select.set", json!({"refs": ["tag:-102E1"]}));
    done(&mut s, "part.choose", json!({"use": 0}));
    done(&mut s, "part.pick", json!({"part": "PL-22-GN"}));
    done(&mut s, "messages.show", json!({"on": true}));
    let row = s
        .nav(NavKind::Messages)
        .and_then(|n| n.table())
        .and_then(|t| {
            t.nodes
                .iter()
                .find(|n| n.role == NavRole::Finding && n.cells[1] == "EW-LAY-017")
                .cloned()
        })
        .expect("EW-LAY-017 about the lamp");
    assert_eq!(row.cells[5], "Edit part\u{2026}", "the row offers Edit part…");
    done(&mut s, "messages.fix", json!({"key": row.key}));
    let (number, field) = opened_at(&s);
    assert_eq!(number, "PL-22-GN");
    assert!(field.is_some_and(|f| f.starts_with("mech.holes[].")), "{field:?}");
    let place = s.parts_place().expect("Parts");
    assert!(matches!(place.origin, Origin::Finding { .. }));
    assert!(
        place
            .strip()
            .is_some_and(|t| t.starts_with("Opened from a finding on page 904")),
        "{:?}",
        place.strip()
    );
    assert_eq!(place.back_label(), "Back to Messages");
    done(&mut s, "parts.row", json!({"table": "mech.holes"}));
    for (f, v) in [
        ("mech.holes[0].x", "15"),
        ("mech.holes[0].y", "15"),
        ("mech.holes[0].hole.kind", "cutout"),
        ("mech.holes[0].hole.size", "22"),
    ] {
        done(&mut s, "parts.field", json!({"field": f, "value": v}));
    }
    save(&mut s);
    done(&mut s, "parts.back", json!({}));
    assert!(s.parts_place().is_none(), "back on the project");
    done(&mut s, "messages.check", json!({}));
    let still = s.nav(NavKind::Messages).and_then(|n| n.table()).is_some_and(|t| {
        t.nodes
            .iter()
            .any(|n| n.role == NavRole::Finding && n.cells[1] == "EW-LAY-017")
    });
    assert!(!still, "the finding is gone");
    s.shutdown();
}

/// His own cabinet made without a depth: Surface… of its bottom is refused, and the refusal's toast offers Edit
/// part…, which opens the cabinet in Parts at Depth, ringed.
#[test]
fn a_refusal_for_his_cabinet_without_a_depth_opens_parts_at_depth() {
    let tmp = Tmp::new("edit-part-refusal");
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Gui, tmp.config().with_libraries(Some(mine)));
    done(
        &mut s,
        "file.new",
        json!({"dir": tmp.0.join("p.ew"), "template": "builtin"}),
    );
    done(&mut s, "parts.new", json!({"start": "enclosure"}));
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", "ENC-8-10"),
        ("sections.enclosure.width", "800"),
        ("sections.enclosure.height", "1000"),
    ] {
        done(&mut s, "parts.field", json!({"field": f, "value": v}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(
        &mut s,
        "page.new",
        json!({"folio": "301", "type": "panel_layout", "title": "Cabinet layout"}),
    );
    done(
        &mut s,
        "layout.enclosure_new",
        json!({"new_location": "CAB1", "part": "ENC-8-10"}),
    );
    done(&mut s, "layout.surface_page", json!({}));
    let bottom = form(&s).fields[0]
        .options
        .iter()
        .map(|(v, _)| v.clone())
        .find(|v| v.ends_with("/bottom"))
        .expect("the cabinet's bottom");
    done(&mut s, "ui.dismiss", json!({}));
    let out = s.run_said(
        Some("layout.surface_page"),
        |s| s.dispatch("layout.surface_page", &json!({"surface": bottom})),
        |_| false,
    );
    assert_ne!(out, Outcome::Done, "a bottom without a depth");
    let toast = s.toast().cloned().expect("the refusal's toast");
    assert_eq!(toast.actions(), ["edit_part"]);
    assert_eq!(toast.label("edit_part"), "Edit part\u{2026}");
    assert!(s.banner().is_none(), "said once, in the toast");
    done(
        &mut s,
        "notifications.run",
        json!({"entry": toast.serial, "action": "edit_part"}),
    );
    assert_eq!(
        opened_at(&s),
        ("ENC-8-10".to_owned(), Some("sections.enclosure.depth"))
    );
    s.shutdown();
}

/// Save of the open part, with its card applied where the project's devices use the part.
fn save(s: &mut ShellModel) {
    done(s, "parts.save", json!({}));
    if s.property_grid().card().is_some() {
        done(s, "preview.apply", json!({}));
    }
}

/// The devices the project uses the part numbered `number` for, by their tags, as its sheet's heading has them.
fn users_of(s: &mut ShellModel, number: &str) -> Vec<String> {
    let shown = s.parts_place().is_some();
    done(s, "parts.open", json!({"part": number}));
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("Parts on a part");
    let users = open.used_by.iter().map(|(_, tag)| tag.clone()).collect();
    if !shown {
        done(s, "parts.back", json!({}));
    }
    users
}

/// Edit part… on a starter part, which cannot be changed, is no dead end: Make my own from it keeps in mind which
/// devices use that part, its next step gives them the new one and goes back to the page. Saved by itself, those
/// devices stay on the part they have, and the toast offers it for them in Replace. Made in passing from a part no
/// device uses, Save is Save; of several devices the button counts them.
#[test]
fn his_own_of_a_starter_part_goes_to_the_devices_that_use_it() {
    let tmp = Tmp::new("own-for-devices");
    let mut s = tmp.sample_in(Mode::Gui, true, "904");
    let field = "sections.cable.outer_diameter";
    let users = users_of(&mut s, "EW-GEN-CBL-17");
    assert_eq!(users, ["-101W1"]);
    let own = |s: &mut ShellModel, starter: &str, number: &str| {
        done(s, "parts.open", json!({"part": starter, "field": field}));
        assert!(!s.parts_place().and_then(|p| p.sheet.as_ref()).unwrap().editable());
        done(s, "parts.own", json!({}));
        for (f, v) in [("manufacturer", "Example"), ("part_number", number)] {
            done(s, "parts.field", json!({"field": f, "value": v}));
        }
        s.parts_place().unwrap().save_label()
    };
    let label = own(&mut s, "EW-GEN-CBL-17", "OWN-CBL-A");
    assert_eq!(label, "Save and use for -101W1");
    // Saved by itself: nobody uses it yet, and the toast offers it.
    save(&mut s);
    let toast = s.toast().cloned().expect("the toast of Save");
    assert_eq!(users_of(&mut s, "OWN-CBL-A"), Vec::<String>::new());
    assert_eq!(toast.label("use_for"), "Use it for -101W1\u{2026}");
    done(
        &mut s,
        "notifications.run",
        json!({"entry": toast.serial, "action": "use_for"}),
    );
    match s.dialog() {
        Some(ew_viewmodel::shell::Dialog::Parts(
            ew_viewmodel::shell::parts::dialogs::PartsDialog::PartChoose(c),
        )) => assert!(
            c.offers.iter().any(|o| o.part_number == "OWN-CBL-A"),
            "his is listed"
        ),
        other => panic!("Replace: {other:?}"),
    }
    done(&mut s, "ui.dismiss", json!({}));
    if s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    // The next step: saved, given to them all, and back on the page.
    own(&mut s, "EW-GEN-CBL-17", "OWN-CBL-B");
    done(&mut s, "parts.save", json!({"use": true}));
    assert!(s.parts_place().is_none(), "back on the page");
    assert_eq!(users_of(&mut s, "OWN-CBL-B"), users);
    assert_eq!(users_of(&mut s, "EW-GEN-CBL-17"), Vec::<String>::new());
    // A part no device uses, and one of several.
    assert_eq!(own(&mut s, "EW-GEN-CBL-17", "OWN-CBL-C"), "Save");
    done(&mut s, "parts.discard", json!({}));
    done(&mut s, "parts.back", json!({}));
    let several = users_of(&mut s, "EW-GEN-CYS-1").len();
    assert!(several > 1);
    assert_eq!(
        own(&mut s, "EW-GEN-CYS-1", "OWN-CYS"),
        format!("Save and use for {several} devices")
    );
    s.shutdown();
}

/// A starter part looked up in Parts and taken as the example of a part of his own: Save is the main button, Save and
/// use for the devices of the starter part stands beside it and still gives his to them.
#[test]
fn his_own_of_a_part_he_looked_up_as_an_example_is_saved_first() {
    let tmp = Tmp::new("own-from-example");
    let mut s = tmp.sample_in(Mode::Gui, true, "904");
    done(&mut s, "parts.open", json!({}));
    done(&mut s, "parts.open", json!({"part": "EW-GEN-CBL-17"}));
    done(&mut s, "parts.own", json!({}));
    for (f, v) in [("manufacturer", "Example"), ("part_number", "OWN-CBL-X")] {
        done(&mut s, "parts.field", json!({"field": f, "value": v}));
    }
    let place = s.parts_place().expect("Parts");
    assert_eq!(place.save_label(), "Save");
    let beside = place.sheet.as_ref().and_then(|o| o.use_label());
    assert_eq!(beside.as_deref(), Some("Save and use for -101W1"));
    done(&mut s, "parts.save", json!({"use": true}));
    assert_eq!(users_of(&mut s, "OWN-CBL-X"), ["-101W1"]);
    s.shutdown();
}

/// Another cable for -101W1, his own and thicker: what follows names the cores that take the new size, under Wires.
#[test]
fn a_thicker_cable_says_which_cores_change() {
    let tmp = Tmp::new("thicker-cable");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    done(&mut s, "parts.open", json!({"part": "EW-GEN-CBL-17"}));
    done(&mut s, "parts.own", json!({}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "OWN-CBL-6"),
        ("cable.csa", "6"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    save(&mut s);
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "select.set", json!({"refs": ["tag:-101W1"]}));
    done(&mut s, "part.choose", json!({"use": 0}));
    done(&mut s, "part.search", json!({"text": "OWN-CBL-6"}));
    let idx = match s.dialog() {
        Some(ew_viewmodel::shell::Dialog::Parts(
            ew_viewmodel::shell::parts::dialogs::PartsDialog::PartChoose(c),
        )) => (c.offers.iter())
            .position(|o| o.part_number == "OWN-CBL-6")
            .expect("his cable is offered"),
        other => panic!("the part dialog: {other:?}"),
    };
    done(&mut s, "part.search", json!({"row": idx + 1}));
    let words = s.part_replace_words(idx).expect("what follows");
    let wires = (words.sections.iter())
        .find(|x| x.heading == "Wires")
        .expect("the wires");
    let said: Vec<&str> = wires.lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(
        said,
        ["-101W1 takes the cores of its part, so cores BK, BN, BU, GNYE and GY change from 2.5 mm² to 6 mm²"]
    );
    s.shutdown();
}

/// A corrected cable part saved in Parts: the toast names the cable that took its new cores.
#[test]
fn a_saved_cable_part_says_which_cable_took_its_cores() {
    let tmp = Tmp::new("saved-cable-cores");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    crate::common::own_of(&mut s, "EW-GEN-CBL-17", "OWN-CBL-4");
    done(&mut s, "cable.new", json!({"part": "OWN-CBL-4"}));
    done(&mut s, "parts.open", json!({"part": "OWN-CBL-4"}));
    done(&mut s, "parts.field", json!({"field": "cable.csa", "value": "6"}));
    done(&mut s, "parts.save", json!({}));
    let said = toasts(&s);
    assert!(said.contains("takes the cores of its part"), "{said}");
    // Cores that had no size get one, and lose it again: each is said.
    done(&mut s, "parts.back", json!({}));
    crate::common::own_of(&mut s, "EW-GEN-CBL-27", "OWN-BUS");
    done(&mut s, "cable.new", json!({"part": "OWN-BUS"}));
    done(&mut s, "parts.open", json!({"part": "OWN-BUS"}));
    for (size, words) in [("0.5", "get 0.5 mm²"), ("", "no longer have 0.5 mm²")] {
        done(
            &mut s,
            "parts.field",
            json!({"field": "cable.csa", "value": size}),
        );
        done(&mut s, "parts.save", json!({}));
        let said = toasts(&s);
        assert!(said.contains(words), "{size:?}: {said}");
    }
    // Two cables of the part: the toast says the first and counts the other, the Notifications panel holds each.
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "cable.new", json!({"part": "OWN-BUS"}));
    done(&mut s, "parts.open", json!({"part": "OWN-BUS"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "cable.csa", "value": "0.75"}),
    );
    done(&mut s, "parts.save", json!({}));
    let said = toasts(&s);
    assert!(said.contains("-W2 takes the cores of its part"), "{said}");
    assert!(!said.contains("-W3 takes the cores of its part"), "{said}");
    assert!(
        said.contains("1 more cable takes the cores of its part"),
        "{said}"
    );
    let held: Vec<String> = (s.notifications().visible().iter())
        .map(|n| n.line().into_owned())
        .collect();
    let held = held.join("\n");
    assert_eq!(held.matches("get 0.75 mm²").count(), 2, "{held}");
    s.shutdown();
}

/// Every toast on show, a line each.
fn toasts(s: &ew_viewmodel::shell::ShellModel) -> String {
    let shown = s.notifications().visible();
    shown.iter().map(|n| n.shown()).collect::<Vec<_>>().join("\n")
}

/// Save gives a part only to devices that can take it: a part made in passing for a part made in the part dialog (an
/// end plate) is saved for that part, and one whose Kind is then set to a rail is saved alone, back in the dialog. So is
/// an end plate made from another for the terminals themselves, and one's own breaker drawn as a coil for the breakers:
/// asked to give it to them all the same, Save refuses in the words the part dialog greys the part with.
#[test]
fn save_gives_a_part_only_to_devices_that_can_take_it() {
    let tmp = Tmp::new("save-for-devices");
    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    done(
        &mut s,
        "select.set",
        json!({"refs": ["tag:-X1021:1", "tag:-X1021:2"]}),
    );
    done(&mut s, "part.choose", json!({}));
    let users = match s.dialog() {
        Some(ew_viewmodel::shell::Dialog::Parts(
            ew_viewmodel::shell::parts::dialogs::PartsDialog::PartChoose(c),
        )) => c.target_text.clone(),
        other => panic!("the part dialog: {other:?}"),
    };
    let label = |s: &ShellModel| s.parts_place().expect("Parts").save_label();
    let fill = |s: &mut ShellModel, fields: &[(&str, &str)]| {
        for (field, value) in fields {
            done(s, "parts.field", json!({"field": field, "value": value}));
        }
    };
    done(&mut s, "parts.new", json!({"start": "terminal"}));
    fill(&mut s, &[("manufacturer", "Example"), ("part_number", "OWN-DEV")]);
    assert_eq!(label(&s), format!("Save and use for {users}"));
    done(&mut s, "parts.row", json!({"table": "accessories"}));
    done(
        &mut s,
        "parts.new",
        json!({"start": "accessory", "for_field": "accessories[0].part"}),
    );
    fill(&mut s, &[("manufacturer", "Example"), ("part_number", "OWN-END")]);
    assert_eq!(label(&s), "Save", "it goes to the part it is made for");
    done(&mut s, "parts.save", json!({}));
    assert_eq!(label(&s), format!("Save and use for {users}"));
    done(&mut s, "parts.row", json!({"table": "accessories", "remove": 1}));
    fill(&mut s, &[("kind", "rail")]);
    assert_eq!(label(&s), "Save", "no device takes a rail");
    done(&mut s, "parts.save", json!({}));
    assert!(
        matches!(
            s.dialog(),
            Some(ew_viewmodel::shell::Dialog::Parts(
                ew_viewmodel::shell::parts::dialogs::PartsDialog::PartChoose(_)
            ))
        ),
        "back in the part dialog, nothing refused"
    );
    assert_eq!(users_of(&mut s, "OWN-DEV"), Vec::<String>::new());
    let refused = |s: &mut ShellModel| match s.dispatch("parts.save", &json!({"use": true})) {
        Outcome::Refused { reason } => reason.english(),
        other => panic!("not refused: {other:?}"),
    };
    done(&mut s, "parts.new", json!({"start": "device"}));
    done(&mut s, "parts.open", json!({"part": "EW-GEN-EP-1"}));
    done(&mut s, "parts.new", json!({"like": true}));
    fill(&mut s, &[("manufacturer", "Example"), ("part_number", "OWN-EP")]);
    assert_eq!(label(&s), "Save", "no terminal takes an end plate");
    let why = refused(&mut s);
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "part.search", json!({"text": "OWN-EP", "fits": false}));
    let Some(ew_viewmodel::shell::Dialog::Parts(
        ew_viewmodel::shell::parts::dialogs::PartsDialog::PartChoose(c),
    )) = s.dialog()
    else {
        panic!("back in the part dialog")
    };
    let greyed = c.misfit(0).expect("greyed there");
    assert!(
        why.starts_with("Does not fit 2 of 2") && why == greyed,
        "{why} / {greyed}"
    );
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(users_of(&mut s, "OWN-EP"), Vec::<String>::new());
    done(&mut s, "parts.open", json!({"part": "EW-GEN-MCB-1"}));
    done(&mut s, "parts.own", json!({}));
    fill(&mut s, &[("manufacturer", "Example"), ("part_number", "OWN-MCB")]);
    assert!(label(&s).starts_with("Save and use for "), "{}", label(&s));
    fill(&mut s, &[("pieces[0].what", "ew.fn.coil")]);
    assert_eq!(label(&s), "Save");
    let why = refused(&mut s);
    assert!(why.contains("A part of another kind: "), "{why}");
    s.shutdown();
}

/// His own of the starter part `starter`, numbered `number`, saved and given to all that uses it: the button's label
/// and the toast's words.
fn own_and_use(s: &mut ShellModel, starter: &str, number: &str) -> (String, String) {
    done(s, "parts.open", json!({"part": starter}));
    done(s, "parts.own", json!({}));
    for (f, v) in [("manufacturer", "Example"), ("part_number", number)] {
        done(s, "parts.field", json!({"field": f, "value": v}));
    }
    let label = s.parts_place().expect("Parts").save_label();
    done(s, "parts.save", json!({"use": true}));
    assert!(s.parts_place().is_none(), "back on the page");
    let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    (label, toast)
}

/// A duct and a rail take the size and the profile of the part they get, in the same step, and the message counts them:
/// by Save and use for on one's own part, by another part in the Part row of Properties, and where the part they have
/// is given another size. A part of the same size leaves a width set by hand.
#[test]
fn a_duct_and_a_rail_take_the_size_of_their_new_part() {
    let tmp = Tmp::new("own-duct-size");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    // The carriers of the page's plate, the rails first, each with the size it is drawn and printed in.
    let sizes = |s: &ShellModel| -> Vec<String> {
        let t = s.panel_tables().expect("the plate of 902");
        let mm = |v: Option<i128>| v.map_or(0, |v| v / 1_000_000);
        (t.carriers.iter())
            .map(|c| match &c.profile {
                Some(p) => format!("{p:?}"),
                None => format!("{} × {}", mm(c.width), mm(c.height)),
            })
            .collect()
    };
    let before = sizes(&s);
    assert_eq!(before, ["Ts35x7_5", "Ts35x7_5", "40 × 60"]);
    let own = |s: &mut ShellModel, starter: &str, fields: &[(&str, &str)]| {
        done(s, "parts.open", json!({"part": starter}));
        done(s, "parts.own", json!({}));
        for (f, v) in [("manufacturer", "Example")].iter().chain(fields) {
            done(s, "parts.field", json!({"field": f, "value": v}));
        }
        done(s, "parts.save", json!({"use": true}));
        s.toast().map(|t| t.text.clone()).unwrap_or_default()
    };
    let size = [
        ("part_number", "OWN-DUCT"),
        ("mech.width", "60"),
        ("mech.height", "80"),
    ];
    let toast = own(&mut s, "EW-GEN-DUCT-1", &size);
    assert_eq!(sizes(&s), ["Ts35x7_5", "Ts35x7_5", "60 × 80"]);
    assert!(
        toast.ends_with("changed to the size of the new part: 1."),
        "{toast}"
    );
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(sizes(&s), before, "one step");
    done(&mut s, "edit.redo", json!({}));
    let deep = [("part_number", "OWN-RAIL"), ("sections.rail.profile", "ts35x15")];
    let toast = own(&mut s, "EW-GEN-RAIL-1", &deep);
    assert_eq!(sizes(&s), ["Ts35x15", "Ts35x15", "60 × 80"]);
    assert!(
        toast.ends_with("changed to the size of the new part: 2."),
        "{toast}"
    );
    // The Part row gives the duct the starter part again.
    let duct = s.panel_tables().expect("the plate").carriers[2].id.to_string();
    done(&mut s, "select.set", json!({"ids": [duct]}));
    done(
        &mut s,
        "props.set",
        json!({"row": "carrier/derived.part", "value": "EW-GEN-DUCT-1"}),
    );
    assert_eq!(sizes(&s)[2], "40 × 60");
    let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(
        toast.ends_with("changed to the size of the new part: 1."),
        "{toast}"
    );
    // A width set by hand stays on another part of the same size.
    done(
        &mut s,
        "props.set",
        json!({"row": "carrier/derived.width", "value": "45"}),
    );
    own(&mut s, "EW-GEN-DUCT-1", &[("part_number", "OWN-DUCT-2")]);
    assert_eq!(sizes(&s)[2], "45 × 60");
    // The part it has, made higher, which leaves the width set by hand, then wider.
    for (field, size) in [("mech.height", "45 × 80"), ("mech.width", "80 × 80")] {
        done(&mut s, "parts.open", json!({"part": "OWN-DUCT-2"}));
        done(&mut s, "parts.field", json!({"field": field, "value": "80"}));
        done(&mut s, "parts.save", json!({}));
        done(&mut s, "parts.back", json!({}));
        assert_eq!(sizes(&s)[2], size);
    }
}

/// The project as saved, read on its own.
fn saved(tmp: &Tmp, s: &mut ShellModel) -> ew_viewmodel::ew_api::Session {
    done(s, "file.save", json!({}));
    ew_viewmodel::ew_api::Session::open_read_only(&tmp.sample_copy(), "test")
        .expect("the saved project")
        .0
}

/// The number and the variant of the own part of the device `tag`, and how many conductors with a shield it has.
fn own_part_of(p: &ew_viewmodel::ew_api::Session, tag: &str) -> (String, Option<String>) {
    let q = p.query();
    let (_, d) = q
        .devices()
        .iter()
        .find(|(id, _)| p.device_tag(id.as_uuid()).as_deref() == Some(tag))
        .unwrap_or_else(|| panic!("no {tag}"));
    let u = d.own_part().expect("a part of its own");
    let number = q
        .parts()
        .get(u.part.copy)
        .expect("the copy")
        .item
        .part_number
        .to_string();
    (number, u.part.variant.as_ref().map(ToString::to_string))
}

/// Save and use for keeps the variant each use chose: the blue terminal -X1011:N stays blue on his own copy of the
/// terminal's part, which has that variant; where his has it not, the message names the terminal that lost it.
#[test]
fn a_use_keeps_its_variant_on_his_own_part_or_the_message_names_it() {
    let tmp = Tmp::new("own-variant");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    let (_, toast) = own_and_use(&mut s, "EW-GEN-TRM-1", "OWN-TRM");
    assert!(!toast.contains("variant"), "{toast}");
    // Many devices are counted, so that the toast has room for the part and what follows.
    assert!(toast.contains(" devices now have OWN-TRM"), "{toast}");
    let blue = ("OWN-TRM".to_owned(), Some("BU".to_owned()));
    let p = saved(&tmp, &mut s);
    assert_eq!(own_part_of(&p, "-X1011:N"), blue);
    // The lists order his part for the blue one too, not the number of the part his was made from.
    let q = p.query();
    let own = q
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == "OWN-TRM")
        .expect("his part")
        .1;
    assert_eq!(own.item.with_variant(Some("BU")).part_number.as_str(), "OWN-TRM");
    drop(q);
    drop(p);
    // Replaced by hand with a part without that variant: said.
    done(&mut s, "parts.open", json!({"part": "OWN-TRM"}));
    done(&mut s, "part.replace", json!({}));
    done(&mut s, "part.pick", json!({"part": "EW-GEN-TRM-2"}));
    let said = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(
        said.contains("The variant BU was removed from -X1011:N"),
        "{said}"
    );
}

/// A cable of his own with a size on every core but one, as an older or imported part may be, opened at its cores'
/// cross-section as Edit part… of the finding opens it: the field is empty, the other cores' size beside it, and says
/// what follows, so the line at the foot of the group names it no more. A size typed, nothing is said.
#[test]
fn a_core_without_a_size_is_said_at_the_empty_cross_section() {
    let tmp = Tmp::new("core-size-field");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    crate::common::own_of(&mut s, "EW-GEN-CBL-17", "OWN-CBL-1");
    let (copy, mut item) = {
        let p = saved(&tmp, &mut s);
        let q = p.query();
        let (id, c) = (q.parts().iter())
            .find(|(_, c)| c.item.part_number.as_str() == "OWN-CBL-1")
            .expect("his part");
        (id.as_uuid(), serde_json::to_value(&c.item).expect("JSON"))
    };
    let core = item["sections"]["cable_cores"][0].as_object_mut();
    core.expect("a core").remove("csa");
    let edit = json!({"copy": copy.to_string(), "part": item});
    done(
        &mut s,
        "command.run",
        json!({"cmd": "part.edit_copy", "params": edit}),
    );
    let at = "sections.cable_cores[].csa";
    done(&mut s, "parts.open", json!({"part": "OWN-CBL-1", "field": at}));
    let sheet = |s: &ShellModel| (s.parts_place().and_then(|p| p.sheet.clone())).expect("Parts on the part");
    let open = sheet(&s);
    assert_eq!(open.field, Some(at));
    assert_eq!(open.sheet.text("cable.csa"), "");
    assert_eq!(open.sheet.cable.others.as_deref(), Some("2.5 mm\u{b2}"));
    let says = open.field_says("cable.csa").expect("the field's mark");
    assert_eq!(says.kind, SaysKind::Warning);
    assert!(
        says.whole.contains("Without a core cross-section"),
        "{}",
        says.whole
    );
    let foot = (open.form_says(Group::Cable)).map(|f| f.line).unwrap_or_default();
    assert!(!foot.contains("Cross-section"), "{foot}");
    done(
        &mut s,
        "parts.field",
        json!({"field": "cable.csa", "value": "2.5"}),
    );
    assert_eq!(sheet(&s).field_says("cable.csa"), None);
}

/// His own copy of a shielded cable's part takes the cable with a wire on its shield: a shield is no core on either
/// side. A part without a shield is refused with a sentence of its own, in the chooser as in the command.
#[test]
fn his_own_of_a_shielded_cable_takes_the_wire_on_the_shield() {
    let tmp = Tmp::new("own-shielded");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let (label, _) = own_and_use(&mut s, "EW-GEN-CBL-25", "OWN-CBL-SH");
    assert_eq!(label, "Save and use for -103W1");
    assert_eq!(own_part_of(&saved(&tmp, &mut s), "-103W1").0, "OWN-CBL-SH");
    done(&mut s, "select.set", json!({"refs": ["tag:-103W1"]}));
    done(&mut s, "part.choose", json!({"use": 0}));
    // Four cores and a green-yellow one, as many as its wires need, but no shield.
    let refused = s.dispatch("part.pick", &json!({"part": "EW-GEN-CBL-9"}));
    let Outcome::Failed { message } = &refused else {
        panic!("{refused:?}");
    };
    assert!(
        message.contains("cannot take EW-GEN-CBL-9")
            && message.contains("no shield left for a shield's wire"),
        "{message}"
    );
}

/// Save and use for reaches every kind of use a part has, not a device's alone: the end brackets of the strips, a rail
/// of the cabinet, a marker of the workshop stock; nothing uses the starter part any more, and one Undo gives it back.
/// It gives him the uses alone: a starter terminal goes on naming the starter's end plate.
#[test]
fn his_own_goes_to_the_strips_the_rails_and_the_stock_as_well() {
    let tmp = Tmp::new("own-every-use");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    for (starter, number, for_what) in [
        ("EW-GEN-EB-1", "OWN-EB", "strips"),
        ("EW-GEN-EP-1", "OWN-EP", "strips"),
        ("EW-GEN-RAIL-1", "OWN-RAIL", "rails and ducts"),
        ("EW-GEN-MRK-2", "OWN-MRK", "the workshop stock"),
    ] {
        let copy_of = |p: &ew_viewmodel::ew_api::Session, n: &str| {
            let q = p.query();
            let found = q.parts().iter().find(|(_, c)| c.item.part_number.as_str() == n);
            found.map(|(id, _)| id.as_uuid())
        };
        let held = |p: &ew_viewmodel::ew_api::Session| -> Vec<String> {
            (p.query().parts().iter())
                .map(|(_, c)| format!("{c:?}"))
                .collect()
        };
        let parts = held(&saved(&tmp, &mut s));
        let (label, toast) = own_and_use(&mut s, starter, number);
        assert!(
            label.starts_with("Save and use for ") && label.ends_with(for_what),
            "{label}"
        );
        assert!(toast.contains(number) && toast.contains(for_what), "{toast}");
        let p = saved(&tmp, &mut s);
        let uses = |n: &str| copy_of(&p, n).map(|c| p.part_uses(c)).unwrap_or_default();
        assert_eq!(uses(starter), Default::default(), "{starter} is used no more");
        let now = held(&p);
        assert!(
            parts.iter().all(|c| now.contains(c)),
            "{starter}: a part it had changed"
        );
        let his = uses(number);
        assert!(
            !his.strips.is_empty() || !his.others.is_empty(),
            "{number}: {his:?}"
        );
        drop(p);
        done(&mut s, "edit.undo", json!({}));
        let p = saved(&tmp, &mut s);
        let back = copy_of(&p, starter).map(|c| p.part_uses(c)).unwrap_or_default();
        assert_eq!(
            (back.strips.len(), back.others.len()),
            (his.strips.len(), his.others.len())
        );
        drop(p);
        done(&mut s, "edit.redo", json!({}));
    }
}
