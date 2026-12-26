// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Pages navigator's tree (section view): the sections in page order and their pages.
//!
//! Not here: the table types and the dispatch by kind (`navigators.rs`); the other providers (their own files beside
//! this one).

use std::collections::BTreeMap;

use ew_derive::{PageOrder, PageRef, Q};
use ew_ids::Uuid;
use ew_schema::PageType;

use super::{Builder, NavOpen, NavRole};
use super::{plain, yes_no};
use crate::Session;
use crate::output::PageRow;

impl Session {
    /// The Pages tree as built (section view): section nodes (front matter first, as the page order
    /// meets them), the pages under them.
    pub(super) fn pages_table(&self, b: &mut Builder) {
        let q = self.query();
        let order = q.get::<PageOrder>(());
        let rows: Vec<PageRow> = self.page_rows();
        let mut sections: BTreeMap<String, u32> = BTreeMap::new();
        for (row, (entry, _)) in rows.iter().zip(order.shown_entries()) {
            let (skey, slabel) = match &row.section {
                None => ("s:front".to_owned(), text!("nav-front-matter")),
                Some((n, title)) => (
                    format!("s:{n}"),
                    text!("nav-section", n.to_string(), title.as_str()),
                ),
            };
            let parent = match sections.get(&skey) {
                Some(p) => *p,
                None => {
                    let p = b.push(
                        None,
                        NavRole::Section,
                        &skey,
                        slabel,
                        Vec::new(),
                        Vec::new(),
                        Vec::new(),
                        None,
                        vec![("kind".to_owned(), "section".to_owned())],
                    );
                    sections.insert(skey, p);
                    p
                }
            };
            let mut badges = Vec::new();
            if row.generated {
                badges.push("generated".to_owned());
            }
            if !row.printed {
                badges.push("not printed".to_owned());
            }
            if row.qet_grid {
                badges.push("QET grid".to_owned());
            }
            let mut cells = row.cells.clone();
            // The command line and the table read back take the type's stored word.
            if b.export {
                cells[KIND] = plain(crate::output::navigation::page_kind_name(&row.kind));
            }
            let records = match entry.page {
                PageRef::Drawn(p) => vec![p.as_uuid()],
                _ => Vec::new(),
            };
            let at = b.push(
                Some(parent),
                NavRole::Page,
                &format!("p:{}", row.id),
                plain(row.folio.clone()),
                badges,
                records,
                Vec::new(),
                Some(cells),
                vec![
                    ("page".to_owned(), row.folio.to_lowercase()),
                    ("kind".to_owned(), "page".to_owned()),
                ],
            );
            b.nodes[at as usize].open = Some(NavOpen {
                page: row.id,
                select: Vec::new(),
                pin: None,
            });
        }
    }
}

/// The column of the page's type among [`cells`].
const KIND: usize = 2;

/// The cells of page `entry`, the row `row` of the page list, as the Pages table shows them and the filter of the list
/// reads them: folio, title, type, frame, generated and changed in, in words; `frames` are the project's frames by name
/// (doc 09 §3.8).
pub(crate) fn cells(
    q: &Q,
    frames: &[(Uuid, crate::Text)],
    entry: PageRef,
    row: &PageRow,
) -> Vec<crate::Text> {
    // The frame by the name Properties' Form row gives it, never its key.
    let frame = ew_derive::page_frame_form(q, &entry)
        .and_then(|id| frames.iter().find(|(f, _)| *f == id.as_uuid()))
        .map_or_else(|| plain(""), |(_, name)| name.clone());
    vec![
        plain(row.folio.clone()),
        plain(row.title.clone()),
        kind_words(&row.kind),
        frame,
        yes_no(q, row.generated),
        plain(row.changed_in.clone().unwrap_or_default()),
    ]
}

/// A page's type in words; a type of a newer format by its own word.
fn kind_words(kind: &PageType) -> crate::Text {
    match kind {
        PageType::TitlePage => text!("choice-title-page"),
        PageType::TableOfContents => text!("choice-table-of-contents"),
        PageType::SectionDivider => text!("choice-section-divider"),
        PageType::Graphic => text!("choice-graphic"),
        PageType::SingleLine => text!("choice-single-line"),
        PageType::MultiLine => text!("choice-multi-line"),
        PageType::Overview => text!("choice-overview"),
        PageType::BusTopology => text!("choice-bus-topology"),
        PageType::Fluid => text!("choice-fluid"),
        PageType::AssemblyOverview => text!("choice-assembly-overview"),
        PageType::PanelLayout => text!("choice-panel-layout"),
        PageType::ModelView => text!("choice-model-view"),
        PageType::ExternalDocument => text!("choice-external-document"),
        PageType::Report => text!("choice-report"),
        PageType::Unknown(_) => plain(crate::output::navigation::page_kind_name(kind)),
    }
}
