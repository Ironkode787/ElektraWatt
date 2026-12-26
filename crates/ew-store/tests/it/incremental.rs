// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Incremental saves equal full saves (NFR-REL-16, FR-COL-002): random edit sequences over the sample
//! project, each step saved from its dirty key set, with the disk compared to a from-scratch rendering. The layout's
//! edits run through the same check (`layout_incremental`).

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use common::{apply, device_with_text, mem_project, options, page_copy, project_files, root, unused_folio};
use ew_model::{AnyKey, AnyRow, Model, Op};
use ew_schema::{Connection, Device, Function, FunctionKind, Kind, Page, Representation};
use ew_store::mem::{DirSync, MemVfs};
use ew_store::{Changes, OpenMode, Store};
use proptest::prelude::*;

/// Files by project-relative path.
type Files = BTreeMap<String, Vec<u8>>;

/// One random edit: a kind and two random numbers, resolved modulo the sizes of the tables.
pub type Edit = (u8, u32, u32);

pub fn pick<T: Clone>(items: &[T], n: u32) -> Option<T> {
    (!items.is_empty()).then(|| items[n as usize % items.len()].clone())
}

/// The ops of one random edit against `model`; `None` when there is nothing to edit.
fn ops_of(model: &Model, (kind, a, b): Edit, fresh: &mut u64, step: usize) -> Option<Vec<Op>> {
    match kind % 6 {
        0 => {
            let devices: Vec<_> = model
                .table::<Device>()
                .iter()
                .map(|(_, d)| Arc::clone(d))
                .collect();
            let d = pick(&devices, a)?;
            let after = device_with_text(&d, &format!("text {step} {b}"));
            Some(vec![Op::update(AnyRow::Device(d), AnyRow::of(after))])
        }
        1 => {
            let pages: Vec<_> = model.table::<Page>().iter().map(|(_, p)| Arc::clone(p)).collect();
            let p = pick(&pages, a)?;
            *fresh += 1;
            let folio = unused_folio(model, 1000);
            Some(vec![Op::insert(AnyRow::of(page_copy(&p, 0x100 + *fresh, folio)))])
        }
        2 => {
            let pages: Vec<_> = model.table::<Page>().iter().map(|(_, p)| Arc::clone(p)).collect();
            let p = pick(&pages, a)?;
            model.delete_plan(&(Kind::Page, p.id.cast())).ok()
        }
        3 => {
            let fns: Vec<_> = model
                .table::<Function>()
                .iter()
                .map(|(_, f)| Arc::clone(f))
                .collect();
            let devices: Vec<_> = model
                .table::<Device>()
                .iter()
                .map(|(_, d)| Arc::clone(d))
                .collect();
            let f = pick(&fns, a)?;
            let d = pick(&devices, b)?;
            let mut after = (*f).clone();
            after.device = Some(d.id);
            Some(vec![Op::update(AnyRow::Function(f), AnyRow::of(after))])
        }
        4 => {
            let reps: Vec<_> = model
                .table::<Representation>()
                .iter()
                .filter(|(_, r)| {
                    r.functions.iter().any(|f| {
                        model
                            .table::<Function>()
                            .get(f)
                            .is_some_and(|f| matches!(f.kind, FunctionKind::Ip(_)))
                    })
                })
                .map(|(_, r)| Arc::clone(r))
                .collect();
            let pages: Vec<_> = model.table::<Page>().iter().map(|(_, p)| Arc::clone(p)).collect();
            let r = pick(&reps, a)?;
            let others: Vec<_> = pages.iter().filter(|p| p.id != r.page).cloned().collect();
            let p = pick(&others, b)?;
            let mut after = (*r).clone();
            after.page = p.id;
            Some(vec![Op::update(AnyRow::Representation(r), AnyRow::of(after))])
        }
        _ => {
            let conns: Vec<_> = model
                .table::<Connection>()
                .iter()
                .filter(|(_, c)| c.page.is_some())
                .map(|(_, c)| Arc::clone(c))
                .collect();
            let c = pick(&conns, a)?;
            let mut after = (*c).clone();
            after.page = None;
            Some(vec![Op::update(AnyRow::Connection(c), AnyRow::of(after))])
        }
    }
}

/// The disk against a from-scratch rendering of `model`.
pub fn compare(vfs: &MemVfs, store: &Store, model: &Model, what: &str) -> Result<(), String> {
    let mut disk = project_files(vfs, &root());
    disk.remove("manifest.json");
    let full: Files = store
        .render_all(model)
        .map_err(|e| format!("{what}: render_all: {e}"))?
        .into_iter()
        .map(|(p, b)| (p.as_str().to_owned(), b))
        .collect();
    if disk == full {
        return Ok(());
    }
    let only_disk: Vec<_> = disk.keys().filter(|k| !full.contains_key(*k)).collect();
    let only_full: Vec<_> = full.keys().filter(|k| !disk.contains_key(*k)).collect();
    let differ: Vec<_> = disk
        .iter()
        .filter(|(k, v)| full.get(*k).is_some_and(|w| w != *v))
        .map(|(k, _)| k)
        .collect();
    Err(format!(
        "{what}: disk differs from a full rendering; only on disk {only_disk:?}, only rendered {only_full:?}, differing {differ:?}"
    ))
}

/// Saves `steps` of edits, each from its own keys. After every step the disk is a full rendering and a second save
/// writes nothing; after the last a read-only open gives the live model without a finding.
pub fn steps_save_as_a_full_save(
    vfs: &Arc<MemVfs>,
    mut store: Store,
    mut model: Model,
    steps: &[Vec<Edit>],
    mut ops_of: impl FnMut(&Model, Edit, usize) -> Option<Vec<Op>>,
) -> Result<(), String> {
    for (si, step) in steps.iter().enumerate() {
        let mut keys: BTreeSet<AnyKey> = BTreeSet::new();
        for &edit in step {
            let Some(ops) = ops_of(&model, edit, si) else {
                continue;
            };
            let mut k = BTreeSet::new();
            // An edit the invariants refuse is skipped.
            if let Ok(next) = apply(&model, &ops, &mut k) {
                model = next;
                keys.extend(k);
            }
        }
        store
            .save(&model, Changes::Keys(&keys))
            .map_err(|e| format!("step {si}: save: {e}"))?;
        compare(vfs, &store, &model, &format!("step {si}"))?;
        let again = store
            .save(&model, Changes::Keys(&BTreeSet::new()))
            .map_err(|e| format!("step {si}: empty save: {e}"))?;
        if !again.written.is_empty() || !again.removed.is_empty() || again.manifest_written {
            return Err(format!("step {si}: an empty save wrote {again:?}"));
        }
    }
    // Once per case: a full open of the fixture dominates the run time in debug builds.
    let mut o = options(vfs, 9);
    o.mode = OpenMode::ReadOnly;
    let opened = Store::open(&root(), o).map_err(|e| format!("read-only open: {e}"))?;
    if !opened.report.findings.is_empty() {
        return Err(format!("findings on reopen: {:?}", opened.report.findings));
    }
    if !opened.model.content_eq(&model) {
        return Err("the reopened model differs from the live one".to_owned());
    }
    Ok(())
}

/// Runs `run` over random steps of up to `per_step` edits of `kinds` kinds, `cases` times. A runner of its own rather
/// than `proptest!`, whose PROPTEST_CASES has no ceiling: at most 2,000 cases whatever PROPTEST_CASES asks, so that
/// the deep nightly's 20,000 stay within its proptest step's 600 s bound per test.
pub fn for_random_steps(
    file: &'static str,
    cases: u32,
    kinds: u8,
    per_step: usize,
    steps: usize,
    run: impl Fn(&[Vec<Edit>]) -> Result<(), String>,
) {
    let mut config = proptest::test_runner::contextualize_config(ProptestConfig {
        cases,
        source_file: Some(file),
        ..ProptestConfig::default()
    });
    config.cases = config.cases.min(2_000);
    let edit = (0..kinds, any::<u32>(), any::<u32>());
    let steps = prop::collection::vec(prop::collection::vec(edit, 1..=per_step), 1..=steps);
    proptest::test_runner::TestRunner::new(config)
        .run(&steps, |steps| run(&steps).map_err(TestCaseError::fail))
        .unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn incremental_save_equals_full_save() {
    for_random_steps(file!(), 16, 6, 3, 5, |steps| {
        let (vfs, root) = mem_project(DirSync::Explicit);
        let opened = Store::open(&root, options(&vfs, 1)).map_err(|e| format!("open: {e}"))?;
        if !opened.report.findings.is_empty() {
            return Err(format!(
                "the fixture opens with findings: {:?}",
                opened.report.findings
            ));
        }
        let mut fresh = 0;
        steps_save_as_a_full_save(&vfs, opened.store, opened.model, steps, |model, edit, si| {
            ops_of(model, edit, &mut fresh, si)
        })
    });
}

#[test]
fn every_edit_kind_applies_on_the_fixture() {
    // Guards the property test against edit kinds that silently never apply: over a grid of random numbers
    // every kind must apply at least a few times. A kind stops at the third apply.
    let (vfs, root) = mem_project(DirSync::Explicit);
    let opened = Store::open(&root, options(&vfs, 1)).expect("opens");
    for kind in 0..6u8 {
        let (mut some, mut applied, mut first_err) = (0, 0, None);
        'grid: for a in 0..30u32 {
            for b in 0..5u32 {
                if applied >= 3 {
                    break 'grid;
                }
                let mut fresh = 0;
                let Some(ops) = ops_of(&opened.model, (kind, a, b), &mut fresh, 0) else {
                    continue;
                };
                some += 1;
                match apply(&opened.model, &ops, &mut BTreeSet::new()) {
                    Ok(_) => applied += 1,
                    Err(e) => first_err = first_err.or(Some(e.to_string())),
                }
            }
        }
        println!("edit kind {kind}: {some} candidates, {applied} apply; first refusal {first_err:?}");
        assert!(
            applied >= 3,
            "edit kind {kind} applies only {applied} times of {some}"
        );
    }
}

#[test]
fn full_save_of_the_fixture_writes_nothing() {
    let (vfs, root) = mem_project(DirSync::Explicit);
    let mut o = Store::open(&root, options(&vfs, 1)).expect("opens");
    let r = o.store.save(&o.model, Changes::All).expect("saves");
    assert!(r.written.is_empty(), "{r:?}");
    assert!(r.removed.is_empty(), "{r:?}");
    assert!(!r.manifest_written);
    assert_eq!(project_files(&vfs, &root), common::fixture());
}

/// The release fixture saved again writes nothing either: no file changes by a byte, the manifest's `format` and
/// `min_reader` included (a save stamps the format it writes, ADR-0011 amendment 9, and the fixture holds it).
#[test]
fn full_save_of_the_release_fixture_writes_nothing() {
    let files = common::tree(std::path::Path::new(ew_testdir::RELEASE_MIN));
    let (vfs, root) = common::mem_project_of(DirSync::Explicit, files.clone());
    let mut o = Store::open(&root, options(&vfs, 1)).expect("opens");
    let r = o.store.save(&o.model, Changes::All).expect("saves");
    assert!(
        r.written.is_empty() && r.removed.is_empty() && !r.manifest_written,
        "{r:?}"
    );
    assert_eq!(project_files(&vfs, &root), files);
}
