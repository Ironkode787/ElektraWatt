// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Page digests, the page change status, the revision overview and the
//! `{page.last_changed_in}` placeholder over the sample with a revision history: its V1.0
//! released before page digests (historic) and an open V2.0 whose page notes name 101 and 105.

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use ew_api::output::{
    PAGE_DIGEST_RECIPE, PageDigest, Parallelism, changed_now, changed_pages, last_changed_in, page_digest,
    page_digests, page_layer, page_uuid,
};
use ew_api::{AnyCommand, Origin, Recovery, Session, SessionOptions, Submit};
use ew_derive::Query as _;
use ew_derive::{PageOrder, PageRef, Q, RepAnchorCell};
use ew_dl::{Item, ItemKind, Layer};
use ew_ids::Id;
use ew_schema::{Digest128, LibDocument, Page, Record, ReleaseRecord, Revision};
use ew_store::StoreOptions;
use serde_json::json;

fn cmd(name: &str, params: serde_json::Value) -> AnyCommand {
    AnyCommand {
        name: name.into(),
        params,
    }
}

/// The page with folio label `folio`.
fn folio(q: &Q, folio: &str) -> PageRef {
    q.get::<PageOrder>(())
        .entries
        .iter()
        .find(|e| e.folio == folio)
        .unwrap_or_else(|| panic!("no folio {folio}"))
        .page
}

fn id_of(page: PageRef) -> Id<Page> {
    Id::from_uuid(page_uuid(page))
}

/// The folio of every page whose digest differs between two digest maps.
fn differing(q: &Q, a: &BTreeMap<Id<Page>, Digest128>, b: &BTreeMap<Id<Page>, Digest128>) -> Vec<String> {
    q.get::<PageOrder>(())
        .entries
        .iter()
        .filter(|e| a.get(&id_of(e.page)) != b.get(&id_of(e.page)))
        .map(|e| e.folio.clone())
        .collect()
}

/// The revision (not a withdrawal record) labelled `label`.
fn revision(q: &Q, label: &str) -> Arc<Revision> {
    q.table::<Revision>()
        .iter()
        .find(|(_, r)| r.label.as_str() == label && !r.is_withdrawal())
        .map(|(_, r)| Arc::clone(r))
        .unwrap_or_else(|| panic!("no revision {label}"))
}

/// The folios of a page list, in its order.
fn folios(q: &Q, pages: &[PageRef]) -> Vec<String> {
    let order = q.get::<PageOrder>(());
    pages
        .iter()
        .map(|p| order.entry(*p).expect("in the page order").folio.clone())
        .collect()
}

/// The folios whose page is changed now, in page order.
fn changed_folios(q: &Q) -> Vec<String> {
    q.get::<PageOrder>(())
        .entries
        .iter()
        .filter(|e| changed_now(q, e.page))
        .map(|e| e.folio.clone())
        .collect()
}

/// Moves one representation of the drawn page `folio` by one grid step without leaving its frame cell, so that no
/// cross-reference text elsewhere changes (a move into another cell is a change of the pages that print the
/// cell). Returns the move's command. Panics when no representation of the page can move so.
fn move_within_cell(s: &mut Session, folio_label: &str) -> AnyCommand {
    let q = s.query();
    let PageRef::Drawn(page) = folio(&q, folio_label) else {
        panic!("{folio_label} is a drawn page");
    };
    let step = i64::try_from(q.pages().get(page).expect("the page").grid.num()).expect("a grid step");
    let mut reps: Vec<_> = q.idx().reps_by_page(page).collect();
    reps.sort();
    drop(q);
    for rep in reps {
        for dx in [step, -step] {
            let before = s.query().get::<RepAnchorCell>(rep).as_ref().clone();
            let command = cmd(
                "rep.move",
                json!({"reps": [rep.as_uuid().to_string()], "delta": [dx, 0]}),
            );
            let moved = s.execute(&command);
            if moved.is_err() {
                continue;
            }
            if before.is_some() && s.query().get::<RepAnchorCell>(rep).as_ref().clone() == before {
                return command;
            }
            s.undo(&Origin::Gui).expect("the move undoes");
        }
    }
    panic!("no representation of {folio_label} moves within its cell");
}

/// The texts of the glyph runs of a page's frame layer (the title block), groups included.
fn frame_texts(q: &Q, page: PageRef) -> Vec<String> {
    fn walk(items: &[Item], out: &mut Vec<String>) {
        for item in items {
            match &item.kind {
                ItemKind::Glyphs(run) => out.push(run.text.clone()),
                ItemKind::Group(g) => walk(&g.items, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&page_layer(q, page, Layer::Frame).list.items, &mut out);
    out
}

/// The sample with a revision history: its open V1.0 released on 2025-03-03 (historic: no page digests), and an open
/// V2.0 of 2025-04-14 whose page notes name 101 and 105.
fn history() -> Session {
    history_variant(None, None)
}

/// The binding of a page's "Changed in".
const CHANGED_IN: &str = "{page.last_changed_in}";

type Digests = BTreeMap<Id<Page>, Digest128>;

/// [`history`] with its title block's "Revision:" cell bound to `cell`, when given (a fixture title block), and V1.0
/// released with these page digests of this recipe, when given (a digest-based release).
fn history_variant(cell: Option<&str>, digests: Option<(Digests, Option<u32>)>) -> Session {
    let pages: BTreeMap<String, String> = common::sample()
        .page_rows()
        .into_iter()
        .map(|r| (r.folio.clone(), r.id.to_string()))
        .collect();
    let (project, mut records, mut lib) = common::sample_records();
    for r in &mut records {
        if let Record::Revision(rev) = r
            && rev.label.as_str() == "V1.0"
        {
            let mut v = serde_json::to_value(&*rev).expect("a revision");
            v["date"] = json!("2025-03-03");
            v["state"] = json!("released");
            *rev = serde_json::from_value(v).expect("the released V1.0");
        }
    }
    records.push(
        Record::from_value(json!({
            "$k": "revision", "id": "31a45c26-4b99-565c-bbac-68077de2577c", "label": "V2.0", "date": "2025-04-14",
            "description": "Changes on 101 and 105", "state": "open",
            "page_notes": [{"page": pages["101"]}, {"page": pages["105"]}]
        }))
        .expect("V2.0"),
    );
    if let Some(cell) = cell {
        let rebind = |text: String| text.replace("\"{revision.current.label}\"", &format!("\"{cell}\""));
        let mut hits = 0;
        for d in &mut lib {
            let text = serde_json::to_string(&*d).expect("a document serialises");
            let new = rebind(text.clone());
            if new != text {
                hits += 1;
                *d = LibDocument::from_json(&new).expect("the fixture form reads");
            }
        }
        assert!(hits > 0, "the sample's title block binds the revision label");
    }
    if let Some((digests, recipe)) = digests {
        for r in &mut records {
            if let Record::Revision(rev) = r
                && rev.label.as_str() == "V1.0"
            {
                rev.release = Some(ReleaseRecord {
                    page_digests: Some(digests.clone()),
                    page_digest_recipe: recipe,
                    ..ReleaseRecord::default()
                });
            }
        }
    }
    common::session_of(project, records, lib)
}

fn store_options(state: &Path) -> StoreOptions {
    let mut o = StoreOptions::new("ElektraWatt test");
    o.state_dir = Some(state.to_path_buf());
    o
}

/// The digest of every page is the same in two sessions, on 1 and 4 threads, page by page and as a map, and
/// after the project is written to a directory and opened again; the pages' digests differ.
#[test]
fn the_digests_are_stable_across_runs_threads_and_a_save() {
    let a = history();
    let q = a.query();
    let serial = page_digests(&q, Parallelism::Serial);
    let order = q.get::<PageOrder>(());
    assert_eq!(serial.len(), order.entries.len(), "one digest per page");
    let distinct: BTreeSet<Digest128> = serial.values().copied().collect();
    assert_eq!(distinct.len(), serial.len(), "no two pages print the same");
    assert_eq!(page_digests(&q, Parallelism::threads(4)), serial, "4 threads");
    for e in &order.entries {
        assert_eq!(
            page_digest(&q, e.page),
            serial.get(&id_of(e.page)).copied(),
            "{}",
            e.folio
        );
    }
    let b = history();
    assert_eq!(
        page_digests(&b.query(), Parallelism::Serial),
        serial,
        "a second run"
    );

    let dir = ew_testdir::Tmp::new("ew-pd1-project");
    let state = ew_testdir::Tmp::new("ew-pd1-state");
    let mut c = history();
    c.create(&dir, store_options(&state))
        .expect("the project is written");
    c.close();
    let (reopened, _) = Session::open(
        &dir,
        store_options(&state),
        SessionOptions::default(),
        Recovery::Keep,
    )
    .expect("the written project opens");
    assert_eq!(
        page_digests(&reopened.query(), Parallelism::threads(4)),
        serial,
        "after a save and a reload"
    );
    reopened.close();
}

/// Moving a representation on folio 101 changes 101's digest and no other (undo restores it); changing only
/// the open revision's label, which every title block prints, changes none.
#[test]
fn a_move_on_101_changes_101_only_and_a_label_changes_none() {
    let mut s = history();
    let before = page_digests(&s.query(), Parallelism::Serial);
    move_within_cell(&mut s, "101");
    let q = s.query();
    assert_eq!(
        differing(&q, &before, &page_digests(&q, Parallelism::Serial)),
        ["101"]
    );
    drop(q);
    s.undo(&Origin::Gui).expect("the move undoes");
    assert_eq!(page_digests(&s.query(), Parallelism::Serial), before, "undo");

    let v2 = revision(&s.query(), "V2.0");
    s.execute(&cmd(
        "fields.set",
        json!({"kind": "revision", "targets": [v2.id.as_uuid().to_string()], "path": "label", "value": "V2.1"}),
    ))
    .expect("the open revision's label is editable");
    let q = s.query();
    let p101 = folio(&q, "101");
    assert!(
        frame_texts(&q, p101).iter().any(|t| t == "Revision: V2.1"),
        "the title block prints the new label"
    );
    assert_eq!(
        differing(&q, &before, &page_digests(&q, Parallelism::Serial)),
        Vec::<String>::new()
    );
}

/// A page added in the open revision changes the pages that say so: itself, the contents page that lists it, its two
/// neighbours, whose title blocks name the page before and after them, and the revision overview. The other pages keep
/// their release's paper, though the project counts one page more and theirs stand one place further.
#[test]
fn a_page_added_changes_no_page_but_those_that_name_it() {
    let digests = page_digests(&history().query(), Parallelism::Serial);
    let mut s = history_variant(None, Some((digests, Some(PAGE_DIGEST_RECIPE))));
    let v2 = revision(&s.query(), "V2.0").id.as_uuid().to_string();
    s.execute(&cmd(
        "fields.set",
        json!({"kind": "revision", "targets": [v2], "path": "page_notes", "value": []}),
    ))
    .expect("no page noted");
    let before = changed_folios(&s.query());
    s.execute(&cmd("page.create", json!({"number": 203, "title": "Added"})))
        .expect("a page added");
    let q = s.query();
    let order = q.get::<PageOrder>(());
    let added = order
        .entries
        .iter()
        .position(|e| e.folio == "203")
        .expect("the page");
    let mut expected: Vec<String> = [added - 1, added, added + 1]
        .map(|i| order.entries[i].folio.clone())
        .to_vec();
    expected.extend(before);
    let changed = changed_folios(&q);
    let contents = |f: &str| f == "2" || f.starts_with("2.");
    let others: Vec<&String> = (changed.iter())
        .filter(|f| !contents(f) && !expected.contains(f))
        .collect();
    assert!(others.is_empty(), "{others:?} of {changed:?}");
    assert!(expected.iter().all(|f| changed.contains(f)), "{changed:?}");
    assert!(changed.iter().any(|f| contents(f)), "{changed:?}");
}

/// The digest of every page as the first recipe made it, which took each page's place and the count of pages, and whose
/// number no release stored.
fn digests_of_the_first_recipe(q: &Q) -> BTreeMap<Id<Page>, Digest128> {
    use ew_derive::TbValue;
    use sha2::{Digest as _, Sha256};
    let digest = |e: &ew_derive::PageEntry| {
        let own = |b: &ew_schema::ReportBlock| {
            matches!(
                b.source,
                ew_schema::ReportSource::Kind(ew_schema::ReportKind::RevisionOverview)
            )
        };
        let overview = matches!(e.page, PageRef::Generated { block, .. }
            if q.report_blocks().get(block).is_some_and(|b| own(b)));
        let layers: Vec<Layer> = (ew_api::output::page_kind(e).layers().iter().copied())
            .filter(|l| !matches!(l, Layer::Frame | Layer::Highlights | Layer::Revision))
            .filter(|l| !(overview && *l == Layer::Tables))
            .collect();
        let mut c = ew_dl::Canonical::new();
        c.fixed(b"ew-page-digest/1\n");
        c.u32(ew_dl::canonical::CANONICAL_VERSION);
        c.count(layers.len());
        for layer in layers {
            let l = page_layer(q, e.page, layer);
            c.str(layer.name());
            c.display_list(&l.list);
            c.geometry(&l.geometry);
        }
        let title = q.get::<ew_derive::TitleBlockValues>(e.page);
        let values: Vec<_> = (title.values.iter())
            .filter(|(p, _)| !p.starts_with("revision.") && *p != "page.last_changed_in")
            .filter(|(_, v)| !matches!(v, TbValue::Date(_)))
            .collect();
        c.count(values.len());
        for (path, value) in values {
            c.str(path);
            match value {
                TbValue::Text(t) => {
                    c.u8(0);
                    c.str(t);
                }
                TbValue::Ml(m) => {
                    c.u8(1);
                    c.flag(!m.is_neutral());
                    if let Some(text) = m.as_neutral() {
                        c.str(text);
                    } else {
                        c.count(m.languages().count());
                        for lang in m.languages() {
                            c.str(lang.as_str());
                            c.str(m.get(lang).expect("its text"));
                        }
                    }
                }
                TbValue::Tag { full, displayed } => {
                    c.u8(3);
                    c.str(full);
                    c.str(displayed);
                }
                other => panic!("the sample's title blocks print no {other:?}"),
            }
        }
        let sha = Sha256::digest(c.as_bytes());
        Digest128(u128::from_be_bytes(sha[..16].try_into().expect("16 bytes")))
    };
    (q.get::<PageOrder>(()).entries.iter())
        .map(|e| (id_of(e.page), digest(e)))
        .collect()
}

/// A project an older version of the program released, whose digests hold every page's place and the count of pages,
/// opened without that release's archive: a page added marks the pages it marks in a project released by this version,
/// not every page after it.
#[test]
fn a_release_of_the_older_recipe_is_compared_by_it() {
    let added = |digests, recipe| {
        let mut s = history_variant(None, Some((digests, recipe)));
        let nothing = changed_folios(&s.query());
        s.execute(&cmd("page.create", json!({"number": 203, "title": "Added"})))
            .expect("a page added");
        (nothing, changed_folios(&s.query()))
    };
    let s = history();
    let older = added(digests_of_the_first_recipe(&s.query()), None);
    let now = added(
        page_digests(&s.query(), Parallelism::Serial),
        Some(PAGE_DIGEST_RECIPE),
    );
    assert_eq!(older.0, ["101", "105", "911"], "the noted pages and the overview");
    assert_eq!(older, now);
}

/// A title block that prints the page's place among the project's pages: a page added before a page makes what it prints
/// wrong, so every page after it is changed, and before it no page more. The place alone does it: where the title block
/// prints the count of pages instead, only the pages that name the new one are, as with the sample's own frames.
#[test]
fn a_page_that_prints_its_place_is_changed_when_that_is_another() {
    let changed = |cell: Option<&str>| {
        let digests = page_digests(&history_variant(cell, None).query(), Parallelism::Serial);
        let mut s = history_variant(cell, Some((digests, Some(PAGE_DIGEST_RECIPE))));
        s.execute(&cmd("page.create", json!({"number": 203, "title": "Added"})))
            .expect("a page added");
        let q = s.query();
        let order = q.get::<PageOrder>(());
        let folios: Vec<String> = order.entries.iter().map(|e| e.folio.clone()).collect();
        let at = folios.iter().position(|f| f == "203").expect("the page");
        let is_changed = |f: &String| changed_folios(&q).contains(f);
        let before: Vec<String> = folios[..at].iter().filter(|f| is_changed(f)).cloned().collect();
        let kept: Vec<String> = folios[at..].iter().filter(|f| !is_changed(f)).cloned().collect();
        (before, kept)
    };
    let own = changed(None);
    assert!(!own.1.is_empty(), "a page after it that keeps its paper");
    assert_eq!(
        changed(Some("Sheet {doc.page_index}")),
        (own.0.clone(), Vec::new())
    );
    assert_eq!(changed(Some("Of {doc.page_count}")), own);
}

/// V1.0 is historic (no digests), so V2.0's changes are its page notes, 101 and 105; folio 911 lists V1.0
/// released and V2.0 open with those pages, a withdrawal record directly after the revision it withdraws; the page
/// navigator's "Changed in" is V2.0 on 101 and 105 and V1.0 on every other page.
#[test]
fn the_history_changes_101_and_105_in_v2() {
    let mut s = history();
    let q = s.query();
    assert_eq!(
        folios(&q, &changed_pages(&q, &revision(&q, "V2.0"))),
        ["101", "105"]
    );
    assert_eq!(
        folios(&q, &changed_pages(&q, &revision(&q, "V1.0"))),
        Vec::<String>::new()
    );
    assert_eq!(changed_folios(&q), ["101", "105"]);
    let order = q.get::<PageOrder>(());
    for e in &order.entries {
        let want = if ["101", "105"].contains(&e.folio.as_str()) {
            "V2.0"
        } else {
            "V1.0"
        };
        assert_eq!(last_changed_in(&q, e.page).as_deref(), Some(want), "{}", e.folio);
    }
    drop(q);
    let rows = s.page_rows();
    assert!(!rows.is_empty());
    for r in &rows {
        let want = if ["101", "105"].contains(&r.folio.as_str()) {
            "V2.0"
        } else {
            "V1.0"
        };
        assert_eq!(r.changed_in.as_deref(), Some(want), "{}", r.folio);
    }

    let table = s.page_list_table("911").expect("folio 911 has a table");
    assert_eq!(
        table.columns,
        ["Revision", "Date", "Author", "Checker", "State", "Changed pages"]
    );
    assert!(table.note.is_none());
    let cells: Vec<Vec<String>> = table.rows.iter().map(|r| r.cells.clone()).collect();
    assert_eq!(
        cells,
        [
            ["V1.0", "03-03-2025", "", "", "released", ""],
            ["V2.0", "14-04-2025", "", "", "open", "101, 105"],
        ]
    );

    let v1 = revision(&s.query(), "V1.0");
    s.execute_with(
        &cmd(
            "revision.withdraw",
            json!({"revision": v1.id.as_uuid().to_string(), "reason": "superseded"}),
        ),
        Submit::from(Origin::Gui),
    )
    .expect("a released revision is withdrawn from the GUI");
    let table = s.page_list_table("911").expect("folio 911 has a table");
    let listed: Vec<(&str, &str)> = table
        .rows
        .iter()
        .map(|r| (r.cells[0].as_str(), r.cells[4].as_str()))
        .collect();
    assert_eq!(
        listed,
        [("V1.0", "released"), ("V1.0", "withdrawn"), ("V2.0", "open")]
    );
}

/// With V1.0 released with page digests (the digest branch), a drawn page is changed now when its digest
/// differs or V2.0's page notes name it (doc 15 §5.6: the release's `changed_pages(r)` unions `r.page_notes` into the
/// digest-changed pages). V2.0 notes 101 and 105, whose digests did not change: they are changed
/// in V2.0 in the overview and the "Changed in" column, 102 stays at V1.0 until an edit on it, and folio 911 lists
/// V2.0's pages from the digests and the notes.
#[test]
fn a_digest_based_release_follows_the_digests_and_the_page_notes() {
    let digests = page_digests(&history().query(), Parallelism::Serial);
    let mut s = history_variant(None, Some((digests, Some(PAGE_DIGEST_RECIPE))));
    let q = s.query();
    assert_eq!(
        changed_folios(&q),
        ["101", "105", "911"],
        "the noted pages and the revision overview"
    );
    assert_eq!(last_changed_in(&q, folio(&q, "101")).as_deref(), Some("V2.0"));
    assert_eq!(last_changed_in(&q, folio(&q, "102")).as_deref(), Some("V1.0"));
    assert_eq!(last_changed_in(&q, folio(&q, "911")).as_deref(), Some("V2.0"));
    drop(q);
    let changed = |s: &Session, f: &str| {
        s.page_rows()
            .iter()
            .find(|r| r.folio == f)
            .and_then(|r| r.changed_in.clone())
    };
    assert_eq!(
        changed(&s, "101").as_deref(),
        Some("V2.0"),
        "noted, digest unchanged"
    );
    assert_eq!(changed(&s, "102").as_deref(), Some("V1.0"));
    let table = s.page_list_table("911").expect("folio 911 has a table");
    assert_eq!(table.rows[1].cells[0], "V2.0");
    assert_eq!(table.rows[1].cells[5], "101, 105, 911");

    move_within_cell(&mut s, "102");
    let q = s.query();
    assert_eq!(changed_folios(&q), ["101", "102", "105", "911"]);
    assert_eq!(last_changed_in(&q, folio(&q, "102")).as_deref(), Some("V2.0"));
    assert_eq!(
        folios(&q, &changed_pages(&q, &revision(&q, "V2.0"))),
        ["101", "102", "105", "911"]
    );
    drop(q);
    assert_eq!(changed(&s, "102").as_deref(), Some("V2.0"));
    assert_eq!(
        changed(&s, "105").as_deref(),
        Some("V2.0"),
        "noted, digest unchanged"
    );
    let table = s.page_list_table("911").expect("folio 911 has a table");
    assert_eq!(table.rows[1].cells[0], "V2.0");
    assert_eq!(table.rows[1].cells[5], "101, 102, 105, 911");
}

/// A title block that binds `{page.last_changed_in}` prints V2.0 on 101 and 105 and V1.0 on every other drawn
/// page; in the digest branch the page bindings take the digest-based value (102 after an edit on it; the noted
/// pages 101 and 105 stay V2.0) and an unnoted, unchanged page keeps V1.0.
#[test]
fn the_placeholder_prints_the_revision_that_last_changed_the_page() {
    let s = history_variant(Some(CHANGED_IN), None);
    let q = s.query();
    for e in q.get::<PageOrder>(()).entries.iter() {
        let PageRef::Drawn(_) = e.page else {
            continue;
        };
        let want = if ["101", "105"].contains(&e.folio.as_str()) {
            "Revision: V2.0"
        } else {
            "Revision: V1.0"
        };
        let texts = frame_texts(&q, e.page);
        assert!(texts.iter().any(|t| t == want), "{}: {texts:?}", e.folio);
    }
    drop(q);

    let digests = page_digests(&history().query(), Parallelism::Serial);
    let mut s = history_variant(Some(CHANGED_IN), Some((digests, Some(PAGE_DIGEST_RECIPE))));
    move_within_cell(&mut s, "102");
    let q = s.query();
    for (f, want) in [
        ("102", "Revision: V2.0"),
        ("101", "Revision: V2.0"),
        ("105", "Revision: V2.0"),
    ] {
        let texts = frame_texts(&q, folio(&q, f));
        assert!(texts.iter().any(|t| t == want), "{f}: {texts:?}");
    }
    for e in q.get::<PageOrder>(()).entries.iter() {
        if !matches!(e.page, PageRef::Drawn(_)) || ["101", "102", "105"].contains(&e.folio.as_str()) {
            continue;
        }
        let texts = frame_texts(&q, e.page);
        assert!(
            texts.iter().any(|t| t == "Revision: V1.0"),
            "{}: {texts:?}",
            e.folio
        );
    }
}

/// The page digest is a memoised query (Class I, doc 15 §5.6). In the digest branch a second read of every
/// page's change status runs no digest again, and a move on 102 runs only 102's digest again (101 and 105 are named
/// by V2.0's page notes, so their status does not read their digests).
#[test]
fn the_digest_is_memoised_per_page() {
    let digests = page_digests(&history().query(), Parallelism::Serial);
    let mut s = history_variant(None, Some((digests, Some(PAGE_DIGEST_RECIPE))));
    let runs = |s: &Session| {
        s.memo()
            .expect("a memoising session")
            .total_stats()
            .family(PageDigest::FAMILY)
            .re_executions
    };
    let status = |s: &Session| {
        let q = s.query();
        let pages: Vec<PageRef> = q.get::<PageOrder>(()).entries.iter().map(|e| e.page).collect();
        pages
            .iter()
            .map(|p| (changed_now(&q, *p), last_changed_in(&q, *p)))
            .collect::<Vec<_>>()
    };
    let first = status(&s);
    let after_first = runs(&s);
    assert!(after_first > 0, "the first read runs the digests");
    assert_eq!(status(&s), first);
    assert_eq!(runs(&s), after_first, "a second read runs no digest again");

    // The move is found (and undone) first: the store drops the memos no read reaches at a closing revision, so the
    // counted step is that move run again between two reads of every page's status.
    let command = move_within_cell(&mut s, "102");
    s.undo(&Origin::Gui).expect("the move undoes");
    assert_eq!(status(&s), first, "undo");
    s.execute(&command).expect("the move runs again");
    let before_read = runs(&s);
    let moved = status(&s);
    assert_eq!(runs(&s) - before_read, 1, "only 102's digest runs again");
    assert!(
        changed_now(&s.query(), folio(&s.query(), "102")),
        "102 is changed now"
    );
    assert_ne!(moved, first);
}
