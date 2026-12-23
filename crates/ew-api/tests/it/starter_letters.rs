// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The letter a starter part's device gets and the letter the check asks for it (EW-RDS-003, doc 15 §4.3) agree in every
//! identifier set the program ships.

use ew_rds::{IdentifierSet, LetterCheck};
use ew_schema::ContactKind;

/// A device placed from the symbol of a part's main function takes that function's letter; the check reads where the
/// part it is then given is listed. A contactor placed by its coil was a K, and the check then asked for Q.
#[test]
fn no_starter_part_gets_a_letter_the_check_refuses() {
    let s = crate::common::sample();
    let q = s.query();
    let mut judged = 0;
    for part in s.library_parts() {
        let defs = s.part_fndefs(&q, &part.item);
        let own = part.item.category.as_ref();
        let main = part
            .item
            .function_template
            .iter()
            .position(|t| t.main)
            .unwrap_or(0);
        if let Some(def) = defs.0.get(main).and_then(Option::as_ref) {
            // A box takes the part's own letter, and `Assembly` says nothing of what a device does.
            let listed = own.unwrap_or(&def.category);
            if def.contact_kind == ContactKind::BlackBox || listed.0.as_str() == "Assembly" {
                continue;
            }
            for set in IdentifierSet::shipped() {
                let (category, group, _) = &def.category;
                let Some(given) = set.mapping(category.as_str(), Some(group.as_str())) else {
                    continue;
                };
                let letter = given.letter();
                let asked = set.check_letter(listed.0.as_str(), Some(listed.1.as_str()), letter.as_str());
                assert!(
                    !matches!(asked, LetterCheck::Mismatch(_)),
                    "{} as {category}: {letter} against {listed:?} in {}",
                    part.item.part_number.as_str(),
                    set.key(),
                );
                judged += 1;
            }
        }
    }
    assert!(judged > 0);
}
