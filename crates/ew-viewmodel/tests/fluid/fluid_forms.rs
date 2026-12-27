// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! New medium… suggests what to type, and the fluid and automation forms say what each field
//! changes.

use crate::common;

use common::{Tmp, done};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::{Value, json};

fn new_project(tmp: &Tmp, mode: Mode) -> ShellModel {
    tmp.new_project_in(mode, &[])
}

/// The toast's first line.
fn toast(s: &ShellModel) -> String {
    s.toast().map(|n| n.lines().0.to_owned()).unwrap_or_default()
}

/// New medium… starts from a usual medium: choosing one fills the name, its usual pressure and its kind, all still
/// editable; the Kind opens on pneumatic and says what each kind is for; the form has no field that nothing reads (the
/// ISO 1219-2 letter), and every field says what it is for.
#[test]
fn new_medium_starts_from_a_usual_medium_and_explains_its_fields() {
    let tmp = Tmp::new("medium-preset");
    let mut s = new_project(&tmp, Mode::Gui);
    done(&mut s, "fluid.medium_new", json!({}));
    let form = common::form(&s);
    let names: Vec<&str> = form.fields.iter().map(|f| f.name.as_ref()).collect();
    assert_eq!(names, ["preset", "name", "p_nom", "discipline"]);
    let kind = &form.fields[3];
    assert_eq!(kind.value, "pneumatic");
    let words: Vec<String> = kind
        .choices
        .iter()
        .map(|c| form.choice_words("discipline", c))
        .collect();
    assert_eq!(words, ["Pneumatic (air or gas)", "Vacuum", "Hydraulic (liquid)"]);
    s.set_form_field("preset", "cooling_water");
    assert_eq!(common::form(&s).fields[3].value, "hydraulic");
    let preset = &form.fields[0];
    assert!(
        preset
            .options
            .iter()
            .any(|(v, words)| v == "vacuum" && words == "Vacuum"),
        "{:?}",
        preset.options
    );
    for f in &form.fields {
        assert!(form.note(&f.name).is_some(), "{} says what it is for", f.name);
    }
    s.set_form_field("preset", "compressed_air");
    let form = common::form(&s);
    let value = |n: &str| form.fields.iter().find(|f| f.name == n).unwrap().value.clone();
    assert_eq!(
        (value("name"), value("p_nom"), value("discipline")),
        (
            "Compressed air".to_owned(),
            "6".to_owned(),
            "pneumatic".to_owned()
        )
    );
    // Still editable: the person's own pressure is the one made.
    s.set_form_field("p_nom", "7");
    assert_eq!(s.submit_form(), Outcome::Done);
    assert!(toast(&s).contains("Compressed air"), "{}", toast(&s));
    // A script names the usual medium alone.
    let mut h = new_project(&Tmp::new("medium-preset-script"), Mode::Headless);
    done(&mut h, "fluid.medium_new", json!({"preset": "hydraulic_oil"}));
    assert!(toast(&h).contains("Hydraulic oil"), "{}", toast(&h));
}

/// A usual medium is made with the discipline it names, as its record holds it: compressed air and the inert gas
/// pneumatic (the default, left out), the vacuum a vacuum, and the liquids (the oil, cooling water, a lubricant)
/// hydraulic, so that none of them is an air supply; every usual medium was made pneumatic. A medium typed by hand
/// takes the Kind chosen in the form.
#[test]
fn a_usual_medium_is_made_with_the_discipline_it_names() {
    let tmp = Tmp::new("medium-preset-kind");
    let mut s = new_project(&tmp, Mode::Gui);
    for preset in [
        "compressed_air",
        "vacuum",
        "hydraulic_oil",
        "cooling_water",
        "lubricant",
        "inert_gas",
    ] {
        done(&mut s, "fluid.medium_new", json!({ "preset": preset }));
    }
    done(&mut s, "fluid.medium_new", json!({}));
    s.set_form_field("name", "Koelwater 3 bar");
    s.set_form_field("p_nom", "3");
    s.set_form_field("discipline", "hydraulic");
    assert_eq!(s.submit_form(), Outcome::Done);
    done(&mut s, "file.save", json!({}));
    let text = std::fs::read_to_string(tmp.join("new.ew").join("project.jsonl")).unwrap();
    let media: Vec<Value> = text
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|r| r["$k"] == "medium")
        .collect();
    // A usual name is written in every language, a typed one as typed.
    let named = |name: &str| (media.iter().map(|r| r["name"].clone())).find(|n| n.to_string().contains(name));
    assert_eq!(
        named("Vacuum"),
        Some(json!({"en-GB": "Vacuum", "nl-NL": "Vacuüm"}))
    );
    assert_eq!(named("Koelwater 3"), Some(json!("Koelwater 3 bar")));
    let discipline = |name: &str| {
        media
            .iter()
            .find(|r| r["name"].to_string().contains(name))
            .unwrap_or_else(|| panic!("{name} is made"))["discipline"]
            .clone()
    };
    assert_eq!(discipline("Compressed air"), Value::Null);
    assert_eq!(discipline("Vacuum"), json!("vacuum"));
    assert_eq!(discipline("Hydraulic oil"), json!("hydraulic"));
    assert_eq!(discipline("Cooling water"), json!("hydraulic"));
    assert_eq!(discipline("Lubricant"), json!("hydraulic"));
    assert_eq!(discipline("Inert gas"), Value::Null);
    assert_eq!(discipline("Koelwater"), json!("hydraulic"));
}

/// Fluid settings…: every field and its table of estimates say what they change, with an example.
#[test]
fn the_fluid_settings_fields_say_what_they_change() {
    let tmp = Tmp::new("fluid-settings-hints");
    let mut s = new_project(&tmp, Mode::Gui);
    done(&mut s, "fluid.settings", json!({}));
    let form = common::form(&s);
    for f in &form.fields {
        let note = form
            .note(&f.name)
            .unwrap_or_else(|| panic!("{} has no hint", f.name));
        assert!(
            note.contains("such as") || f.name == "line_tags" && note.contains("201.3"),
            "{}: {note}",
            f.name
        );
    }
    let table = form.table.as_ref().expect("Estimated lengths");
    assert!(
        form.note(table.name)
            .is_some_and(|n| n.contains("A length entered on the tube has priority"))
    );
}

/// The cut allowance reads with the project's decimal separator, as every length of the project does: a project that
/// writes a comma gets 1,5 back in the form, and a negative allowance is refused in words.
#[test]
fn the_cut_allowance_takes_the_projects_decimal_separator() {
    let tmp = Tmp::new("fluid-settings-comma");
    let mut s = new_project(&tmp, Mode::Gui);
    let comma = json!({"member": "languages", "value": {"source": "en-GB", "decimal_separator": "comma"}});
    done(
        &mut s,
        "command.run",
        json!({"cmd": "project.settings.set", "params": comma}),
    );
    done(&mut s, "fluid.settings", json!({}));
    s.set_form_field("cut_allowance", "1,5");
    s.set_form_field("leakage", "12,5");
    assert_eq!(s.submit_form(), Outcome::Done);
    assert!(toast(&s).contains("12,5"), "{}", toast(&s));
    done(&mut s, "fluid.settings", json!({}));
    let form = common::form(&s);
    let value = |n: &str| form.fields.iter().find(|f| f.name == n).unwrap().value.clone();
    assert_eq!(value("cut_allowance"), "1,5");
    assert_eq!(value("leakage"), "12,5");
    s.set_form_field("cut_allowance", "-1");
    let Outcome::Failed { message } = s.submit_form() else {
        panic!("-1 is no cut allowance");
    };
    assert_eq!(message, "The cut allowance must be 0 mm or more, such as 15.");
}

/// A leakage allowance or a load share warned above outside its range (doc 11 §5.7 rule 17) is refused in the form in
/// the rule's words alone, as the cut allowance is: no field key before them, in any language.
#[test]
fn a_share_outside_its_range_is_refused_in_the_rules_words() {
    let tmp = Tmp::new("fluid-settings-shares");
    let mut s = new_project(&tmp, Mode::Gui);
    done(&mut s, "fluid.settings", json!({}));
    for (field, typed, said) in [
        (
            "leakage",
            "101",
            "The leakage allowance must be from 0 to 100 %, such as 10.",
        ),
        (
            "load_warning",
            "0 %",
            "The warning limit must be above 0 and at most 100 %, such as 70.",
        ),
        (
            "leakage",
            "1,500 %",
            "“1,500 %” can mean 1500 % or 1.5 %. Type the one you mean.",
        ),
        (
            "leakage",
            "1,500 bar",
            "The leakage allowance must be from 0 to 100 %, such as 10.",
        ),
    ] {
        // The form stays open after a refusal; the share refused before is emptied, the program's value again.
        s.set_form_field("leakage", "");
        s.set_form_field(field, typed);
        let Outcome::Failed { message } = s.submit_form() else {
            panic!("{typed} is no {field}");
        };
        assert_eq!(message, said, "{field}");
    }
}
