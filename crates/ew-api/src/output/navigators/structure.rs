// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Project structure navigator: aspect roots (`Functions (=)`, `Locations (+)`, and optional secondary
//! aspects), `order`-sorted `StructureNode` hierarchies with descriptions and counts, nested `LayoutSpace`,
//! `Section`, and `Page` attachments (`table_row: false`), and per-aspect `Unassigned` buckets.

use std::collections::BTreeMap;

use ew_derive::{
    DevicesByStructure, DrawnPageOrder, PageRef, PageStructure, Q, SlotSource, print_language, text_in,
};
use ew_ids::Id;
use ew_mltext::natural_key;
use ew_rds::Aspect;
use ew_schema::{LayoutSpace, Open, Page, Section, Slot, StructureNode};

use super::{Builder, NavOpen, NavRole, group, plain, report_cells, row_entity, tokens};
use crate::Text;

const PRIMARY_ASPECTS: [Aspect; 2] = [Aspect::Function, Aspect::Location];
const SECONDARY_ASPECTS: [Aspect; 5] = [
    Aspect::FunctionalAssignment,
    Aspect::InstallationSite,
    Aspect::DocumentKind,
    Aspect::UserDefined,
    Aspect::Type,
];

fn aspect_heading(aspect: Option<Aspect>) -> (NavRole, &'static str, Text, &'static str) {
    match aspect {
        Some(Aspect::Function) => (
            NavRole::Function,
            "function",
            text!("nav-structure-aspect-function"),
            "=",
        ),
        Some(Aspect::Location) => (
            NavRole::Location,
            "location",
            text!("nav-structure-aspect-location"),
            "+",
        ),
        Some(Aspect::FunctionalAssignment) => (
            NavRole::StructureNode,
            "functional_assignment",
            text!("nav-structure-aspect-functional-assignment"),
            "==",
        ),
        Some(Aspect::InstallationSite) => (
            NavRole::StructureNode,
            "installation_site",
            text!("nav-structure-aspect-installation-site"),
            "++",
        ),
        Some(Aspect::DocumentKind) => (
            NavRole::StructureNode,
            "document_kind",
            text!("nav-structure-aspect-document-kind"),
            "&",
        ),
        Some(Aspect::UserDefined) => (
            NavRole::StructureNode,
            "user_defined",
            text!("nav-structure-aspect-user-defined"),
            "#",
        ),
        Some(Aspect::Type) => (
            NavRole::StructureNode,
            "type",
            text!("nav-structure-aspect-type"),
            "%",
        ),
        Some(Aspect::Product) | None => (
            NavRole::StructureNode,
            "unknown",
            text!("nav-structure-aspect-unknown"),
            "?",
        ),
    }
}

type ChildrenByParent = BTreeMap<(Option<Aspect>, Option<Id<StructureNode>>), Vec<Id<StructureNode>>>;

struct Cx<'a> {
    q: &'a Q,
    lang: Option<ew_mltext::LangTag>,
    node_cells: BTreeMap<Id<StructureNode>, Vec<Text>>,
    nodes_by_aspect: BTreeMap<Option<Aspect>, Vec<Id<StructureNode>>>,
    children_by_parent: ChildrenByParent,
    by_device: std::sync::Arc<BTreeMap<Id<StructureNode>, Vec<Id<ew_schema::Device>>>>,
    resolved_pages_by_node: BTreeMap<Id<StructureNode>, usize>,
    layout_by_loc: BTreeMap<Id<StructureNode>, Id<LayoutSpace>>,
    sections: Vec<std::sync::Arc<Section>>,
    ordered_pages: Vec<std::sync::Arc<Page>>,
    page_structures: BTreeMap<Id<Page>, std::sync::Arc<ew_derive::ResolvedStructure>>,
}

impl Cx<'_> {
    fn node_aspect(&self, id: Id<StructureNode>) -> Option<Aspect> {
        match self.q.structure_nodes().get(id).map(|n| &n.aspect) {
            Some(Open::Known(a)) => Some(*a),
            _ => None,
        }
    }

    fn section_title(&self, s: &Section) -> String {
        text_in(&s.title, self.lang.as_ref()).to_owned()
    }

    fn page_label(&self, p: &Page) -> Text {
        let folio = ew_derive::folio_label(p);
        let title = text_in(&p.title, self.lang.as_ref());
        if title.trim().is_empty() {
            plain(folio)
        } else {
            plain(format!("{folio}  {title}"))
        }
    }

    fn push_page(&self, b: &mut Builder, parent: u32, page: &Page, aspect_word: &str, badges: Vec<String>) {
        let idx = b.push(
            Some(parent),
            NavRole::Page,
            &format!("page:{}", page.id.as_uuid()),
            self.page_label(page),
            badges,
            vec![page.id.as_uuid()],
            Vec::new(),
            None,
            vec![
                ("kind".to_owned(), "page".to_owned()),
                ("aspect".to_owned(), aspect_word.to_owned()),
            ],
        );
        let n = &mut b.nodes[idx as usize];
        n.kinds = vec!["page".to_owned()];
        n.open = Some(NavOpen {
            page: page.id.as_uuid(),
            select: Vec::new(),
            pin: None,
        });
    }

    fn push_section(&self, b: &mut Builder, parent: u32, sec: &Section, aspect_word: &str) -> u32 {
        let idx = b.push(
            Some(parent),
            NavRole::Section,
            &format!("section:{}", sec.id.as_uuid()),
            text!("nav-section", sec.number.to_string(), self.section_title(sec)),
            Vec::new(),
            vec![sec.id.as_uuid()],
            Vec::new(),
            None,
            vec![
                ("kind".to_owned(), "section".to_owned()),
                ("aspect".to_owned(), aspect_word.to_owned()),
            ],
        );
        b.nodes[idx as usize].kinds = vec!["section".to_owned()];
        idx
    }

    fn push_node_tree(
        &self,
        b: &mut Builder,
        parent_row: u32,
        aspect: Option<Aspect>,
        aspect_word: &str,
        id: Id<StructureNode>,
    ) {
        let Some(node) = self.q.structure_nodes().get(id) else {
            return;
        };
        let Some(texts) = self.node_cells.get(&id) else {
            return;
        };
        let designation = texts.first().map(ToString::to_string).unwrap_or_default();
        let desc = text_in(&node.description, self.lang.as_ref());
        let label = if desc.trim().is_empty() {
            plain(designation.clone())
        } else {
            plain(format!("{designation}  {desc}"))
        };

        let attached_sections: Vec<&std::sync::Arc<Section>> = aspect
            .map(|a| {
                self.sections
                    .iter()
                    .filter(|s| matches!(s.structure.slot(a), Some(Slot::Node(n)) if *n == id))
                    .collect()
            })
            .unwrap_or_default();

        let direct_pages: Vec<&std::sync::Arc<Page>> = aspect
            .map(|a| {
                self.ordered_pages
                    .iter()
                    .filter(|p| matches!(p.structure.slot(a), Some(Slot::Node(n)) if *n == id))
                    .collect()
            })
            .unwrap_or_default();

        let has_layout = aspect == Some(Aspect::Location) && self.layout_by_loc.contains_key(&id);
        let child_ids = self
            .children_by_parent
            .get(&(aspect, Some(id)))
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let dev_count = self.by_device.get(&id).map_or(0, Vec::len);
        let page_count = self.resolved_pages_by_node.get(&id).copied().unwrap_or(0);

        let meta = if attached_sections.is_empty()
            && page_count == 0
            && dev_count == 0
            && !has_layout
            && child_ids.is_empty()
        {
            Some(text!("nav-structure-empty"))
        } else {
            let mut parts = Vec::new();
            if has_layout {
                parts.push(text!("nav-structure-meta-layout"));
            }
            if !attached_sections.is_empty() {
                let n = attached_sections.len();
                parts.push(if n == 1 {
                    text!("nav-structure-meta-sections-one")
                } else {
                    text!("nav-structure-meta-sections", n.to_string())
                });
            }
            if page_count > 0 {
                parts.push(if page_count == 1 {
                    text!("nav-structure-meta-pages-one")
                } else {
                    text!("nav-structure-meta-pages", page_count.to_string())
                });
            }
            if dev_count > 0 {
                parts.push(if dev_count == 1 {
                    text!("nav-structure-meta-devices-one")
                } else {
                    text!("nav-structure-meta-devices", dev_count.to_string())
                });
            }
            if parts.is_empty() {
                None
            } else {
                Some(join_texts(&parts))
            }
        };

        let facets = vec![
            ("kind".to_owned(), "structure_node".to_owned()),
            ("aspect".to_owned(), aspect_word.to_owned()),
        ];
        let n = b.push(
            Some(parent_row),
            NavRole::StructureNode,
            &format!("structure_node:{}", id.as_uuid()),
            label,
            Vec::new(),
            vec![id.as_uuid()],
            Vec::new(),
            Some(texts.clone()),
            facets,
        );
        {
            let row = &mut b.nodes[n as usize];
            row.kinds = vec!["structure_node".to_owned()];
            row.meta = meta;
            row.tokens
                .extend(node.aliases.iter().flat_map(|a| tokens(a.as_str())));
            row.tokens.sort();
            row.tokens.dedup();
        }

        // 1. Sub-nodes recursively
        for child_id in child_ids {
            self.push_node_tree(b, n, aspect, aspect_word, *child_id);
        }

        // 2. Panel layout space on Location nodes
        if aspect == Some(Aspect::Location)
            && let Some(&space_id) = self.layout_by_loc.get(&id)
        {
            let space_name = ew_derive::layout::cabinet_name(self.q, space_id);
            let display_name = if space_name.is_empty() {
                designation.clone()
            } else {
                space_name
            };
            let layout_page = ew_derive::layout::cabinet_page(self.q, space_id);
            let idx = b.push(
                Some(n),
                NavRole::LayoutSpace,
                &format!("layout:{}", space_id.as_uuid()),
                text!("nav-structure-layout-row", display_name),
                Vec::new(),
                vec![space_id.as_uuid()],
                Vec::new(),
                None,
                vec![
                    ("kind".to_owned(), "layout_space".to_owned()),
                    ("aspect".to_owned(), aspect_word.to_owned()),
                ],
            );
            let row = &mut b.nodes[idx as usize];
            row.kinds = vec!["layout_space".to_owned()];
            row.open = layout_page.map(|p| NavOpen {
                page: p.as_uuid(),
                select: Vec::new(),
                pin: None,
            });
            if layout_page.is_none() {
                row.meta = Some(text!("nav-structure-no-layout-page"));
            }
        }

        // 3. Attached sections and their inheriting pages
        if let Some(a) = aspect {
            for sec in attached_sections {
                let sec_row = self.push_section(b, n, sec, aspect_word);
                for page in &self.ordered_pages {
                    if page.folio.section != Some(sec.id) {
                        continue;
                    }
                    let resolved = self.page_structures.get(&page.id).and_then(|s| s.slots.get(&a));
                    if matches!(resolved, Some(slot) if slot.node == id && slot.source == SlotSource::Section)
                    {
                        self.push_page(b, sec_row, page, aspect_word, vec!["inherited".to_owned()]);
                    }
                }
            }

            // 4. Directly attached / overriding pages
            for page in direct_pages {
                let section_node = page
                    .folio
                    .section
                    .and_then(|sid| self.q.sections().get(sid))
                    .and_then(|sec| match sec.structure.slot(a) {
                        Some(Slot::Node(sn)) => Some(sn),
                        _ => None,
                    });
                let badges = if section_node.is_some_and(|sn| *sn != id) {
                    vec!["override".to_owned()]
                } else {
                    Vec::new()
                };
                self.push_page(b, n, page, aspect_word, badges);
            }
        }
    }

    fn push_unassigned(
        &self,
        b: &mut Builder,
        aspect_root: u32,
        aspect: Aspect,
        aspect_word: &str,
        sign: &str,
    ) {
        let unassigned_sections: Vec<&std::sync::Arc<Section>> = self
            .sections
            .iter()
            .filter(|s| !matches!(s.structure.slot(aspect), Some(Slot::Node(_))))
            .collect();
        let unassigned_pages: Vec<&std::sync::Arc<Page>> = self
            .ordered_pages
            .iter()
            .filter(|p| {
                self.page_structures
                    .get(&p.id)
                    .and_then(|s| s.node(aspect))
                    .is_none()
            })
            .collect();
        if unassigned_sections.is_empty() && unassigned_pages.is_empty() {
            return;
        }
        let bucket = b.push(
            Some(aspect_root),
            NavRole::Section,
            &format!("unassigned:{aspect_word}"),
            text!("nav-structure-unassigned", sign),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            None,
            vec![
                ("kind".to_owned(), "unassigned".to_owned()),
                ("aspect".to_owned(), aspect_word.to_owned()),
            ],
        );
        for sec in unassigned_sections {
            self.push_section(b, bucket, sec, aspect_word);
        }
        for page in unassigned_pages {
            self.push_page(b, bucket, page, aspect_word, Vec::new());
        }
    }
}

fn join_texts(parts: &[Text]) -> Text {
    match parts {
        [] => plain(""),
        [one] => one.clone(),
        [a, b] => text!("nav-structure-meta-join-2", a.clone(), b.clone()),
        [a, b, c] => text!("nav-structure-meta-join-3", a.clone(), b.clone(), c.clone()),
        [a, b, c, d] => text!(
            "nav-structure-meta-join-4",
            a.clone(),
            b.clone(),
            c.clone(),
            d.clone()
        ),
        _ => plain(""),
    }
}

/// Project structure navigator: aspect roots, order-sorted `StructureNode`s with descriptions and counts,
/// nested `LayoutSpace`, `Section`, and `Page` attachments (`table_row: false`), and `Unassigned` buckets.
pub(super) fn structure_table(q: &Q, b: &mut Builder, show_all_aspects: bool) {
    let Some(set) = ew_reports::project_rows(q, &ew_schema::ReportKind::StructureOverview, None) else {
        return;
    };
    let by_device = q.get::<DevicesByStructure>(());
    let mut page_structures = BTreeMap::new();
    let mut resolved_pages_by_node: BTreeMap<Id<StructureNode>, usize> = BTreeMap::new();
    for p in q.pages().ids() {
        let ps = q.get::<PageStructure>(p);
        for s in ps.slots.values() {
            *resolved_pages_by_node.entry(s.node).or_default() += 1;
        }
        page_structures.insert(p, ps);
    }

    let mut node_cells = BTreeMap::new();
    for (i, r) in set.rows.iter().enumerate() {
        let Some(u) = row_entity(&r.id, 0) else { continue };
        let id: Id<StructureNode> = Id::from_uuid(u);
        if !q.structure_nodes().contains(id) {
            continue;
        }
        let mut cells = report_cells(q, &set, i, &["kind"]);
        let usage =
            by_device.get(&id).map_or(0, Vec::len) + resolved_pages_by_node.get(&id).copied().unwrap_or(0);
        cells.push(plain(usage.to_string()));
        node_cells.insert(id, cells);
    }

    let mut nodes_by_aspect: BTreeMap<Option<Aspect>, Vec<Id<StructureNode>>> = BTreeMap::new();
    let mut children_by_parent: ChildrenByParent = BTreeMap::new();
    for (id, node) in q.structure_nodes().iter() {
        let aspect = match &node.aspect {
            Open::Known(a) => Some(*a),
            Open::Unknown(_) => None,
        };
        nodes_by_aspect.entry(aspect).or_default().push(id);
        // Only place under parent if parent exists and belongs to the same aspect; otherwise top-level under aspect.
        let parent = node.parent.filter(|p| {
            q.structure_nodes()
                .get(*p)
                .is_some_and(|pn| match (&pn.aspect, aspect) {
                    (Open::Known(pa), Some(a)) => *pa == a,
                    (Open::Unknown(_), None) => true,
                    _ => false,
                })
        });
        children_by_parent.entry((aspect, parent)).or_default().push(id);
    }
    for list in children_by_parent.values_mut() {
        list.sort_by_key(|id| {
            let n = q.structure_nodes().get(*id);
            (
                n.map_or(0, |n| n.order),
                natural_key(n.map_or("", |n| n.code.as_str())),
                *id,
            )
        });
    }

    let mut layout_by_loc = BTreeMap::new();
    for (sid, space) in q.table::<LayoutSpace>().iter() {
        layout_by_loc.entry(space.location).or_insert(sid);
    }

    let mut sections: Vec<_> = q.sections().iter().map(|(_, s)| s.clone()).collect();
    sections.sort_by_key(|s| (s.number, s.id));

    let order = q.get::<DrawnPageOrder>(());
    let mut ordered_pages = Vec::new();
    let mut seen_pages = std::collections::BTreeSet::new();
    for entry in &order.entries {
        if let PageRef::Drawn(pid) = entry.page
            && seen_pages.insert(pid)
            && let Some(page) = q.pages().get(pid)
        {
            ordered_pages.push(page.clone());
        }
    }
    for (pid, page) in q.pages().iter() {
        if seen_pages.insert(pid) {
            ordered_pages.push(page.clone());
        }
    }

    let cx = Cx {
        q,
        lang: print_language(q),
        node_cells,
        nodes_by_aspect,
        children_by_parent,
        by_device,
        resolved_pages_by_node,
        layout_by_loc,
        sections,
        ordered_pages,
        page_structures,
    };

    let mut aspects: Vec<Option<Aspect>> = PRIMARY_ASPECTS.into_iter().map(Some).collect();
    for a in SECONDARY_ASPECTS {
        let populated = cx.nodes_by_aspect.contains_key(&Some(a))
            || cx.sections.iter().any(|s| s.structure.slot(a).is_some())
            || cx.ordered_pages.iter().any(|p| p.structure.slot(a).is_some());
        if show_all_aspects || populated {
            aspects.push(Some(a));
        }
    }
    if cx.nodes_by_aspect.contains_key(&None) {
        aspects.push(None);
    }

    for aspect in aspects {
        let (role, word, label, sign) = aspect_heading(aspect);
        let anode = group(b, None, role, &format!("aspect:{word}"), label);
        b.nodes[anode as usize].facets = vec![
            ("kind".to_owned(), "aspect".to_owned()),
            ("aspect".to_owned(), word.to_owned()),
        ];
        if let Some(roots) = cx.children_by_parent.get(&(aspect, None)) {
            for root_id in roots {
                cx.push_node_tree(b, anode, aspect, word, *root_id);
            }
        }
        if let Some(a) = aspect
            && PRIMARY_ASPECTS.contains(&a)
        {
            cx.push_unassigned(b, anode, a, word, sign);
        }
    }
    // Satisfy unused helper method check if needed
    let _ = Cx::node_aspect;
}
