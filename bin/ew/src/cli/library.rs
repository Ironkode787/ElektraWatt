// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `ew lib`: the libraries and their index.

use super::*;
use ew_api::import::Said;

/// The end of a library import's summary line: what the write did, or that there was nothing to write.
pub(super) fn written_line(write: Option<&ew_api::library::WriteReport>) -> String {
    write.map_or_else(
        || "nothing to write".to_owned(),
        |w| {
            format!(
                "written: {} added, {} updated, {} unchanged (generation {})",
                w.added.len(),
                w.updated.len(),
                w.unchanged.len(),
                w.generation
            )
        },
    )
}

// `EW_CONTENT_DIR` only names the directory of the starter content, as `--content` does.
pub(super) fn content_dir(env: &Env) -> Option<PathBuf> {
    env.var("EW_CONTENT_DIR").map(PathBuf::from)
}

/// The refusal when the OS gives no user data and cache directories for the library tiers.
pub(super) const NO_USER_DIRECTORIES: &str =
    "no data and cache directories (set EW_DATA_DIR and EW_CACHE_DIR)";

/// The note after a write a stale library lock refused.
pub(super) const TAKE_OVER_NOTE: &str = "note: pass `--take-over` to take the stale lock over";

/// The refusal of a library key or ID that names no library of the tiers.
pub(super) fn no_library(library: &str) -> String {
    format!("no library `{library}` (see `ew lib list`)")
}

/// Opens the tiers of `ew lib` (exit code 2 on failure).
pub(super) fn open_libraries(company: &[PathBuf], io: &mut Io<'_>) -> Result<ew_api::library::Registry, i32> {
    let system: Vec<PathBuf> = content_dir(io.env)
        .map(|d| d.join("libraries"))
        .into_iter()
        .collect();
    let Some(tiers) = io.env.tiers(system, company.to_vec()) else {
        io.error(NO_USER_DIRECTORIES);
        return Err(2);
    };
    ew_api::library::Registry::open(&tiers).map_err(|e| {
        io.error(format_args!("the libraries cannot be opened: {e}"));
        2
    })
}

pub(super) fn index_state(s: &ew_api::library::IndexState) -> String {
    match s {
        ew_api::library::IndexState::Fresh => "fresh".to_owned(),
        ew_api::library::IndexState::Rebuilt => "rebuilt".to_owned(),
        ew_api::library::IndexState::Failed(m) => format!("failed: {m}"),
    }
}

impl Leaf for LibListCli {
    const EXITS: &'static [Exit] = &[OK, USAGE_ETC];
    const RESULT: Option<&'static str> = Some(results::LibListResult::SCHEMA);
}

impl Leaf for SearchCli {
    const EXITS: &'static [Exit] = &[OK, USAGE_ETC];
    const RESULT: Option<&'static str> = Some(results::LibSearchResult::SCHEMA);
}

impl Leaf for IndexCli {
    const EXITS: &'static [Exit] = &[OK, USAGE_ETC];
    const RESULT: Option<&'static str> = Some(results::LibIndexResult::SCHEMA);
}

impl Leaf for CreateCli {
    const EXITS: &'static [Exit] = &[OK, USAGE_ETC];
    const RESULT: Option<&'static str> = Some(results::LibCreateResult::SCHEMA);
}

impl Leaf for LibImportPartsCli {
    const EXITS: &'static [Exit] = &[OK, USAGE_ETC];
    const RESULT: Option<&'static str> = Some(results::LibImportPartsResult::SCHEMA);
}

impl Leaf for LibImportQetCli {
    const EXITS: &'static [Exit] = &[
        exit(0, "converted and written, files that cannot be converted listed"),
        USAGE_ETC,
    ];
    const RESULT: Option<&'static str> = Some(results::LibImportQetElementsResult::SCHEMA);
}

pub(super) fn run_lib(a: &LibCli, io: &mut Io<'_>) -> i32 {
    use ew_api::library::{ItemQuery, PartQuery};
    let mut reg = match open_libraries(&a.company, io) {
        Ok(r) => r,
        Err(code) => return code,
    };
    let libs = reg.libraries();
    let keys: std::collections::BTreeMap<String, String> =
        libs.iter().map(|l| (l.id.to_string(), l.key.clone())).collect();
    let key_of = |id: &dyn std::fmt::Display| {
        let id = id.to_string();
        keys.get(&id).cloned().unwrap_or(id)
    };
    match &a.action {
        LibSub::List(LibListCli {}) => {
            if a.json {
                let libraries = libs
                    .iter()
                    .map(|l| results::LibraryRow {
                        id: l.id.to_string(),
                        key: l.key.clone(),
                        name: l.name.clone(),
                        tier: l.tier.name().to_owned(),
                        version: l.version.clone(),
                        licence: l.licence.clone(),
                        writable: l.writable,
                        generation: l.generation,
                        index: index_state(&l.index),
                        path: l.path.as_ref().map(|p| p.display().to_string()),
                        // An address profile that does not render is left out of the profiles at hand.
                        findings: l
                            .findings
                            .iter()
                            .cloned()
                            .chain(
                                ew_api::unreadable_profiles(&reg, l.id)
                                    .iter()
                                    .map(ew_api::Text::english),
                            )
                            .collect(),
                    })
                    .collect();
                out!(
                    io,
                    "{}",
                    results::to_text(&results::LibListResult {
                        schema: results::LibListResult::SCHEMA.to_owned(),
                        libraries,
                    })
                );
            } else {
                for l in &libs {
                    let path = l
                        .path
                        .as_ref()
                        .map_or_else(|| "(compiled in)".to_owned(), |p| p.display().to_string());
                    outln!(
                        io,
                        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{path}",
                        l.tier.name(),
                        l.key,
                        l.version,
                        l.name,
                        l.id,
                        if l.writable { "rw" } else { "ro" },
                        index_state(&l.index)
                    );
                    for f in l.findings.iter().cloned().chain(
                        ew_api::unreadable_profiles(&reg, l.id)
                            .iter()
                            .map(ew_api::Text::english),
                    ) {
                        outln!(io, "  {f}");
                    }
                }
            }
            for f in reg.findings() {
                io.warning(f);
            }
            0
        }
        LibSub::Search(SearchCli {
            text,
            kind: kinds,
            all,
            limit,
        }) => {
            let kinds: Vec<_> = kinds
                .iter()
                .filter_map(|k| ew_api::library::item_kind(k))
                .collect();
            let parts = kinds.is_empty() || kinds.iter().any(|k| k.name() == "part");
            let others: Vec<_> = kinds.into_iter().filter(|k| k.name() != "part").collect();
            let mut rows = Vec::new();
            if parts {
                let q = PartQuery {
                    text: text.clone(),
                    include_inactive: *all,
                    limit: *limit,
                    ..PartQuery::default()
                };
                let hits = match reg.try_search(&q) {
                    Ok(h) => h,
                    Err(e) => {
                        io.error(e);
                        return 2;
                    }
                };
                for h in hits {
                    // The description in every language, joined by " / ", as the result names it.
                    let description = h.description.as_neutral().map_or_else(
                        || {
                            let texts: Vec<&str> = h
                                .description
                                .languages()
                                .filter_map(|l| h.description.get(l))
                                .collect();
                            texts.join(" / ")
                        },
                        str::to_owned,
                    );
                    rows.push((
                        results::LibHit::Part(results::PartHitRow {
                            kind: "part".to_owned(),
                            library: h.library.to_string(),
                            library_key: key_of(&h.library),
                            item: h.item.to_string(),
                            version: h.version.clone(),
                            tier: h.tier.name().to_owned(),
                            part_number: h.part_number.clone(),
                            manufacturer: h.manufacturer.clone(),
                            description: description.clone(),
                            part_kind: json_text(serde_json::to_value(&h.kind)),
                            status: serde_json::to_value(&h.status).unwrap_or_default(),
                            rank_tier: h.rank_tier,
                        }),
                        format!(
                            "part\t{}\t{}\t{}\t{}\t{}/{}@{}",
                            h.part_number,
                            h.manufacturer,
                            description,
                            json_text(serde_json::to_value(&h.status)),
                            key_of(&h.library),
                            h.item,
                            h.version
                        ),
                    ));
                }
            }
            if !others.is_empty() {
                let q = ItemQuery {
                    text: text.clone(),
                    kinds: others,
                    include_inactive: *all,
                    limit: *limit,
                    ..ItemQuery::default()
                };
                for h in reg.search_items(&q) {
                    rows.push((
                        results::LibHit::Item(results::ItemHitRow {
                            kind: h.kind.name().to_owned(),
                            library: h.library.to_string(),
                            library_key: key_of(&h.library),
                            item: h.item.to_string(),
                            version: h.version.clone(),
                            tier: h.tier.name().to_owned(),
                            key: h.key.clone(),
                            name: h.name.clone(),
                            status: serde_json::to_value(&h.status).unwrap_or_default(),
                            rank_tier: h.rank_tier,
                        }),
                        format!(
                            "{}\t{}\t{}\t{}\t{}/{}@{}",
                            h.kind.name(),
                            h.key,
                            h.name,
                            json_text(serde_json::to_value(&h.status)),
                            key_of(&h.library),
                            h.item,
                            h.version
                        ),
                    ));
                }
            }
            if a.json {
                out!(
                    io,
                    "{}",
                    results::to_text(&results::LibSearchResult {
                        schema: results::LibSearchResult::SCHEMA.to_owned(),
                        hits: rows.into_iter().map(|(j, _)| j).collect(),
                    })
                );
            } else {
                if rows.is_empty() {
                    errln!(io, "nothing found");
                }
                for (_, line) in rows {
                    outln!(io, "{line}");
                }
            }
            0
        }
        // `--rebuild` is required, so it is always set: the old parser refused `lib index` without it.
        LibSub::Index(IndexCli { rebuild: _required }) => {
            if let Err(e) = reg.rebuild_index() {
                io.error(format_args!("the index cannot be rebuilt: {e}"));
                return 2;
            }
            match reg.index_counts() {
                Ok((parts, items)) => {
                    if a.json {
                        out!(
                            io,
                            "{}",
                            results::to_text(&results::LibIndexResult {
                                schema: results::LibIndexResult::SCHEMA.to_owned(),
                                parts,
                                items,
                            })
                        );
                    } else {
                        outln!(io, "index rebuilt: {parts} parts, {items} other items");
                    }
                    0
                }
                Err(e) => {
                    io.error(e);
                    2
                }
            }
        }
        LibSub::Create(CreateCli {
            dir,
            key,
            name,
            licence,
        }) => match reg.create(dir, key, name, licence) {
            Ok(id) => {
                let listed = reg.libraries().iter().any(|l| l.id == id);
                if a.json {
                    out!(
                        io,
                        "{}",
                        results::to_text(&results::LibCreateResult {
                            schema: results::LibCreateResult::SCHEMA.to_owned(),
                            key: key.clone(),
                            id: id.to_string(),
                            dir: dir.display().to_string(),
                            listed,
                        })
                    );
                } else {
                    outln!(io, "created {key} ({id}) in {}", dir.display());
                }
                if !listed {
                    errln!(
                        io,
                        "note: {} lies in no library tier; pass it as `--company` to use it",
                        dir.display()
                    );
                }
                0
            }
            Err(e) => {
                io.error(e);
                2
            }
        },
        LibSub::Import(LibImportCli::QetElements(LibImportQetCli {
            library,
            dir,
            take_over,
        })) => {
            let Some((id, key)) = libs
                .iter()
                .find(|l| l.key == *library || l.id.to_string() == *library)
                .map(|l| (l.id, l.key.clone()))
            else {
                io.error(no_library(library));
                return 2;
            };
            let collection = match ew_api::qet_collection::read_collection(dir) {
                Ok(c) => c,
                Err(e) => {
                    io.error(e.said_by_default());
                    return 2;
                }
            };
            match ew_api::qet_collection::import_into_library(&mut reg, id, &collection, *take_over) {
                Ok((done, write)) => {
                    if a.json {
                        out!(
                            io,
                            "{}",
                            results::to_text(&results::LibImportQetElementsResult {
                                schema: results::LibImportQetElementsResult::SCHEMA.to_owned(),
                                library: key.clone(),
                                symbols: done.symbols,
                                not_converted: done.refused.len(),
                                report: report_rows(&done.report),
                                written: write.as_ref().map(|w| results::LibWrite {
                                    added: w.added.len(),
                                    updated: w.updated.len(),
                                    unchanged: w.unchanged.len(),
                                    generation: w.generation,
                                }),
                            })
                        );
                        return 0;
                    }
                    print_catalog_rows(&done.report, io);
                    let written = written_line(write.as_ref());
                    outln!(
                        io,
                        "converted {} elements into {key}, {} files not converted; {written}",
                        done.symbols,
                        done.refused.len()
                    );
                    if let Some(w) = write.as_ref().and_then(index_warning) {
                        errln!(io, "{w}");
                    }
                    0
                }
                Err(e) => {
                    io.error(e.said_by_default());
                    2
                }
            }
        }
        LibSub::Import(LibImportCli::Parts(LibImportPartsCli {
            library,
            file,
            map,
            as_of,
            bump,
            take_over,
        })) => {
            let Some(target) = libs
                .iter()
                .find(|l| l.key == *library || l.id.to_string() == *library)
                .map(|l| (l.id, l.key.clone()))
            else {
                io.error(no_library(library));
                return 2;
            };
            let (map, input) = match read_map_and_table(map, file, io) {
                Ok(r) => r,
                Err(code) => return code,
            };
            match ew_api::catalog::import_into_library(
                &mut reg,
                target.0,
                &input,
                &map,
                Some(*as_of),
                *bump,
                *take_over,
            ) {
                Ok(done) => {
                    if a.json {
                        out!(
                            io,
                            "{}",
                            results::to_text(&results::LibImportPartsResult {
                                schema: results::LibImportPartsResult::SCHEMA.to_owned(),
                                library: target.1.clone(),
                                source: input.name().to_string(),
                                rows: row_counts(&done.import, false),
                                report: report_rows(&done.import.report),
                                written: done.write.as_ref().map(|w| results::LibWrite {
                                    added: w.added.len(),
                                    updated: w.updated.len(),
                                    unchanged: w.unchanged.len(),
                                    generation: w.generation,
                                }),
                            })
                        );
                        if let Some(w) = done.write.as_ref().and_then(index_warning) {
                            errln!(io, "{w}");
                        }
                        return 0;
                    }
                    print_catalog_rows(&done.import.report, io);
                    super::print_laid(&done.import, io);
                    let written = written_line(done.write.as_ref());
                    outln!(
                        io,
                        "imported {} into {}: {}; {written}",
                        input.name(),
                        target.1,
                        counts_text(&done.import, false)
                    );
                    if let Some(w) = done.write.as_ref().and_then(index_warning) {
                        errln!(io, "{w}");
                    }
                    0
                }
                Err(e) => {
                    io.error(e.said_by_default());
                    if matches!(
                        e,
                        ew_api::catalog::CatalogError::Library(ew_api::library::LibraryError::Stale { .. })
                    ) {
                        errln!(io, "{TAKE_OVER_NOTE}");
                    }
                    2
                }
            }
        }
    }
}

/// The warning for a library write whose search index failed to take the committed write: the write
/// stands, and the index is brought up to date on the next open or write.
pub(super) fn index_warning(w: &ew_api::library::WriteReport) -> Option<String> {
    w.index_error.as_deref().map(|e| {
        warning_line(format_args!(
            "the library's search index was not updated ({e}); it is rebuilt on the next open or write"
        ))
    })
}
