// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Pages navigator's tree (section view): the sections in page order and their pages.
//!
//! Not here: the table types and the dispatch by kind (`navigators.rs`); the other providers (their own files beside
//! this one).

use std::collections::BTreeMap;

use ew_derive::{PageOrder, PageRef};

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
        // The frames' names, numbered as the Form row's choices are (doc 09 §3.8).
        let frames = super::libraries::frame_forms(&q);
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
            // The frame by the name Properties' Form row gives it, never its key.
            let frame = ew_derive::page_frame_form(&q, &entry.page)
                .and_then(|id| frames.iter().find(|(f, _)| *f == id.as_uuid()))
                .map_or_else(|| plain(""), |(_, name)| name.clone());
            let cells = vec![
                plain(row.folio.clone()),
                plain(row.title.clone()),
                plain(crate::output::navigation::page_kind_name(&row.kind)),
                frame,
                yes_no(&q, row.generated),
                plain(row.changed_in.clone().unwrap_or_default()),
            ];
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
