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
