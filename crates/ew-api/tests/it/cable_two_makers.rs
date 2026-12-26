// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A cable part number that two makers have names no one part: the Cable form lists each with its maker before the
//! number, and takes it so.

use ew_api::Session;

/// A cable part `FT 4` of `maker` in My parts, `cores` cores with a protective conductor.
fn own_cable(s: &mut Session, maker: &str, cores: &str) {
    let mut d = s.new_part_draft().expect("a new part");
    for (field, value) in [
        ("manufacturer", maker),
        ("part_number", "FT 4"),
        ("kind", "cable"),
        ("cable.cores", cores),
        ("cable.pe", "true"),
        ("cable.csa", "1.5"),
    ] {
        s.set_draft_field(&mut d, field, value).expect(field);
    }
    s.new_part_in_my_parts(&d).expect("in My parts");
}

#[test]
fn a_cable_number_two_makers_have_is_taken_with_its_maker() {
    let tmp = ew_testdir::Tmp::new("ew-cable-two-makers");
    let mut s = crate::parts_place::sample_with_my_parts(&tmp);
    own_cable(&mut s, "Acme", "3");
    own_cable(&mut s, "Borealis", "5");

    let listed: Vec<String> = (s.cable_type_offers(&[]).into_iter())
        .map(|o| o.number)
        .filter(|n| n.ends_with("FT 4"))
        .collect();
    assert_eq!(listed, ["Acme FT 4", "Borealis FT 4"]);

    let refused = (s.cable_apply(None, None, "FT 4", &[], None, None)).expect_err("two makers");
    assert_eq!(refused.key, "error-part-several-makers");
    assert_eq!(refused.args, ["FT 4", "Acme, Borealis", "Acme FT 4"]);

    for (typed, cores) in [("borealis ft 4", 5), ("Acme FT 4", 3)] {
        let (given, part) = s.cable_type(None, &[], typed).expect(typed);
        assert_eq!(given.len(), cores, "{typed}");
        assert!(part.is_some(), "{typed}");
    }
}
