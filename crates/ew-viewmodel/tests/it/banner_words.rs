// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The words of the banner (doc 16a §6.11): it shows as the shell made it. A banner of a keyed text keeps the case of
//! a name that opens it; a banner made of a command's words, which are lower-case to stand after a title (a failure,
//! a refusal's reason, a rule's hint), starts as a sentence where it is made.

use crate::common::Tmp;
use ew_viewmodel::key;
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};

fn shell(tmp: &Tmp) -> ShellModel {
    ShellModel::new(Mode::Gui, tmp.config())
}

#[test]
fn a_name_that_opens_a_keyed_banner_keeps_its_case() {
    let tmp = Tmp::new("banner-name-case");
    let mut s = shell(&tmp);
    s.show_banner(key!("banner-host-commit"), &["wire", "no room"]);
    assert_eq!(s.banner(), Some("wire failed: no room"));
}

/// A banner holds what it says as keyed lines, not a finished sentence: with one up, a language switch gives it the new
/// language's words (its key's text; a refusal's reason; a failure's words keep the language they came in).
#[test]
fn a_banner_that_is_up_changes_its_words_with_the_language() {
    use crate::common::done;
    use ew_viewmodel::strings;
    use serde_json::json;
    let tmp = Tmp::new("banner-language");
    let mut s = shell(&tmp);
    // A keyed banner.
    s.show_banner(key!("banner-settings-write"), &[]);
    let english = s.banner().map(str::to_owned).expect("a banner");
    assert_eq!(english, strings::text(key!("banner-settings-write")));
    done(&mut s, "view.language", json!({"value": "nl"}));
    let dutch = s.banner().map(str::to_owned).expect("the banner stands");
    assert_eq!(
        dutch,
        strings::text(key!("banner-settings-write")),
        "worded in the new language"
    );
    assert_ne!(dutch, english);
    // A refusal's banner, worded as a sentence of its own.
    s.dismiss_banner();
    let out = s.run_said(
        Some("edit.cut"),
        |_| Outcome::refused(key!("reason-cut-incomplete-items")),
        |_| false,
    );
    assert!(matches!(out, Outcome::Refused { .. }));
    let refused_nl = s.banner().map(str::to_owned).expect("the refusal's banner");
    done(&mut s, "view.language", json!({"value": "en"}));
    let refused_en = s
        .banner()
        .map(str::to_owned)
        .expect("the refusal's banner stands");
    assert_ne!(refused_nl, refused_en, "{refused_nl} / {refused_en}");
    assert_eq!(
        refused_en,
        strings::sentence_of(&strings::keyed(key!("reason-cut-incomplete-items"), Vec::new()))
    );
    s.shutdown();
}

#[test]
fn a_failure_banner_starts_as_a_sentence() {
    let tmp = Tmp::new("banner-failure-case");
    let mut s = shell(&tmp);
    let out = s.run_said(
        Some("page.goto"),
        |_| Outcome::Failed {
            message: "no page has that folio".to_owned(),
        },
        |_| false,
    );
    assert!(matches!(out, Outcome::Failed { .. }));
    assert_eq!(s.banner(), Some("No page has that folio"));
}

/// A failure's words came in the language they were made in: with the language switched the banner goes, where a keyed
/// banner is worded again, so that no banner stands in the old language beside a window in the new one.
#[test]
fn a_failure_banner_goes_with_a_language_switch_and_a_keyed_one_stays() {
    use crate::common::done;
    use serde_json::json;
    let tmp = Tmp::new("banner-failure-language");
    let mut s = shell(&tmp);
    let out = s.run_said(
        Some("page.goto"),
        |_| Outcome::Failed {
            message: "no page has that folio".to_owned(),
        },
        |_| false,
    );
    assert!(matches!(out, Outcome::Failed { .. }));
    assert!(s.banner().is_some(), "the failure's banner is up");
    done(&mut s, "view.language", json!({"value": "nl"}));
    assert_eq!(
        s.banner(),
        None,
        "a failure's words cannot be said in Dutch: the banner goes"
    );
    // A keyed banner stays, in the new language's words.
    s.show_banner(key!("banner-settings-write"), &[]);
    done(&mut s, "view.language", json!({"value": "en"}));
    assert!(s.banner().is_some(), "a keyed banner stands over the switch");
    s.shutdown();
}
