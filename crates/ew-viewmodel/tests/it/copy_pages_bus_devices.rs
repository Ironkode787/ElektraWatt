// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Copy pages… of a page with a bus device says what its copy still needs: the card and the toast after Apply say the
//! same sentence, naming the copy by its own tag. The sample's 201, its valve terminal on PROFIBUS.

use crate::common;

use common::{Tmp, done, toast};
use ew_viewmodel::shell::Mode;
use serde_json::json;

#[test]
fn a_copied_bus_device_is_said_to_need_its_bus_line_and_address() {
    let tmp = Tmp::new("copy-pages-bus");
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    done(
        &mut s,
        "pages.copy",
        json!({"pages": ["201"], "offset": 10, "rename": {"-201": "-211"}}),
    );
    let notices = s.preview_pane().notice_words().join("\n");
    let bus = "copies on no bus and without an address until their bus line is drawn on a bus page: -211K1";
    assert!(notices.contains(&format!("C{}", &bus[1..])), "{notices}");
    assert!(!notices.contains("-201K1"), "no tag of the original: {notices}");
    done(&mut s, "preview.apply", json!({}));
    // The copy's toast (what it left unbound stands above it, in a toast of its own).
    let said = s
        .notifications()
        .visible()
        .iter()
        .map(|n| n.text.clone())
        .find(|t| t.starts_with("Copied"))
        .unwrap_or_else(|| toast(&s));
    assert!(
        said.starts_with("Copied 1 page: 211. The copy: ") && said.contains(bus),
        "{said}"
    );
}

/// What Copy pages… leaves unbound stands whole in the card, which a person reads before Apply: the pane wraps it and
/// never cuts it to its row, up to the last thing it names (the toast after Apply names the first few). The sample's 104,
/// whose bus devices and output channels are bound to what stays on 105 and 201.
#[test]
fn the_card_says_whole_what_the_copy_leaves_unbound() {
    let tmp = Tmp::new("copy-pages-unbound");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    done(
        &mut s,
        "pages.copy",
        json!({"pages": ["104"], "after": "104"}),
    );
    let pane = s.preview_pane();
    let whole: Vec<String> = pane
        .notices()
        .iter()
        .filter(|n| n.whole())
        .map(|n| n.words())
        .collect();
    let [lost] = whole.as_slice() else {
        panic!("one notice of what the copy leaves unbound: {whole:?}");
    };
    assert!(
        lost.starts_with("Left unbound")
            && lost.contains("channel 6 of -1041K1 (bound to -201K1-Q4)")
            && !lost.contains("more"),
        "{lost}"
    );
    assert!(
        pane.notices().iter().any(|n| !n.whole()),
        "the card's other notices keep to their row"
    );
}
