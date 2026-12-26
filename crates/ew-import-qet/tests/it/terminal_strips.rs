// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Terminal elements become the terminals of strips (doc 14 §4.11), through the public project importer. The project
//! is written by hand with made-up content.

use ew_schema::Record;

use crate::frames_tables;

/// One row of terminal elements, each with `labels`' text as its label (empty: no label).
fn row(labels: &[&str]) -> String {
    let elements: String = (labels.iter().zip(1..))
        .map(|(label, n)| {
            format!(
                r#"<element type="embed://import/t.elmt" uuid="{{10000000-0000-4000-8000-00000000000{n}}}" x="{n}00" y="100" orientation="0"><terminals/><elementInformations><elementInformation name="label">{label}</elementInformation></elementInformations></element>"#
            )
        })
        .collect();
    format!(
        r#"<project version="0.100.0"><diagram folio="1" order="1"><elements>{elements}</elements></diagram>
<collection><category name="import"><element name="t.elmt">
<definition type="element" link_type="terminal" version="0.100" width="20" height="20" hotspot_x="10" hotspot_y="10">
<uuid uuid="{{20000000-0000-4000-8000-000000000001}}"/><names><name lang="en">Terminal</name></names>
<description><terminal x="0" y="-10" orientation="n" uuid="{{20000000-0000-4000-8000-000000000002}}"/>
<terminal x="0" y="10" orientation="s" uuid="{{20000000-0000-4000-8000-000000000003}}"/></description>
</definition></element></category></collection></project>"#
    )
}

#[test]
fn a_terminal_without_a_label_is_numbered_after_the_labelled_ones_of_its_strip() {
    let batch = frames_tables::import(&row(&["1", "", "2"]));
    let mut terminals: Vec<(u32, &str)> = (batch.records.iter())
        .filter_map(|r| match r {
            Record::Device(d) => d.aspects.terminal.as_ref(),
            _ => None,
        })
        .map(|t| (t.seq, t.designation.as_str()))
        .collect();
    terminals.sort_unstable();
    assert_eq!(terminals, [(1, "1"), (2, "3"), (3, "2")]);
}
