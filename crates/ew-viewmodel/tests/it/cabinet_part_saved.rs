// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Save of a cabinet's own part with other sizes (doc 07 §5.4, doc 12 §2.8): the cabinet keeps the sizes it was set
//! with, so Save asks only to say so, and its question says Save alone, not Save and change.

use crate::common::{Tmp, done, give_part, own_open};

use ew_viewmodel::dialogs::spec;
use ew_viewmodel::shell::parts::dialogs::{PartsDialog, save_part_lines};
use ew_viewmodel::shell::{Dialog, Mode, ShellModel};
use serde_json::json;

/// His own cabinet part given to -UC1, then saved 800 mm wide: Save asks, says that -UC1 stays as it is, and its title,
/// its yes and its lead say Save, in English and in Dutch.
#[test]
fn a_cabinet_part_saved_with_other_sizes_asks_save_without_and_change() {
    let tmp = Tmp::new("cabinet-part-saved");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    own_open(&mut s, "EW-GEN-ENC-1", "OWN-ENC");
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "select.set", json!({"refs": ["tag:-UC1"]}));
    give_part(&mut s, "OWN-ENC");
    done(&mut s, "preview.apply", json!({}));
    done(&mut s, "parts.open", json!({"part": "OWN-ENC"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "sections.enclosure.width", "value": "800"}),
    );
    let _ = s.dispatch("parts.save", &json!({}));
    let said = |s: &ShellModel| {
        let asked = spec(s.dialog().expect("Save asks first"), s);
        (asked.title, asked.primary.label, asked.body.join(" "))
    };
    let (title, yes, lead) = said(&s);
    assert_eq!((title.as_str(), yes.as_str()), ("Save OWN-ENC?", "Save"));
    assert!(
        lead.starts_with("Nothing is saved yet. Save saves OWN-ENC in My parts"),
        "{lead}"
    );
    let lines = match s.dialog() {
        Some(Dialog::Parts(PartsDialog::SavePart(card))) => save_part_lines(card).join(" "),
        other => panic!("Save's question: {other:?}"),
    };
    assert!(lines.contains("-UC1 keeps the sizes it was set with"), "{lines}");
    done(&mut s, "view.language", json!({"value": "nl"}));
    let (title, yes, lead) = said(&s);
    assert_eq!((title.as_str(), yes.as_str()), ("OWN-ENC opslaan?", "Opslaan"));
    assert!(lead.contains("Opslaan bewaart OWN-ENC"), "{lead}");
    s.shutdown();
}
