// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a session installs on its queries ([`Provider`]): the report engine, and the page digests of a release as this
//! version of the program prints it (doc 15 §5.6, "Another version of the program"), so that a page whose texts an
//! older version placed otherwise is not called changed.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use ew_derive::{GeneratedPage, Q, ReleaseDigests, ReportPagesProvider, TocRow};
use ew_export::Parallelism;
use ew_ids::Id;
use ew_reports::ReportEngine;
use ew_schema::{ReportBlock, Revision};

use super::revisions::page_digests;
use crate::Session;

/// The provider of a session's queries.
#[derive(Default)]
pub(crate) struct Provider {
    /// The project's directory, once the session has one: its releases' archives lie beside it.
    pub(crate) project: Arc<OnceLock<PathBuf>>,
    /// The digests made so far; `None` for a release whose archive is not found or does not open.
    made: Mutex<BTreeMap<Id<Revision>, Option<ReleaseDigests>>>,
}

impl ReportPagesProvider for Provider {
    fn pages(&self, q: &Q, block: Id<ReportBlock>, toc_pages: u32) -> Vec<GeneratedPage> {
        ReportEngine.pages(q, block, toc_pages)
    }

    fn toc_pages(&self, q: &Q, block: Id<ReportBlock>, rows: &[TocRow]) -> Vec<Range<u32>> {
        ReportEngine.toc_pages(q, block, rows)
    }

    fn release_digests(&self, release: &Revision) -> Option<ReleaseDigests> {
        let project = self.project.get()?;
        let mut made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
        (made.entry(release.id))
            .or_insert_with(|| {
                let path = crate::rework::archive_beside(project, release).ok()?;
                let archived = Session::open_archive(&path, env!("CARGO_PKG_VERSION")).ok()?;
                Some(Arc::new(page_digests(
                    &archived.session.query(),
                    Parallelism::Serial,
                )))
            })
            .clone()
    }
}
