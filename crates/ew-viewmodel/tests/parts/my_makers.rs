// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A maker is one item of My parts, whatever brought it there (doc 07 §3.1): a table imported, a part saved on its sheet,
//! one made from another, one kept. Each way finds the maker the others left and its part is saved.

use crate::common::{self, Tmp, done, toast};

use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::ew_api::{Session, SessionOptions};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::json;

fn tiers(tmp: &Tmp) -> LibraryTiers {
    LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new())
}

/// The window of the person of `tmp` on a new project `name`.
fn project(tmp: &Tmp, name: &str) -> ShellModel {
    let mut s = ShellModel::new(Mode::Headless, tmp.config().with_libraries(Some(tiers(tmp))));
    common::make_project(&mut s, &tmp.0.join(name), &[]);
    s
}

/// The maker's table `rows` (maker, number and kind) read into Parts; what the set says of its rows.
fn read(s: &mut ShellModel, tmp: &Tmp, rows: &str) -> String {
    let file = tmp.0.join("list.csv");
    std::fs::write(&file, format!("Maker;Part number;Kind\n{rows}")).unwrap();
    done(s, "parts.import", json!({"path": file.to_string_lossy()}));
    let said = s.describe();
    let set = said
        .lines()
        .map(str::trim_start)
        .find(|l| l.starts_with("set \""));
    set.expect("a set").replace("set \"list.csv\" ", "")
}

/// Types `maker` and `number` on the open sheet and saves it.
#[track_caller]
fn save_as(s: &mut ShellModel, maker: &str, number: &str) {
    for (field, value) in [("manufacturer", maker), ("part_number", number)] {
        done(s, "parts.field", json!({"field": field, "value": value}));
    }
    let foot = |s: &ShellModel| {
        let open = s.parts_place().and_then(|p| p.sheet.as_ref());
        open.and_then(|o| o.foot_message()).unwrap_or_default()
    };
    let out = s.dispatch("parts.save", &json!({}));
    assert_eq!(out, Outcome::Done, "{number}: {} | {}", toast(s), foot(s));
}

fn new_part(s: &mut ShellModel, maker: &str, number: &str) {
    done(s, "parts.new", json!({"start": "terminal"}));
    save_as(s, maker, number);
}

/// The parts of My parts of `tmp` that no starter has: each one's number and the item of its maker.
fn my_parts(tmp: &Tmp) -> Vec<(String, String)> {
    let options = SessionOptions {
        libraries: Some(tiers(tmp)),
        ..Default::default()
    };
    (Session::libraries_only(options, None).library_parts().iter())
        .filter(|c| !c.item.part_number.as_str().starts_with("EW-GEN-"))
        .map(|c| {
            (
                c.item.part_number.to_string(),
                c.item.manufacturer.item.to_string(),
            )
        })
        .collect()
}

/// My parts holds the parts `numbers`, all of one maker.
#[track_caller]
fn of_one_maker(tmp: &Tmp, numbers: &[&str]) {
    let parts = my_parts(tmp);
    for number in numbers {
        assert!(
            parts.iter().any(|(n, maker)| n == number && *maker == parts[0].1),
            "{number}: {parts:?}"
        );
    }
}

/// After a maker's table came in, a new part of that maker, one made from a starter part and one like an imported
/// part are saved, in this project and the next, in any case of the maker's name; My parts has the maker once.
#[test]
fn a_part_of_a_maker_whose_table_came_in_is_saved() {
    let tmp = Tmp::new("makers-table-first");
    let mut s = project(&tmp, "p.ew");
    assert_eq!(
        read(&mut s, &tmp, "Example;FT-4;terminal\n"),
        "new 1 changed 0 same 0 refused 0"
    );
    done(&mut s, "parts.save", json!({}));
    new_part(&mut s, "Example", "FT-5");
    done(&mut s, "parts.open", json!({"part": "EW-GEN-CON-1"}));
    done(&mut s, "parts.own", json!({}));
    save_as(&mut s, "example", "CON-5");
    done(&mut s, "parts.open", json!({"part": "FT-4"}));
    done(&mut s, "parts.new", json!({"like": true}));
    save_as(&mut s, "EXAMPLE", "FT-6");
    s.shutdown();
    let mut next = project(&tmp, "q.ew");
    new_part(&mut next, "Example", "FT-7");
    next.shutdown();
    of_one_maker(&tmp, &["FT-4", "FT-5", "CON-5", "FT-6", "FT-7"]);
}

/// A maker's name without a letter or a digit is refused on the sheet by its reason, which speaks of no table's row.
#[test]
fn a_makers_name_without_letters_is_refused_in_the_sheets_words() {
    let tmp = Tmp::new("makers-no-letters");
    let mut s = project(&tmp, "p.ew");
    done(&mut s, "parts.new", json!({"start": "terminal"}));
    for (field, value) in [("manufacturer", "--"), ("part_number", "FT-4")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    assert_ne!(s.dispatch("parts.save", &json!({})), Outcome::Done);
    let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("the sheet");
    assert_eq!(
        open.foot_message().as_deref(),
        Some("The manufacturer “--” has no letters or digits")
    );
    s.shutdown();
}

/// The other way round: the table of a maker whose part was saved on its sheet first names that maker, also where the
/// table writes the name with other marks and capitals; and a sheet finds a name with capitals outside A to Z.
#[test]
fn a_table_of_a_maker_whose_part_was_saved_names_that_maker() {
    let tmp = Tmp::new("makers-sheet-first");
    let mut s = project(&tmp, "p.ew");
    new_part(&mut s, "Ex-Ämple", "FT-4");
    assert_eq!(
        read(&mut s, &tmp, "EX-ÄMPLE;FT-5;terminal\nEx Ämple;FT-6;terminal\n"),
        "new 2 changed 0 same 0 refused 0"
    );
    done(&mut s, "parts.save", json!({}));
    new_part(&mut s, "EX-ÄMPLE", "FT-7");
    s.shutdown();
    of_one_maker(&tmp, &["FT-4", "FT-5", "FT-6", "FT-7"]);
}
