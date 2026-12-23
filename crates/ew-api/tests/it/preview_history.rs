// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The public items below the shell: `Session::preview_entities` on a fixture command of
//! each change kind and on a renumber of the sample's section 1, and `Session::history_view` on a fixture
//! history of four GUI steps, a script step and an external change.

use ew_api::output::PreviewEntity;
use ew_api::window::HistoryRow;
use ew_api::{AnyCommand, Origin, Session, Submit};
use ew_ids::Uuid;
use serde_json::json;

fn fresh() -> Session {
    crate::common::new_project(7)
}

fn cmd(name: &str, params: serde_json::Value) -> AnyCommand {
    AnyCommand {
        name: name.into(),
        params,
    }
}

/// The ID of the page printed `folio`.
fn page_id(s: &Session, folio: &str) -> Uuid {
    s.page_rows()
        .into_iter()
        .find(|r| r.folio == folio)
        .unwrap_or_else(|| panic!("no folio {folio}"))
        .id
}

/// `(change, kind, label, fields)` of each line.
fn lines(v: &[PreviewEntity]) -> Vec<(&str, &str, &str, Vec<&str>)> {
    v.iter()
        .map(|e| {
            (
                e.change,
                e.kind.as_str(),
                e.label.as_str(),
                e.fields.iter().map(String::as_str).collect(),
            )
        })
        .collect()
}

#[test]
fn preview_entities_label_added_changed_and_removed_records_in_order() {
    let mut s = fresh();
    let first = s.page_labels()[0].clone();
    let first_id = page_id(&s, &first);

    // Added: the candidate's label (the new page's folio), no fields.
    let p = s
        .preview(&cmd("page.create", json!({ "after": first_id.to_string() })))
        .unwrap();
    let added = s.preview_entities(&p);
    let pages: Vec<&PreviewEntity> = added.iter().filter(|e| e.kind == "page").collect();
    assert_eq!(pages.len(), 1, "{added:?}");
    assert_eq!(pages[0].change, "added");
    assert_eq!(pages[0].label, format!("{}", first.parse::<u32>().unwrap() + 1));
    assert!(pages[0].fields.is_empty());
    assert_eq!(added.len(), p.diff().len(), "one line per entity change");
    s.commit(p).unwrap();
    let second = s.page_labels()[1].clone();

    // Changed: the current label (the old folio) and the changed top-level members, sorted.
    let p = s
        .preview(&cmd(
            "page.renumber",
            json!({ "scope": "project", "start": 40, "step": 5 }),
        ))
        .unwrap();
    let changed = s.preview_entities(&p);
    assert_eq!(
        lines(&changed),
        [
            ("changed", "page", first.as_str(), vec!["folio"]),
            ("changed", "page", second.as_str(), vec!["folio"]),
        ]
    );

    // Removed: the current label; the order is change, kind, label (natural), ID.
    let p = s
        .preview(&cmd(
            "page.delete",
            json!({ "pages": [page_id(&s, &second).to_string()] }),
        ))
        .unwrap();
    let removed = s.preview_entities(&p);
    assert!(
        removed
            .iter()
            .any(|e| e.change == "removed" && e.kind == "page" && e.label == second)
    );
    let ranks: Vec<u8> = removed
        .iter()
        .map(|e| match e.change {
            "added" => 0,
            "changed" => 1,
            _ => 2,
        })
        .collect();
    assert!(ranks.is_sorted(), "{removed:?}");
    for w in removed.windows(2) {
        if w[0].change == w[1].change {
            assert!(w[0].kind <= w[1].kind, "{removed:?}");
        }
    }
}

/// A renumber of the sample's section 1 in steps of two (102 to 103, 103 to 105, 104 to 107, 105 to 109, and the
/// sub-page 105.1 with its page): its preview lists the five page records, changed in their folio only; every tag that
/// changes is a tag of a device on a moved page, which follows its page (the sample's page-based numbering), and
/// cross-references change.
#[test]
fn a_page_renumber_previews_its_pages_and_the_tags_that_follow() {
    let mut s = crate::common::sample();
    let section = s
        .query()
        .sections()
        .iter()
        .find(|(_, x)| x.number == 1)
        .map(|(id, _)| id.as_uuid())
        .unwrap();
    let p = s
        .preview(&cmd(
            "page.renumber",
            json!({"scope":{"section": section.to_string()},"start":101,"step":2,"keep_gaps":false}),
        ))
        .unwrap();
    let entities = s.preview_entities(&p);
    assert_eq!(entities.len(), 5, "{entities:?}");
    assert!(
        entities
            .iter()
            .all(|e| e.change == "changed" && e.kind == "page" && e.fields == ["folio"]),
        "{entities:?}"
    );
    let moved = [("102", "103"), ("103", "105"), ("104", "107"), ("105", "109")];
    let d = s.derived_diff(&p);
    assert!(!d.tags.is_empty());
    for t in &d.tags {
        let (from, to) = moved
            .iter()
            .find(|(from, _)| t.before.contains(from))
            .unwrap_or_else(|| panic!("{} is on no moved page", t.before));
        assert_eq!(t.after, t.before.replacen(from, to, 1), "{t:?}");
    }
    assert!(!d.xrefs.is_empty());
}

/// `(label, origin, step, pages)` of a row.
fn row(r: &HistoryRow) -> (&str, &str, bool, Vec<&str>) {
    (
        r.label.as_str(),
        r.origin.as_str(),
        r.step,
        r.pages.iter().map(String::as_str).collect(),
    )
}

#[test]
fn history_view_lists_rows_origins_and_pages() {
    let mut s = fresh();
    let first = s.page_labels()[0].clone();
    let first_id = page_id(&s, &first);
    let gui = || Submit::from(Origin::Gui);
    // GUI 1 and 2: two pages after the first.
    s.execute_with(
        &cmd("page.create", json!({ "after": first_id.to_string() })),
        gui(),
    )
    .unwrap();
    let second = s.page_labels()[1].clone();
    s.execute_with(
        &cmd(
            "page.create",
            json!({ "after": page_id(&s, &second).to_string() }),
        ),
        gui(),
    )
    .unwrap();
    let third = s.page_labels()[2].clone();
    // GUI 3: a title edit of the third page.
    let third_id = page_id(&s, &third).to_string();
    let title = |text: &str| {
        cmd(
            "fields.set",
            json!({ "kind": "page", "targets": [third_id], "path": "title", "value": text }),
        )
    };
    s.execute_with(&title("AB"), gui()).unwrap();
    // A script step and an external change.
    s.execute_with(
        &cmd(
            "fields.set",
            json!({ "kind": "page", "targets": [first_id.to_string()], "path": "title", "value": "S" }),
        ),
        Submit::from(Origin::CmdLog {
            file: "scripts/b2.ewui".into(),
        }),
    )
    .unwrap();
    s.execute_with(
        &cmd(
            "fields.set",
            json!({ "kind": "page", "targets": [page_id(&s, &second).to_string()], "path": "title", "value": "X" }),
        ),
        Submit::from(Origin::External),
    )
    .unwrap();
    // GUI 4.
    let p = s
        .preview_with(
            &cmd(
                "page.delete",
                json!({ "pages": [page_id(&s, &third).to_string()] }),
            ),
            gui(),
        )
        .unwrap();
    s.commit(p).unwrap();

    let v = s.history_view();
    let rows: Vec<_> = v.rows.iter().map(row).collect();
    let labels: Vec<&str> = rows.iter().map(|r| r.0).collect();
    assert_eq!(
        labels,
        [
            "page.create",
            "page.create",
            "fields.set.page/title",
            "fields.set.page/title",
            "fields.set.page/title",
            "page.delete"
        ]
    );
    let origins: Vec<&str> = rows.iter().map(|r| r.1).collect();
    assert_eq!(
        origins,
        ["GUI", "GUI", "GUI", "script b2.ewui", "external change", "GUI"]
    );
    assert!(rows.iter().all(|r| r.2), "every entry is a step");
    assert_eq!(rows[0].3, [second.as_str()]);
    assert_eq!(
        rows[2].3,
        Vec::<&str>::new(),
        "the deleted page is no longer in the model"
    );
    assert_eq!(rows[3].3, [first.as_str()]);
    assert_eq!(rows[4].3, [second.as_str()]);
    assert_eq!(v.cursor, 6);
    assert_eq!(
        v.rows.iter().map(|r| r.index).collect::<Vec<_>>(),
        [0, 1, 2, 3, 4, 5]
    );
    assert!(v.rows.windows(2).all(|w| w[0].rev < w[1].rev), "revisions ascend");
    assert!(v.max_steps > 0 && v.max_bytes > 0 && v.bytes > 0);

    // An undo moves the cursor; the rows stay.
    s.undo(&Origin::Gui).unwrap();
    let after = s.history_view();
    assert_eq!(after.cursor, 5);
    assert_eq!(after.rows.len(), 6);
    assert_eq!(after.rows[2].pages, [third.as_str()], "the page is back");

    // Show changes: the entry's records with the current labels.
    let shown = s.history_entities(1);
    let label = format!("{third} AB");
    assert_eq!(
        lines(&shown),
        [("added", "page", label.as_str(), Vec::<&str>::new())]
    );
    assert!(s.history_entities(99).is_empty());
}

/// A preview says an input by its address and the sensor it takes, and a clamp by its name: the lines read "Changed
/// channel (target)" and "Changed function (connection point overrides)", which name neither.
#[test]
fn a_preview_names_the_input_the_sensor_and_the_clamp() {
    let mut s = crate::common::sample();
    let q = s.query();
    let sensor = (q.functions().iter())
        .find(|(_, f)| f.device.is_some_and(|d| ew_derive::short_tag(&q, d) == "-101F1"))
        .map(|(id, _)| id)
        .expect("the breaker's function");
    let channel = (q.table::<ew_schema::Channel>().iter())
        .find(|(_, c)| c.target.is_none())
        .map(|(id, _)| id)
        .expect("an input without a sensor");
    let said = |s: &mut Session, params: serde_json::Value| -> Vec<String> {
        let p = s.preview(&cmd("fields.set", params)).unwrap();
        s.preview_entities(&p)
            .iter()
            .filter_map(|e| Some(e.words.as_ref()?.english()))
            .collect()
    };
    let address = s.channel_words(channel.as_uuid()).unwrap();
    assert_eq!(
        said(
            &mut s,
            json!({"kind": "channel", "targets": [channel], "path": "target", "value": sensor})
        ),
        [format!("{address} takes -101F1")]
    );
    let clamp = s.cp_text(sensor.as_uuid(), 0);
    assert!(clamp.starts_with("-101F1:"), "{clamp}");
    assert_eq!(
        said(
            &mut s,
            json!({
                "kind": "function", "targets": [sensor], "path": "cp_overrides",
                "value": [{"idx": 0, "unused": true}],
            })
        ),
        [format!("{clamp} is marked as not used")]
    );
}
