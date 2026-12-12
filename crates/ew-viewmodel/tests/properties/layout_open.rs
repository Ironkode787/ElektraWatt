// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sheet laid out with every topic open (`properties_layout_open`, doc 16a §6.8): the rows of a closed topic stand
//! in it, and opening a topic changes nothing about it, so that the window's label column, decided over it, stays
//! where it is while a topic opens.

use std::collections::BTreeSet;

use crate::common::{Tmp, done};
use ew_viewmodel::properties::{Block, rows_on_show};
use ew_viewmodel::shell::Mode;
use serde_json::json;

/// The keys of the rows in `blocks`.
fn keys(blocks: &[Block<'_>]) -> BTreeSet<String> {
    rows_on_show(blocks).iter().map(|v| v.row.key.clone()).collect()
}

#[test]
fn a_closed_topics_rows_stand_in_the_open_layout() {
    let tmp = Tmp::new("props-layout-open");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "props.project", json!({}));
    done(
        &mut s,
        "props.category",
        json!({"category": "more", "expanded": false}),
    );
    let shown = keys(&s.properties_layout());
    let every = keys(&s.properties_layout_open());
    assert!(shown.is_subset(&every), "what is on show is in it");
    assert!(
        every.len() > shown.len(),
        "the rows of More, which is closed, stand in it: {shown:?} against {every:?}"
    );
    done(
        &mut s,
        "props.category",
        json!({"category": "more", "expanded": true}),
    );
    assert!(keys(&s.properties_layout()).is_subset(&every));
    assert_eq!(
        keys(&s.properties_layout_open()),
        every,
        "a topic opening changes nothing"
    );
}
