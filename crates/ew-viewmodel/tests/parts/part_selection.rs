// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Through the text interface: the part dialog and Parts on
//! writable copies of the sample, with the compiled-in starter catalogue (the viewmodel names no schema types, so the
//! fixture catalogue is written by the `ew-api` tests; these tests assert the starter's named rows). No test
//! pins the number of offers: they assert named rows and their order.

use crate::common;
use ew_viewmodel::shell::parts::dialogs::PartsDialog;

use common::{Tmp, done, refused};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::properties::{RowValue, find_row};
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellConfig, ShellModel};
use serde_json::{Value, json};

/// A writable copy of the sample on folio 101 with a 1P+N breaker placed from the starter part EW-GEN-MCB-2:
/// -101F2, beside -102F1's held copy of EW-GEN-MCB-1.
fn writable(tmp: &Tmp) -> ShellModel {
    breaker_placed(tmp.sample_in(Mode::Headless, true, "101"))
}

/// [`writable`] in a window without a folder of its own, so without My parts: a part made in Parts there is only in
/// this project (doc 07 §3.1).
fn writable_without_my_parts(tmp: &Tmp) -> ShellModel {
    let mut config = tmp.config();
    config.config_dir = None;
    let mut s = ShellModel::new(Mode::Headless, config);
    let dir = tmp.sample_copy();
    common::copy_dir(std::path::Path::new(common::SAMPLE), &dir);
    done(&mut s, "file.open", json!({"dir": dir.to_string_lossy()}));
    done(&mut s, "page.goto", json!({"folio": "101"}));
    breaker_placed(s)
}

/// The shell `s` on the sample's 101 with -101F2 placed where the sample has none, nothing selected.
fn breaker_placed(mut s: ShellModel) -> ShellModel {
    if s.dispatch("select.set", &json!({"refs": ["tag:-101F2"]})) != Outcome::Done {
        done(&mut s, "cursor.set", json!({"x_mm": 200.0, "y_mm": 100.0}));
        done(&mut s, "tool.place", json!({}));
        done(&mut s, "place.pick", json!({"part": "EW-GEN-MCB-2"}));
        done(&mut s, "canvas.activate", json!({"alt": true}));
        done(&mut s, "ui.dismiss", json!({}));
    }
    done(&mut s, "select.set", json!({"ids": []}));
    s
}

/// The describe lines of the open dialog that start with `prefix` (after the indent).
fn lines(s: &ShellModel, prefix: &str) -> Vec<String> {
    s.describe()
        .lines()
        .map(str::trim_start)
        .filter(|l| l.starts_with(prefix))
        .map(str::to_owned)
        .collect()
}

/// The part numbers of the `result` lines in order.
fn results(s: &ShellModel) -> Vec<String> {
    lines(s, "result ")
        .iter()
        .map(|l| l.split('"').nth(1).unwrap_or_default().to_owned())
        .collect()
}

/// The `result` line of part number `pn`.
fn result_of(s: &ShellModel, pn: &str) -> String {
    lines(s, "result ")
        .into_iter()
        .find(|l| l.split('"').nth(1) == Some(pn))
        .unwrap_or_else(|| panic!("no result {pn}"))
}

/// The 1-based index of the offer with part number `pn` in the open dialog.
fn index_of(s: &ShellModel, pn: &str) -> usize {
    results(s)
        .iter()
        .position(|r| r == pn)
        .unwrap_or_else(|| panic!("no offer {pn}"))
        + 1
}

/// The `<library>/<item>` text of the offer with part number `pn` (the settings form).
fn item_text(s: &ShellModel, pn: &str) -> String {
    let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = s.dialog() else {
        panic!("no part dialog")
    };
    let o = c.offers.iter().find(|o| o.part_number == pn).expect("the offer");
    let (l, i) = o.item.expect("a library item");
    format!("{l}/{i}")
}

fn parts_text(s: &ShellModel) -> String {
    let sheet = s.property_grid().sheet().expect("a sheet");
    let (_, row) = find_row(sheet, "device/parts").expect("the Parts row");
    match &row.value {
        RowValue::One { text, .. } => text.clone(),
        other => format!("{other:?}"),
    }
}

fn steps(s: &ShellModel) -> usize {
    s.recorded_commands().len()
}

fn last(s: &ShellModel) -> (String, Value) {
    let c = s.recorded_commands().last().expect("a committed step");
    (c.cmd.clone(), c.params.clone())
}

fn select(s: &mut ShellModel, tag: &str) {
    done(s, "select.set", json!({ "refs": [format!("tag:{tag}")] }));
}

/// A cable's part dialog offers cable parts only, the starter cables among them; before, every part was
/// offered and the matching cable could not be found among them.
#[test]
fn a_cable_is_offered_cable_parts_only() {
    let tmp = Tmp::new("part-sel-cable");
    let mut s = writable(&tmp);
    // The supply cable of the sample.
    let cable = "tag:-101W1";
    done(&mut s, "select.set", json!({ "refs": [cable] }));
    done(&mut s, "part.choose", json!({}));
    let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = s.dialog() else {
        panic!("no part dialog")
    };
    assert!(c.offers.iter().all(|o| o.kind == "cable"), "only cables");
    // The cables that cannot stand there too: the dialog lists those that can first (doc 07 §5.11).
    done(
        &mut s,
        "part.search",
        json!({ "text": "EW-GEN-CBL-11", "fits": false }),
    );
    assert!(
        results(&s).contains(&"EW-GEN-CBL-11".to_owned()),
        "the 4G1.5 starter cable"
    );
}

/// What the open dialog says under the part `pn` once chosen: whether it can stand there, and in which words.
fn said_under(s: &mut ShellModel, pn: &str) -> (bool, String) {
    let row = index_of(s, pn);
    done(s, "part.search", json!({ "row": row }));
    s.part_replace_words(row - 1).expect("its words").stands
}

/// A cable, a cabinet and its mounting plate have no function, but their parts are narrowed all the same: the line
/// under a part says what let it stand there, and of a part whose type is not known that. It said "-101W1 has no function
/// to fit yet: any part can stand there." beside the parts that cannot. -103W1 has a shield with a wire on it.
#[test]
fn the_line_under_a_part_says_what_let_it_stand() {
    let tmp = Tmp::new("part-sel-stands");
    let mut s = writable(&tmp);
    let room = |tag: &str| format!("It fits here. It has room for every wire of {tag}.");
    for (tag, part) in [("-101W1", "EW-GEN-CBL-12"), ("-103W1", "EW-GEN-CBL-23")] {
        select(&mut s, tag);
        done(&mut s, "part.choose", json!({}));
        assert_eq!(said_under(&mut s, part), (true, room(tag)));
        done(&mut s, "ui.dismiss", json!({}));
    }
    // A part whose type is not known yet, given to another device: it passes every kind.
    select(&mut s, "-101F2");
    done(&mut s, "part.placeholder", json!({"description": "To be chosen"}));
    for (tag, part, said) in [
        (
            "-UC1",
            "EW-GEN-ENC-1",
            "-UC1 takes an enclosure, and this is one.",
        ),
        ("-UC1", "TBD", "Its type is not known yet."),
        (
            "-UC1-U1",
            "EW-GEN-PLT-1",
            "-UC1-U1 takes a mounting plate, and this is one.",
        ),
    ] {
        select(&mut s, tag);
        done(&mut s, "part.choose", json!({ "use": 0 }));
        assert_eq!(
            said_under(&mut s, part),
            (true, format!("It fits here. {said}")),
            "{tag} {part}"
        );
        done(&mut s, "ui.dismiss", json!({}));
    }
    s.shutdown();
}

/// The part a thing has now changes nothing (doc 07 §5.11): on its row the lead says so, with no section under it,
/// Replace is greyed with it and a script's pick is refused in its words, for a breaker as for the cabinet -UC1. Before,
/// the lead read "-102F1 gets EW-GEN-MCB-1", and Replace committed nothing under a toast that said it had; then the
/// heading "On the layout" stood under the lead with nothing under it.
#[test]
fn the_part_in_use_changes_nothing() {
    let tmp = Tmp::new("part-sel-in-use");
    let mut s = writable(&tmp);
    // -X1011:N is a terminal in its part's blue variant, which the part chosen again keeps.
    let own = [
        ("-102F1", "EW-GEN-MCB-1"),
        ("-UC1", "EW-GEN-ENC-1"),
        ("-X1011:N", "EW-GEN-TRM-1"),
    ];
    for (tag, part) in own {
        select(&mut s, tag);
        done(&mut s, "part.choose", json!({ "use": 0 }));
        let row = index_of(&s, part);
        done(&mut s, "part.search", json!({ "row": row }));
        let said = format!("{tag} already has {part}");
        assert_eq!(lines(&s, "lead "), [format!("lead \"{said}\"")], "{tag}");
        let words = s.part_replace_words(row - 1).expect("its words");
        assert_eq!(words.sections, [], "{tag}: nothing follows");
        assert_eq!(
            lines(&s, "button \"Replace\""),
            [format!("button \"Replace\" disabled: {said}")],
            "{tag}"
        );
        let before = steps(&s);
        match s.dispatch("part.pick", &json!({})) {
            Outcome::Refused { reason } => assert_eq!(reason.english(), said, "{tag}"),
            other => panic!("{tag}: {other:?}"),
        }
        assert_eq!(steps(&s), before, "{tag}");
        done(&mut s, "ui.dismiss", json!({}));
    }
}

/// The part in use chosen again changes something where a cable lacks a core of it (EW-CORE-032 says so): its row is
/// not greyed and Replace gives the cable the core, after which it changes nothing again. Before, the row was greyed as
/// "-101W1 already has EW-GEN-CBL-17".
#[test]
fn the_part_in_use_gives_a_cable_the_core_it_lacks() {
    let tmp = Tmp::new("part-sel-core");
    let mut s = writable(&tmp);
    let (tag, part) = ("-101W1", "EW-GEN-CBL-17");
    let bk = |s: &mut ShellModel| {
        done(s, "file.save", json!({}));
        let (saved, _) =
            ew_viewmodel::ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("saved");
        let q = saved.query();
        (q.conductors().iter())
            .find(|(_, c)| {
                let cable = saved.device_tag(c.cable.as_uuid());
                cable.as_deref() == Some(tag) && c.core.as_str() == "BK"
            })
            .map(|(id, _)| id.as_uuid().to_string())
    };
    let lacking = bk(&mut s).expect("the core BK");
    done(
        &mut s,
        "command.run",
        json!({"cmd": "edit.delete", "params": {"targets": [{"kind": "conductor", "id": lacking}]}}),
    );
    assert_eq!(bk(&mut s), None);
    let choose = |s: &mut ShellModel| {
        select(s, tag);
        done(s, "part.choose", json!({ "use": 0 }));
        let row = index_of(s, part);
        done(s, "part.search", json!({ "row": row }));
    };
    choose(&mut s);
    // The part it has is not offered as a second one beside it.
    let words = s
        .part_replace_words(index_of(&s, part) - 1)
        .expect("the right side");
    assert_eq!(words.add_instead, None);
    done(&mut s, "part.pick", json!({}));
    assert!(bk(&mut s).is_some(), "the core is back");
    choose(&mut s);
    assert_eq!(
        lines(&s, "button \"Replace\""),
        [format!("button \"Replace\" disabled: {tag} already has {part}")]
    );
    s.shutdown();
}

/// On a released project without an open revision, a function whose template entry was not stored yet is still greyed
/// as already having its part: normaliser #18 opening the next revision for that alone is no change a person sees. A
/// cable lacking a core still un-greys on the same released project and gets its core back.
#[test]
fn the_part_in_use_stays_greyed_on_a_released_project() {
    let tmp = Tmp::new("part-sel-released");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    let bk = |s: &mut ShellModel| {
        done(s, "file.save", json!({}));
        let (saved, _) =
            ew_viewmodel::ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("saved");
        let q = saved.query();
        (q.conductors().iter())
            .find(|(_, c)| {
                let cable = saved.device_tag(c.cable.as_uuid());
                cable.as_deref() == Some("-101W1") && c.core.as_str() == "BK"
            })
            .map(|(id, _)| id.as_uuid().to_string())
    };
    let lacking = bk(&mut s).expect("the core BK");
    done(
        &mut s,
        "command.run",
        json!({"cmd": "edit.delete", "params": {"targets": [{"kind": "conductor", "id": lacking}]}}),
    );
    done(
        &mut s,
        "revision.set_author",
        json!({ "role": "author", "confirm": true }),
    );
    done(&mut s, "file.save", json!({}));
    done(
        &mut s,
        "revision.approve",
        json!({ "role": "customer", "typed": "V1.0" }),
    );
    done(
        &mut s,
        "revision.approve",
        json!({ "confirm": true, "date": "2026-11-20" }),
    );
    done(&mut s, "revision.release", json!({ "typed": "V1.0" }));
    done(
        &mut s,
        "revision.release",
        json!({ "confirm": true, "date": "2026-11-20" }),
    );

    // -X1011:L1 in the sample has template_entry: None on its function; assigning its own part changes nothing seen.
    select(&mut s, "-X1011:L1");
    done(&mut s, "part.choose", json!({ "use": 0 }));
    let row = index_of(&s, "EW-GEN-TRM-1");
    done(&mut s, "part.search", json!({ "row": row }));
    let said = "-X1011:L1 already has EW-GEN-TRM-1";
    assert_eq!(lines(&s, "lead "), [format!("lead \"{said}\"")]);
    assert_eq!(
        lines(&s, "button \"Replace\""),
        [format!("button \"Replace\" disabled: {said}")]
    );
    done(&mut s, "ui.dismiss", json!({}));

    // The cable lacking BK still un-greys on the released project and restores BK.
    select(&mut s, "-101W1");
    done(&mut s, "part.choose", json!({ "use": 0 }));
    let row = index_of(&s, "EW-GEN-CBL-17");
    done(&mut s, "part.search", json!({ "row": row }));
    done(&mut s, "part.pick", json!({}));
    assert!(bk(&mut s).is_some(), "the core is back");
    s.shutdown();
}

/// The dialog names its device as the project does while it is open: a script that re-tags -102F1 to -102F9 changes its
/// title and its lead together. Before, the title kept "Another part for -102F1" over a lead that read -102F9.
#[test]
fn the_title_follows_a_new_tag() {
    let tmp = Tmp::new("part-sel-retag");
    let mut s = writable(&tmp);
    select(&mut s, "-102F1");
    done(&mut s, "part.choose", json!({ "use": 0 }));
    done(
        &mut s,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": "tag:-102F1"}],
            "path": "tag.counter", "value": 9}}),
    );
    assert_eq!(lines(&s, "dialog "), ["dialog \"Another part for -102F9\""]);
    let row = index_of(&s, "EW-GEN-MCB-1");
    done(&mut s, "part.search", json!({ "row": row }));
    assert_eq!(lines(&s, "lead "), ["lead \"-102F9 already has EW-GEN-MCB-1\""]);
}

/// A two-pole switch drawn from its symbol finds a part: with only parts that fit listed, "No part matches" said so
/// and "Device without part" could not be mended. The starter's two-pole main switch
/// fits it first, as its own function.
#[test]
fn a_two_pole_switch_has_a_starter_part_that_fits() {
    let tmp = Tmp::new("part-sel-2p");
    let mut s = writable(&tmp);
    select(&mut s, "-101Q1");
    done(&mut s, "part.choose", json!({ "use": 0 }));
    done(&mut s, "part.search", json!({ "fits": true }));
    assert_eq!(results(&s).first().map(String::as_str), Some("EW-GEN-SW-3"));
    assert!(result_of(&s, "EW-GEN-SW-3").contains("compatible same-fndef"));
}

/// PS1 in the shell: the part-less 1P+N breaker -101F2's dialog lists the starter's 1P+N MCB (`same-fndef`), then its 1P MCB (`same-category`),
/// then every other offer, held copies before library parts; the detail names the template's function; Only parts
/// that fit keeps the first two; the view In this project lists held copies only.
#[test]
fn a_breaker_offers_the_same_function_first() {
    let tmp = Tmp::new("part-sel-1");
    let mut s = writable(&tmp);
    select(&mut s, "-101F2");
    done(&mut s, "part.choose", json!({ "use": 0 }));
    assert_eq!(lines(&s, "dialog "), ["dialog \"Another part for -101F2\""]);
    assert_eq!(
        lines(&s, "query "),
        ["query \"\" kind all category all fits on view all inactive off"]
    );
    let r = results(&s);
    assert_eq!(r[..2], ["EW-GEN-MCB-2", "EW-GEN-MCB-1"], "{r:?}");
    // The part in use first, "in use now".
    assert!(result_of(&s, "EW-GEN-MCB-2").ends_with("project compatible same-fndef in-use"));
    assert!(result_of(&s, "EW-GEN-MCB-1").ends_with("compatible same-category"));
    assert!(result_of(&s, "EW-GEN-MCB-3").ends_with("compatible same-category"));
    assert!(result_of(&s, "EW-GEN-MCB-4").ends_with("compatible same-category"));
    // Every later offer is `other`, the held copies (source `project`) first; the power supply's part and the main
    // switch's are held. The device parts alone: the stock's wires and ferrules are held copies too, and would fill the
    // rows shown before the first library part. Those that cannot stand there are shown on request.
    done(&mut s, "part.search", json!({ "kind": "device", "fits": false }));
    let rest = &lines(&s, "result ")[4..];
    assert!(rest.iter().all(|l| l.contains(" compatible other")), "{rest:#?}");
    let first_library = rest.iter().position(|l| l.contains(" library \"")).unwrap();
    assert!(
        rest[..first_library]
            .iter()
            .all(|l| l.contains(" project compatible"))
    );
    assert!(rest[first_library..].iter().all(|l| l.contains(" library \"")));
    for held in ["EW-GEN-PSU-1", "EW-GEN-SW-3"] {
        assert!(
            result_of(&s, held).contains(" project compatible other"),
            "{held}"
        );
    }
    // Only parts that fit.
    done(&mut s, "part.search", json!({ "fits": true }));
    assert_eq!(
        results(&s),
        ["EW-GEN-MCB-2", "EW-GEN-MCB-1", "EW-GEN-MCB-3", "EW-GEN-MCB-4"]
    );
    done(&mut s, "part.search", json!({ "fits": false, "view": "project" }));
    assert!(
        lines(&s, "result ")
            .iter()
            .all(|l| l.contains(" project compatible"))
    );
    assert!(lines(&s, "query ")[0].contains(" view project "));
    // A text narrows the list.
    done(
        &mut s,
        "part.search",
        json!({ "view": "all", "kind": "all", "text": "EW-GEN-TRM" }),
    );
    let found = results(&s);
    assert!(found.iter().all(|r| r.starts_with("EW-GEN-TRM-")), "{found:?}");
    assert_eq!(found.first().map(String::as_str), Some("EW-GEN-TRM-1"));

    // Escape closes the dialog without a step.
    let n = steps(&s);
    done(&mut s, "ui.dismiss", json!({}));
    assert!(s.dialog().is_none());
    assert_eq!(steps(&s), n);
    s.shutdown();
}

/// PS3: a favourite and the recently used parts persist in `settings.toml` and order the next shell's offers; a held
/// copy records nothing; the favourite changes no project file.
#[test]
fn favourites_and_recent_persist() {
    let tmp = Tmp::new("part-sel-3");
    let mut s = writable(&tmp);
    // A part of the project's own, which no library holds (the sample's parts are all library copies; a part made in
    // Parts goes to My parts): OWN-1, as a colleague's project carries it.
    common::import_parts(
        &mut s,
        &tmp,
        "OWN-1,Own,OWN-1,device,,Own part,piece,,,,,,,,,,,\n",
    );
    select(&mut s, "-101F2");
    done(&mut s, "part.choose", json!({}));
    // The device parts alone, so that the held copies of the stock do not fill the rows shown; those that cannot stand
    // there too.
    done(&mut s, "part.search", json!({ "kind": "device", "fits": false }));
    let vlv = item_text(&s, "EW-GEN-VLV-1");
    let n = steps(&s);
    // The list shows its first rows only, and the starter parts grow: find the part by its number.
    done(&mut s, "part.search", json!({ "text": "EW-GEN-VLV-1" }));
    let i = index_of(&s, "EW-GEN-VLV-1");
    done(&mut s, "part.favourite", json!({ "index": i }));
    assert_eq!(steps(&s), n, "a favourite is no project step");
    assert!(result_of(&s, "EW-GEN-VLV-1").contains(" favourite"));
    done(&mut s, "part.search", json!({ "text": "" }));
    // A held copy cannot be a favourite (library items only).
    assert_eq!(
        {
            let i = index_of(&s, "OWN-1");
            refused(&mut s, "part.favourite", json!({ "index": i }))
        },
        "reason-part-favourite-local"
    );
    let settings = std::fs::read_to_string(tmp.0.join("config").join("settings.toml")).unwrap();
    assert!(
        settings.contains("[parts]") && settings.contains(&vlv),
        "{settings}"
    );
    // Saved, so that the next shell finds no journal of this one.
    done(&mut s, "file.save", json!({}));
    s.shutdown();
    drop(s);

    // A new shell on the same configuration directory.
    let mut s = writable(&tmp);
    select(&mut s, "-101F2");
    done(&mut s, "part.choose", json!({}));
    done(&mut s, "part.search", json!({ "kind": "device", "fits": false }));
    // In the view All the favourite leads the `other` library parts (after the held copies, before the rest).
    let other_library: Vec<String> = lines(&s, "result ")
        .into_iter()
        .filter(|l| l.contains(" library \"") && l.contains(" compatible other"))
        .collect();
    assert!(
        other_library[0].contains("\"EW-GEN-VLV-1\""),
        "{other_library:#?}"
    );
    done(&mut s, "part.search", json!({ "view": "favourites" }));
    assert_eq!(results(&s), ["EW-GEN-VLV-1"]);
    done(&mut s, "part.search", json!({ "view": "all" }));
    // Choosing EW-GEN-CON-1, then EW-GEN-MCB-2: recent = [MCB-2, CON-1]; a held copy records nothing.
    let con = item_text(&s, "EW-GEN-CON-1");
    done(&mut s, "part.search", json!({ "text": "EW-GEN-CON-1" }));
    done(&mut s, "part.pick", json!({ "part": "EW-GEN-CON-1" }));
    done(&mut s, "part.choose", json!({}));
    let mcb = item_text(&s, "EW-GEN-MCB-2");
    done(&mut s, "part.pick", json!({ "part": "EW-GEN-MCB-2" }));
    assert_eq!(s.settings().parts_recent, [mcb.clone(), con.clone()]);
    done(&mut s, "part.choose", json!({}));
    done(&mut s, "part.pick", json!({ "part": "OWN-1 (Own)" }));
    assert_eq!(s.settings().parts_recent, [mcb.clone(), con.clone()]);
    // The view Recent orders the most recent first.
    done(&mut s, "part.choose", json!({}));
    done(&mut s, "part.search", json!({ "view": "recent", "fits": false }));
    assert_eq!(results(&s)[..2], ["EW-GEN-MCB-2", "EW-GEN-CON-1"]);
    s.shutdown();
    let config = tmp.0.join("config");
    let settings = std::fs::read_to_string(config.join("settings.toml")).unwrap();
    let recent_at = settings.find(&mcb).unwrap();
    assert!(recent_at < settings.rfind(&con).unwrap(), "{settings}");
    // A third shell reads both lists back.
    let s = ShellModel::new(Mode::Headless, ShellConfig::in_dir(&config, "0.0.0-test"));
    assert_eq!(s.settings().parts_favourites, [vlv]);
    assert_eq!(s.settings().parts_recent, [mcb, con]);
}

/// PS4 in the shell: each choice is one command: `part.assign` replace with `copies`, Add part… (append), a held copy
/// without `copies`, the strip editor's Part cell on two marked terminals (replace_all) and a Bridge part cell
/// (`fields.set`); each is one undo step.
#[test]
fn choosing_commits_one_command() {
    let tmp = Tmp::new("part-sel-4");
    let mut s = writable(&tmp);
    select(&mut s, "-101F2");
    let before = parts_text(&s);
    let n = steps(&s);
    done(&mut s, "part.choose", json!({ "use": 0 }));
    // The first offer of a library among the device parts (the held copies come first, the stock's among them), those
    // that cannot stand there too.
    done(&mut s, "part.search", json!({ "kind": "device", "fits": false }));
    let i = lines(&s, "result ")
        .iter()
        .position(|l| l.contains(" library \""))
        .expect("a library part")
        + 1;
    let picked = results(&s)[i - 1].clone();
    done(&mut s, "part.pick", json!({ "part": picked }));
    assert!(s.dialog().is_none(), "Choose closes the dialog");
    assert_eq!(steps(&s), n + 1, "one step");
    let (cmd, params) = last(&s);
    assert_eq!(cmd, "part.assign", "{params}");
    assert_eq!(params["mode"], "replace", "{params}");
    assert!(params["from"].is_string(), "{params}");
    let kinds: Vec<&str> = params["copies"]
        .as_array()
        .expect("copies")
        .iter()
        .filter_map(|c| c["$k"].as_str())
        .collect();
    // The part's copy; its manufacturer, Generic, the project holds already.
    assert!(kinds.contains(&"part"), "{kinds:?}");
    assert!(parts_text(&s).contains(&picked), "{}", parts_text(&s));
    // A toast says what was done, whatever else follows.
    let said = s.describe();
    assert!(said.contains(&format!("-101F2 now has {picked}.")), "{said}");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(parts_text(&s), before, "one undo step back");
    // Add part… appends.
    done(&mut s, "part.choose", json!({ "add": true }));
    done(&mut s, "part.pick", json!({ "part": "EW-GEN-MCB-2" }));
    let (_, params) = last(&s);
    assert!(params.get("mode").is_none_or(|m| m == "append"), "{params}");
    done(&mut s, "edit.undo", json!({}));
    // A held copy travels without `copies`.
    done(&mut s, "part.choose", json!({ "add": true }));
    done(&mut s, "part.pick", json!({ "part": "EW-GEN-MCB-1" }));
    let (cmd, params) = last(&s);
    assert_eq!(cmd, "part.assign");
    assert!(
        params
            .get("copies")
            .is_none_or(|c| c.as_array().is_some_and(Vec::is_empty)),
        "{params}"
    );
    done(&mut s, "edit.undo", json!({}));
    s.shutdown();
}

/// PS4's strip editor half: the Part cell on two marked terminals gives `replace_all` on both; the Bridge part cell
/// presets the kind `accessory` and gives one `fields.set` on the group's carrier.
#[test]
fn the_strip_editor_cells_choose_parts() {
    let tmp = Tmp::new("part-sel-4s");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    // The bridge part BRIDGE-1 to pick (the sample holds no accessory part).
    common::import_parts(&mut s, &tmp, common::ACCESSORY_PARTS);
    done(&mut s, "strip.edit", json!({ "strip": "-X1021" }));
    let nav = s.nav(NavKind::Strips).unwrap();
    let t = nav.table().unwrap();
    let col = |label: &str| t.columns.iter().position(|c| c.label == label).unwrap();
    let (terminal, bridge_part) = (col("Terminal"), col("Bridge part"));
    let key_of = |n: &str| {
        nav.visible()
            .iter()
            .map(|r| &t.nodes[r.node as usize])
            .find(|node| node.cells[terminal] == n)
            .unwrap()
            .key
            .clone()
    };
    let (k1, k2) = (key_of("1"), key_of("2"));
    let bridge_key = t.columns[bridge_part].key.clone();
    done(&mut s, "table.cell", json!({ "kind": "strips", "row": k1 }));
    done(
        &mut s,
        "navigator.select",
        json!({ "kind": "strips", "keys": [k1, k2] }),
    );
    done(&mut s, "part.choose", json!({ "target": "parts" }));
    assert_eq!(lines(&s, "dialog "), ["dialog \"A part for 2 devices\""]);
    let n = steps(&s);
    done(&mut s, "part.pick", json!({ "part": "EW-GEN-TRM-2" }));
    assert_eq!(steps(&s), n + 1);
    let (cmd, params) = last(&s);
    assert_eq!(cmd, "part.assign", "{params}");
    assert_eq!(params["mode"], "replace_all", "{params}");
    assert_eq!(params["devices"].as_array().map(Vec::len), Some(2), "{params}");
    done(&mut s, "edit.undo", json!({}));
    // The Bridge part cell of terminal 1 (bridge group BR1).
    done(
        &mut s,
        "navigator.select",
        json!({ "kind": "strips", "keys": [k1.clone()] }),
    );
    done(
        &mut s,
        "table.cell",
        json!({ "kind": "strips", "row": k1, "column": bridge_key }),
    );
    done(&mut s, "part.choose", json!({}));
    let q = lines(&s, "query ");
    assert!(q[0].contains(" kind accessory "), "{q:?}");
    let n = steps(&s);
    done(
        &mut s,
        "part.pick",
        json!({ "part": "BRIDGE-1 (Generic) · Plug-in bridge" }),
    );
    if s.property_grid().card().is_some() {
        done(&mut s, "preview.apply", json!({}));
    }
    assert_eq!(steps(&s), n + 1);
    let (cmd, params) = last(&s);
    assert_eq!(cmd, "fields.set", "{params}");
    assert_eq!(params["path"], "overrides.wire_part", "{params}");
    s.shutdown();
}

/// -101F2's part made the person's own in Parts (Make my own from the starter's EW-GEN-MCB-2, number MCB-OWN, maker
/// Example), saved, and chosen for -101F2: a part only in this project, which a device uses.
fn own_mcb(s: &mut ShellModel) {
    select(s, "-101F2");
    done(s, "parts.open", json!({}));
    done(s, "parts.own", json!({}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "MCB-OWN")] {
        done(s, "parts.field", json!({ "field": field, "value": value }));
    }
    done(s, "parts.save", json!({}));
    done(s, "parts.back", json!({}));
    select(s, "-101F2");
    done(s, "part.choose", json!({ "use": 0 }));
    done(s, "part.pick", json!({ "part": "MCB-OWN" }));
}

/// PS5 in the shell: a field that does not parse prints its message under the field (`invalid`), Save is refused with
/// it as the refusal line and the history is unchanged; an unchanged part and a read-only project refuse.
#[test]
fn the_part_editor_refuses_with_a_message() {
    let tmp = Tmp::new("part-sel-5");
    let mut s = writable_without_my_parts(&tmp);
    own_mcb(&mut s);
    done(&mut s, "parts.open", json!({ "part": "MCB-OWN" }));
    assert_eq!(lines(&s, "open "), ["open \"MCB-OWN\" Only in this project"]);
    assert!(lines(&s, "field ").contains(&"field \"Part number\" \"MCB-OWN\"".to_owned()));
    assert!(lines(&s, "tech ").contains(&"tech \"rated_current\" \"10 A\"".to_owned()));
    // An unchanged part.
    assert_eq!(
        refused(&mut s, "parts.save", json!({})),
        "reason-part-not-changed"
    );
    let n = steps(&s);
    let cases: [(&str, &str, &str, &str); 4] = [
        ("manufacturer", "", "Manufacturer", "A part needs a manufacturer"),
        ("part_number", "", "Part number", "A part needs a part number"),
        ("unit", "pcs", "Sales unit", ""),
        (
            "tech:rated_current",
            "4 Amp",
            "Rated current",
            "“4 Amp” is not a value in A",
        ),
    ];
    for (field, value, label, message) in cases {
        done(&mut s, "parts.field", json!({ "field": field, "value": value }));
        let invalid = lines(&s, "invalid ");
        assert_eq!(invalid.len(), 1, "{field}: {invalid:?}");
        assert!(
            // The describe line writes a quote inside a value as `'`.
            invalid[0].starts_with(&format!("invalid \"{label}\" \"{}", message.replace('"', "'"))),
            "{invalid:?}"
        );
        match s.dispatch("parts.save", &json!({})) {
            Outcome::Refused { .. } | Outcome::Failed { .. } => {}
            Outcome::Done => panic!("{field}: saved"),
        }
        let error = lines(&s, "error: ");
        assert_eq!(error.len(), 1, "{field}: the refusal line");
        assert!(error[0].starts_with(&format!("error: {message}")), "{error:?}");
        assert_eq!(steps(&s), n, "{field}: the history is unchanged");
        done(&mut s, "parts.discard", json!({}));
    }
    // A key twice (up to case).
    done(
        &mut s,
        "parts.field",
        json!({ "field": "tech:Rated_Current", "value": "6 A" }),
    );
    assert_eq!(lines(&s, "invalid ").len(), 1, "{}", s.describe());
    s.shutdown();
    drop(s);
    // A read-only project.
    let tmp = Tmp::new("part-sel-5r");
    let mut s = tmp.sample_shell("101");
    select(&mut s, "-102F1");
    // A read-only project's parts are viewed in Parts: every field read, none typed.
    done(&mut s, "parts.open", json!({}));
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("-102F1's part is open");
    assert!(open.read_only && !open.editable());
    assert!(
        !matches!(
            s.dispatch("parts.field", &json!({ "field": "description", "value": "x" })),
            Outcome::Done
        ),
        "nothing is typed"
    );
}

/// PS6 in the shell, as Save is one step (doc 07 §5.4): Save of a part only in this project that changes nothing drawn
/// is one step in place (`part.edit_copy`) at once, no card, the toast naming the device that uses it; undo restores.
#[test]
fn an_edit_in_place_is_one_step() {
    let tmp = Tmp::new("part-sel-6");
    let mut s = writable_without_my_parts(&tmp);
    own_mcb(&mut s);
    done(&mut s, "parts.open", json!({ "part": "MCB-OWN" }));
    let before = lines(&s, "field \"Description\"");
    assert_eq!(before.len(), 1, "{}", s.describe());
    done(
        &mut s,
        "parts.field",
        json!({ "field": "description", "value": "MCB 1P+N C4" }),
    );
    let n = steps(&s);
    done(&mut s, "parts.save", json!({}));
    assert!(s.property_grid().card().is_none(), "no card");
    assert_eq!(steps(&s), n + 1);
    let text = s.describe();
    assert!(
        text.contains("-101F2 uses it"),
        "the toast names the device: {text}"
    );
    assert_eq!(last(&s).0, "part.edit_copy");
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "parts.open", json!({ "part": "MCB-OWN" }));
    assert_eq!(
        lines(&s, "field \"Description\""),
        before,
        "undo restores the part"
    );
    s.shutdown();
}

/// A starter part is never changed (doc 07 §5.8): it opens as Starter part, a field of it is refused in words, and
/// Make my own from it opens a new part with everything it has but its number and maker, which are the person's to
/// give.
#[test]
fn a_starter_part_is_made_ones_own_not_changed() {
    let tmp = Tmp::new("part-sel-7");
    let mut s = writable(&tmp);
    select(&mut s, "-101F2");
    done(&mut s, "parts.open", json!({}));
    assert_eq!(lines(&s, "open "), ["open \"EW-GEN-MCB-2\" Starter part"]);
    assert_eq!(
        refused(
            &mut s,
            "parts.field",
            json!({ "field": "description", "value": "MCB 1P+N C4" })
        ),
        "reason-part-not-yours"
    );
    done(&mut s, "parts.own", json!({}));
    assert_eq!(lines(&s, "open "), ["open \"New part\" New, not saved"]);
    assert!(
        lines(&s, "tech ").contains(&"tech \"rated_current\" \"10 A\"".to_owned()),
        "{}",
        s.describe()
    );
    assert_eq!(lines(&s, "field \"Part number\""), ["field \"Part number\" \"\""]);
    s.shutdown();
}

/// A part dialog opened for a device never offers a layout part (enclosure, mounting plate,
/// rail, duct, end bracket), which the layout tools offer. The typed search asks for each layout part by its part
/// number and finds none; the same search finds a device's part (the control).
#[test]
fn the_device_dialog_never_offers_a_layout_part() {
    let tmp = Tmp::new("part-sel-layout");
    let mut s = writable(&tmp);
    select(&mut s, "-101F2");
    done(&mut s, "part.choose", json!({ "use": 0 }));
    for number in [
        "EW-GEN-ENC-1",
        "EW-GEN-PLT-1",
        "EW-GEN-RAIL-1",
        "EW-GEN-DUCT-1",
        "EW-GEN-EB-1",
    ] {
        done(&mut s, "part.search", json!({ "text": number }));
        assert!(
            !results(&s).iter().any(|r| r == number),
            "{number} is offered: {:?}",
            results(&s)
        );
    }
    done(
        &mut s,
        "part.search",
        json!({ "text": "EW-GEN-VLV-1", "fits": false }),
    );
    assert!(
        results(&s).iter().any(|r| r == "EW-GEN-VLV-1"),
        "{:?}",
        results(&s)
    );
    s.shutdown();
}

/// A device's Part dialog offers the parts its kind takes and no layout part. A strip is offered end brackets though
/// it has a main function (EW-GEN-EB-1 by search), and not an enclosure; the enclosure device -UC1 has no main function
/// and finds the enclosure EW-GEN-ENC-1, and not an end bracket (a device takes one only as a strip); a rail and a duct
/// are layout items, never part uses of a device: no device finds RAIL-1 or DUCT-1.
#[test]
fn a_part_dialog_offers_the_parts_its_device_kind_takes() {
    let layout = ["EW-GEN-RAIL-1", "EW-GEN-DUCT-1"];
    // (The sample's strips have no main function, so no strip case stands here.)
    let cases: [(&str, Option<&str>, &[&str]); 2] = [
        ("-UC1", Some("EW-GEN-ENC-1"), &["EW-GEN-EB-1"]),
        ("-101F2", None, &[]),
    ];
    for (i, (tag, offered, refused_parts)) in cases.into_iter().enumerate() {
        let tmp = Tmp::new(&format!("part-sel-kind-{i}"));
        let mut s = writable(&tmp);
        select(&mut s, tag);
        done(&mut s, "part.choose", json!({ "add": true }));
        if let Some(number) = offered {
            done(&mut s, "part.search", json!({ "text": number }));
            assert!(
                results(&s).iter().any(|r| r == number),
                "{tag}: {number} is not offered: {:?}",
                results(&s)
            );
        }
        for number in refused_parts.iter().chain(&layout) {
            done(&mut s, "part.search", json!({ "text": number }));
            assert!(
                !results(&s).iter().any(|r| r == number),
                "{tag}: {number} is offered: {:?}",
                results(&s)
            );
        }
        s.shutdown();
    }
}

/// An empty search says so once, in the list and not in the dialog's body, and Choose is disabled
/// with its reason, since it has nothing to choose.
#[test]
fn the_empty_search_says_it_once_and_chooses_nothing() {
    let tmp = Tmp::new("part-sel-empty");
    let mut s = writable(&tmp);
    select(&mut s, "-101F2");
    done(&mut s, "part.choose", json!({ "use": 0 }));
    done(&mut s, "part.search", json!({ "text": "zz-no-such-part" }));
    assert!(results(&s).is_empty(), "{:?}", results(&s));
    let spec = ew_viewmodel::dialogs::spec(s.dialog().unwrap(), &s);
    assert!(spec.body.is_empty(), "{:?}", spec.body);
    assert_eq!(
        spec.primary.disabled.as_deref(),
        Some("No parts found. Change the search.")
    );
    s.shutdown();
}

/// The Parts row's actions menu lists Replace part…, Add part… and Edit part… after its row actions; each
/// opens the part dialog (replace the own part; add a part, headed "Add a part to …") or Parts.
#[test]
fn the_parts_row_menu_opens_the_dialog_and_the_editor() {
    let tmp = Tmp::new("part-sel-menu");
    let mut s = writable(&tmp);
    select(&mut s, "-101F2");
    let key = {
        let sheet = s.property_grid().sheet().expect("a sheet");
        let (_, row) = find_row(sheet, "device/parts").expect("the Parts row");
        row.key.clone()
    };
    let labels: Vec<&str> = s
        .row_menu(&key)
        .into_iter()
        .map(ew_viewmodel::properties::menu_label)
        .collect();
    let n = labels.len();
    // Type not known yet… stands beside Replace part… (the row names a part, doc 07 §5.11).
    assert_eq!(
        labels[n - 4..],
        ["Replace part…", "Type not known yet…", "Add part…", "Edit part…"],
        "{labels:?}"
    );
    for (i, title) in [
        (n - 4, "dialog \"Another part for -101F2\""),
        (n - 3, "dialog \"Another part for -101F2\""),
        (n - 2, "dialog \"Add a part to -101F2\""),
        (n - 1, "open \"EW-GEN-MCB-2\" Starter part"),
    ] {
        done(&mut s, "props.row", json!({ "to": key }));
        done(&mut s, "props.row_menu", json!({}));
        done(&mut s, "props.choose", json!({ "index": i }));
        let prefix = if i == n - 1 { "open " } else { "dialog " };
        assert_eq!(lines(&s, prefix), [title]);
        if i == n - 2 {
            let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = s.dialog() else {
                panic!("the part dialog")
            };
            assert!(
                matches!(
                    c.target,
                    ew_api::PartTarget::Devices {
                        mode: ew_api::AssignMode::Append,
                        ..
                    }
                ),
                "Add part… appends"
            );
        }
        if i == n - 1 {
            done(&mut s, "parts.back", json!({}));
        } else {
            done(&mut s, "ui.dismiss", json!({}));
        }
    }
    s.shutdown();
}

/// Another part for -102F1 (doc 07 §5.11): the dialog opens on the parts that can stand there, the part in use first
/// with its Data; the others are counted and left out, yet a part named by its number is found among them; a part of
/// his own without a rated current says what does not follow from it; the right side says that the 3-pole breaker can
/// stand there, and what it is drawn as and its width now and then; its parts list lines read the columns in Dutch in
/// a Dutch window.
#[test]
fn another_part_lists_what_can_stand_there_with_its_data() {
    let tmp = Tmp::new("part-sel-stand");
    let mut s = writable(&tmp);
    common::import_parts(
        &mut s,
        &tmp,
        "OWN-1,Own,OWN-1,device,,Own part,piece,,,,,,,,,,,\n",
    );
    select(&mut s, "-102F1");
    done(&mut s, "part.replace", json!({}));
    let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = s.dialog() else {
        panic!("the part dialog")
    };
    let c = c.clone();
    assert!(
        c.is_in_use(&c.offers[0]),
        "the part in use first: {:?}",
        c.offers[0]
    );
    assert_eq!(c.offers[0].data, "C16");
    assert!(c.offers[..c.shown()].iter().all(|o| o.stands));
    assert_eq!(lines(&s, "cannot ").len(), 1, "the others are counted");
    let own = c
        .offers
        .iter()
        .position(|o| o.part_number == "OWN-1")
        .expect("OWN-1");
    assert!(own >= c.shown(), "OWN-1 cannot stand there");
    let note = c.note(own).unwrap_or_default();
    assert!(note.contains("rated current"), "{note}");
    let mcb3 = c
        .offers
        .iter()
        .position(|o| o.part_number == "EW-GEN-MCB-3")
        .expect("MCB-3");
    done(&mut s, "part.search", json!({"row": mcb3 + 1}));
    let w = s.part_replace_words(mcb3).expect("preview the changes");
    assert!(w.stands.0, "{:?}", w.stands);
    assert!(
        w.values
            .iter()
            .any(|(what, now, then)| what == "Width" && now == "18 mm" && then == "54 mm"),
        "{:?}",
        w.values
    );
    // A part drawn otherwise: the pages draw the device anew as the new part draws it, its wires on the pins of the
    // same name (the command's own preview says so), each symbol by its name as Parts shows it, never its file's.
    assert!(
        !w.values.iter().any(|(what, ..)| what == "Drawn as")
            && w.drawing.as_deref().is_some_and(|d| d.starts_with(
                "-102F1 is redrawn on the pages with “Miniature circuit breaker, 3 poles” \
                 instead of “Miniature circuit breaker, 1 pole”"
            )),
        "{:?} {:?}",
        w.values,
        w.drawing
    );
    // The items it moves leave their wires' ways stale and the metres approximate, said in words before the choice.
    let under = |w: &ew_viewmodel::shell::parts::part_dialog::ReplaceWords, heading: &str| -> Vec<String> {
        (w.sections.iter().filter(|s| s.heading == heading))
            .flat_map(|s| s.lines.iter().map(|l| l.text.clone()))
            .collect()
    };
    let (wires, lists) = (under(&w, "Wires"), under(&w, "Lists"));
    assert!(
        wires
            .iter()
            .any(|l| l.contains("no longer valid where items move"))
            && lists.iter().any(|l| l.contains("approximate until Route")),
        "{:?}",
        w.sections
    );
    assert!(ew_viewmodel::strings::set_locale("nl"));
    assert!(s.part_replace_words(mcb3).is_none(), "never the English words");
    // The next action plans it anew, in the language now.
    done(&mut s, "part.search", json!({"row": mcb3 + 1}));
    let words = s.part_replace_words(mcb3).expect("preview the changes");
    let (dutch, drawing) = (
        under(&words, "Lijsten").join(" "),
        words.drawing.clone().unwrap_or_default(),
    );
    assert!(ew_viewmodel::strings::set_locale("en"));
    assert!(
        dutch.contains("Artikelnummer") && !dutch.contains("Part number"),
        "{dutch}"
    );
    assert!(drawing.contains("“Installatieautomaat, 3-polig”"), "{drawing}");
    // Shown on request, its row is greyed: Enter and a double click there are refused as Replace is.
    let n = steps(&s);
    done(&mut s, "part.search", json!({"fits": false}));
    let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = s.dialog() else {
        panic!("the part dialog")
    };
    let own = (c.offers.iter())
        .position(|o| o.part_number == "OWN-1")
        .expect("OWN-1");
    let grey = c.greyed(own).expect("greyed");
    match s.dispatch("part.pick", &json!({"index": own + 1})) {
        Outcome::Refused { reason } => assert_eq!(reason.english(), grey),
        other => panic!("a greyed row picked: {other:?}"),
    }
    assert_eq!(steps(&s), n, "Nothing was changed");
    done(&mut s, "part.pick", json!({"part": "OWN-1"}));
    assert_eq!(steps(&s), n + 1, "chosen by its number");
}

/// Replace in this project… on a part's row of the Parts panel of the project window (doc 07 §5.11), as the Parts
/// place's row menu offers it: the part dialog for every device that uses the part. It was found only through the
/// command search.
#[test]
fn the_parts_panels_row_offers_replace_in_this_project() {
    let tmp = Tmp::new("part-sel-panel-replace");
    let mut s = writable(&tmp);
    done(&mut s, "navigator.show", json!({ "kind": "parts" }));
    let table = s
        .nav(ew_viewmodel::navigators::NavKind::Parts)
        .and_then(|n| n.table())
        .expect("the Parts panel")
        .clone();
    let row = table
        .nodes
        .iter()
        .find(|n| n.role == ew_viewmodel::ew_api::output::NavRole::Part && n.label == "EW-GEN-MCB-1")
        .expect("the row of EW-GEN-MCB-1");
    let menu =
        ew_viewmodel::command_bar::navigator_row_menu(&s, ew_viewmodel::navigators::NavKind::Parts, row);
    let replace = menu
        .iter()
        .find(|i| i.id == "part.replace")
        .expect("Replace in this project… in the row's menu");
    assert!(replace.enabled, "{:?}", replace.reason);
    done(&mut s, "part.replace", replace.params.clone());
    let Some(ew_viewmodel::shell::Dialog::Parts(PartsDialog::PartChoose(c))) = s.dialog() else {
        panic!("the part dialog: {:?}", s.dialog());
    };
    let ew_viewmodel::ew_api::PartTarget::Devices { devices, .. } = &c.target else {
        panic!("devices: {:?}", c.target);
    };
    assert_eq!(devices.len(), row.records.len(), "every device that uses it");
    s.shutdown();
}

/// Replace on Parts' toolbar acts on the part open there. With none open it is greyed and says so (it was enabled and
/// answered with the drawing's "Select a device, a terminal or a part cell first"); with a part this project uses
/// open it opens the dialog for every device that uses it.
#[test]
fn parts_replace_with_no_part_open_says_so() {
    let tmp = Tmp::new("part-sel-replace-none");
    let mut s = writable(&tmp);
    done(&mut s, "parts.open", json!({}));
    let replace = ew_viewmodel::actions::find("part.replace").expect("the action");
    let why = replace.enabled_now(&s).expect_err("no part is open");
    assert_eq!(
        ew_viewmodel::strings::render(&why),
        ew_viewmodel::strings::text(ew_viewmodel::key!("reason-no-part-open"))
    );
    done(&mut s, "parts.open", json!({"part": "EW-GEN-MCB-1"}));
    assert!(replace.enabled_now(&s).is_ok());
    done(&mut s, "part.replace", json!({}));
    let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = s.dialog() else {
        panic!("the part dialog: {:?}", s.dialog());
    };
    let ew_api::PartTarget::Devices { devices, .. } = &c.target else {
        panic!("devices: {:?}", c.target);
    };
    assert!(!devices.is_empty(), "every device that uses the open part");
    s.shutdown();
}

/// Replace in this project: a part that fits some of the devices only does not say "It can stand there" over "Does not fit
/// 7 of 17": the right side says it fits some of them, that Replace gives it to all of them (it said "It can stand in only
/// some of them", read as "only those are replaced") and why not in the others, with the warning mark.
#[test]
fn a_part_that_fits_some_of_the_devices_says_only_some() {
    let tmp = Tmp::new("part-sel-fits-some");
    let mut s = writable(&tmp);
    // His own terminal from the starter one, its clamps taking up to 1.5 mm²: the 2.5 mm² wires of the mains terminals
    // do not fit it, the control wires do.
    done(&mut s, "parts.open", json!({"part": "EW-GEN-TRM-1"}));
    done(&mut s, "parts.own", json!({}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "OWN-TRM-1.5"),
        ("cp_pattern[0].csa_max", "1.5"),
        ("cp_pattern[1].csa_max", "1.5"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.open", json!({"part": "EW-GEN-TRM-1"}));
    done(&mut s, "part.replace", json!({}));
    let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = s.dialog() else {
        panic!("the part dialog: {:?}", s.dialog());
    };
    let at = c
        .offers
        .iter()
        .position(|o| o.part_number == "OWN-TRM-1.5")
        .expect("the part is offered: it fits some of the devices");
    assert!(c.offers[at].stands, "it can stand where it fits");
    let why = c.misfit(at).expect("and does not fit the others");
    done(&mut s, "part.search", json!({"row": at + 1}));
    let w = s.part_replace_words(at).expect("preview the changes");
    assert!(!w.stands.0, "{:?}", w.stands);
    assert!(
        w.stands
            .1
            .starts_with("It fits only some of them. Replace applies it to all of them.")
            && w.stands.1.contains(&why),
        "{:?}",
        w.stands
    );
    s.shutdown();
}

/// The menu beside a part use's Part row names what its entry does, Replace part…, as the dialog it opens ("Another
/// part for …") and the command do. It read "Edit".
#[test]
fn the_part_rows_menu_says_replace_part() {
    let tmp = Tmp::new("part-sel-part-row");
    let mut s = writable(&tmp);
    select(&mut s, "-101F2");
    let key = s
        .property_grid()
        .sheet()
        .and_then(|sheet| {
            sheet
                .sections
                .iter()
                .flat_map(|x| &x.rows)
                .find(|r| r.path == "parts[0].part")
                .map(|r| r.key.clone())
        })
        .expect("the Part row of the first part use");
    let labels: Vec<&str> = s
        .row_menu(&key)
        .into_iter()
        .map(ew_viewmodel::properties::menu_label)
        .collect();
    assert!(
        labels.contains(&"Replace part…") && !labels.contains(&"Edit"),
        "{labels:?}"
    );
    s.shutdown();
}

/// A part's Data and Width in a Dutch window have the window's decimal mark, in the list and in what the choice
/// changes: the 4G0.75 starter cable reads `4G0,75` there, and a breaker of his own 17.5 mm wide `17,5 mm`, as every
/// other number of that window.
#[test]
fn a_parts_data_has_the_windows_decimal_mark() {
    let tmp = Tmp::new("part-sel-data-mark");
    let mut s = writable(&tmp);
    common::import_parts(
        &mut s,
        &tmp,
        "OWN-W,Own,OWN-W,device,,Own breaker,piece,,,17.5,,,,,,,,\n",
    );
    done(&mut s, "view.language", json!({ "value": "nl" }));
    done(&mut s, "select.set", json!({ "refs": ["tag:-101W1"] }));
    done(&mut s, "part.choose", json!({}));
    done(
        &mut s,
        "part.search",
        json!({ "text": "EW-GEN-CBL-6", "fits": false }),
    );
    let offer = |s: &ShellModel, pn: &str| {
        let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = s.dialog() else {
            panic!("no part dialog")
        };
        (c.offers.iter().enumerate())
            .find(|(_, o)| o.part_number == pn)
            .map(|(i, o)| (i, o.data.clone(), o.width.clone()))
            .expect("the part")
    };
    let (_, cable_data, _) = offer(&s, "EW-GEN-CBL-6");
    done(&mut s, "ui.dismiss", json!({}));
    select(&mut s, "-102F1");
    done(&mut s, "part.replace", json!({}));
    let (at, _, width) = offer(&s, "OWN-W");
    done(&mut s, "part.search", json!({"row": at + 1}));
    let then = (s
        .part_replace_words(at)
        .expect("preview the changes")
        .values
        .iter())
    .find(|(_, now, _)| now == "18 mm")
    .map(|(_, _, then)| then.clone());
    done(&mut s, "view.language", json!({ "value": "en" }));
    assert_eq!(cable_data, "4G0,75");
    assert_eq!((width.as_str(), then.as_deref()), ("17,5 mm", Some("17,5 mm")));
}
