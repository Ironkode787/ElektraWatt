// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Project structure navigator, the one tree of the structure: aspect roots in the order of
//! `ew_derive::structure_order` (`Functions (=)` and `Locations (+)` always, the other aspects when they hold something),
//! the nodes in that order with descriptions and counts, nested `LayoutSpace`, `Section`, and `Page` attachments
//! (`table_row: false`), and an `Unassigned` bucket for an aspect of function or location that has nodes.
//! [`crate::Session::structure_nodes`] lists the nodes of one aspect in the same order for the window's pickers, and
//! [`crate::Session::typed_node`] reads one a person typed.

use std::borrow::Cow;
use std::collections::BTreeMap;

use ew_derive::{
    DevicesByStructure, DrawnPageOrder, PAGE_ASPECTS, PageRef, PageStructure, Q, SlotSource, StructurePath,
    print_language, structure_order, text_in,
};
use ew_ids::{Id, Uuid};
use ew_rds::Aspect;
use ew_schema::{LayoutSpace, Open, Page, Section, Slot, StructureNode};

use super::{Builder, NavOpen, NavRole, group, plain, report_cells, row_entity, tokens};
use crate::Text;
use crate::output::fields::InputError;

/// The aspects the panel always shows; the others it shows when they hold something.
const PRIMARY_ASPECTS: [Aspect; 2] = [Aspect::Function, Aspect::Location];

/// One structure node as the window's pickers list it ([`crate::Session::structure_nodes`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StructureNodeRow {
    /// The node's ID.
    pub id: Uuid,
    /// Its full designation with its aspect's sign (`=PLANT.P01`).
    pub designation: String,
    /// Its description in the project's language; empty without one.
    pub description: String,
    /// Its import spellings.
    pub aliases: Vec<String>,
    /// Its depth in its tree: 0 for a root.
    pub depth: usize,
}

/// The refusal of a typed designation or code of `aspect` that starts with the sign of another aspect (`=P01` for a
/// location), naming both; `None` for every other text.
fn wrong_sign(aspect: Aspect, typed: &str) -> Option<Text> {
    let of = (PAGE_ASPECTS.into_iter())
        .filter(|a| typed.starts_with(a.default_sign()))
        .max_by_key(|a| a.default_sign().len())?;
    let label = |a| crate::output::properties::aspect_label(a, false);
    (of != aspect).then(|| {
        text!(
            "typed-node-other-aspect",
            typed,
            of.default_sign(),
            label(of),
            label(aspect),
            aspect.default_sign()
        )
    })
}

/// `typed` as the code of a node of `aspect`: the aspect's own sign (`+J-E-206`) is taken off, another aspect's sign is
/// refused with a text naming both, and any sign left in the code (`+K1+K2`) is refused: a designation names one aspect,
/// so it holds one sign.
///
/// # Errors
///
/// The refusal in words.
pub fn node_code(aspect: Aspect, typed: &str) -> Result<String, Text> {
    let typed = typed.trim();
    if let Some(why) = wrong_sign(aspect, typed) {
        return Err(why);
    }
    let code = typed.strip_prefix(aspect.default_sign()).unwrap_or(typed).trim();
    let second = (PAGE_ASPECTS.into_iter().map(Aspect::default_sign))
        .filter(|sign| code.contains(sign))
        .max_by_key(|sign| sign.len());
    match second {
        Some(second) => Err(text!("typed-node-second-sign", typed, second)),
        None => Ok(code.to_owned()),
    }
}

/// The node of `aspect` that `text` names among `nodes` (each its ID and its printed designation), the one reader of a
/// typed function or location for the forms, the rows of Properties and the tables' cells. First match wins, as written
/// before without regard to case: its ID; its whole designation, as every list prints it (`+MA+JB1`) or with a point
/// between the codes (`+MA.JB1`); its own code, where one node alone has it (`+JB1`). The sign at the start may be left
/// out. A text that names none, or more than one, is refused in words that say how a designation is written.
pub(crate) fn named_node<'n>(
    aspect: Aspect,
    nodes: &[(&'n str, &'n str)],
    text: &str,
) -> Result<&'n str, Text> {
    let typed = text.trim();
    if let Some((id, _)) = nodes.iter().find(|(id, _)| id.eq_ignore_ascii_case(typed)) {
        return Ok(id);
    }
    if let Some(why) = wrong_sign(aspect, typed) {
        return Err(why);
    }
    let label = crate::output::properties::aspect_label(aspect, false);
    let sign = aspect.default_sign();
    let rest = typed.strip_prefix(sign).unwrap_or(typed).trim_start();
    let hits = |same: &dyn Fn(&str) -> bool| -> Vec<(&'n str, &'n str)> {
        let codes = |d: &'n str| d.strip_prefix(sign).unwrap_or(d);
        let of = |reads: &dyn Fn(&'n str) -> bool| {
            (nodes.iter().copied())
                .filter(|(_, d)| reads(codes(d)))
                .collect::<Vec<_>>()
        };
        let whole = of(&|c| same(c) || same(&c.replace(sign, ".")));
        if whole.is_empty() {
            of(&|c| c.rsplit(sign).next().is_some_and(same))
        } else {
            whole
        }
    };
    let mut found = hits(&|c| c == rest);
    if found.is_empty() {
        found = hits(&|c| c.to_lowercase() == rest.to_lowercase());
    }
    match found.as_slice() {
        // Nodes that print alike are one to a reader (a location coded `MA+UP` beside `UP` below `MA`): the first.
        [(id, first), rest @ ..] if rest.iter().all(|(_, d)| d == first) => Ok(id),
        [] => Err(text!("typed-node-missing", label, typed, sign)),
        several => {
            let named: Vec<&str> = several.iter().map(|(_, d)| *d).collect();
            Err(text!("typed-node-several", label, typed, named.join(", ")))
        }
    }
}

impl crate::Session {
    /// The text typed for the row `path` of the records `of` of `kind`, as the row's parse rules take it. A structure
    /// node is named as its designation shows it (`+FLD+BOX`), of which only the code (`BOX`) is its own: the levels
    /// above it and its sign are taken off ([`node_code`]). Every other text is as it was typed.
    ///
    /// # Errors
    ///
    /// [`InputError::Invalid`] with the refusal of [`node_code`].
    pub fn typed_for<'t>(
        &self,
        kind: &str,
        path: &str,
        of: &[Uuid],
        text: &'t str,
    ) -> Result<Cow<'t, str>, InputError> {
        let q = self.query();
        let node = (of.first())
            .filter(|_| (kind, path) == ("structure_node", "code"))
            .and_then(|id| q.structure_nodes().get(Id::from_uuid(*id)));
        let Some((node, Open::Known(aspect))) = node.as_ref().map(|n| (n, n.aspect.clone())) else {
            return Ok(Cow::Borrowed(text));
        };
        let above = node.parent.map(|p| q.get::<StructurePath>(p).designation());
        let own = above
            .and_then(|above| text.trim().strip_prefix(above.as_str()))
            .filter(|own| own.starts_with(aspect.default_sign()))
            .unwrap_or(text)
            .trim();
        // A code an import gave may hold a sign (`MA+UP`); left as it is, it is no new name.
        let bare = own.strip_prefix(aspect.default_sign()).unwrap_or(own);
        if bare == node.code.as_str() {
            return Ok(Cow::Borrowed(bare));
        }
        node_code(aspect, own)
            .map(Cow::Owned)
            .map_err(InputError::Invalid)
    }

    /// The structure node of `aspect` that a person typed as `text`: its ID, its whole designation, or its own code
    /// where one node alone has it. The one reader of a typed function or location.
    ///
    /// # Errors
    ///
    /// The refusal in words, which says how a designation is written.
    pub fn typed_node(&self, aspect: Aspect, text: &str) -> Result<Uuid, Text> {
        // The deepest first: of two that print alike, the one whose codes stand below each other.
        let mut rows = self.structure_nodes(aspect);
        rows.sort_by_key(|n| std::cmp::Reverse(n.depth));
        let ids: Vec<String> = rows.iter().map(|n| n.id.to_string()).collect();
        let nodes: Vec<(&str, &str)> = (ids.iter().zip(&rows))
            .map(|(id, n)| (id.as_str(), n.designation.as_str()))
            .collect();
        let named = named_node(aspect, &nodes, text)?;
        let at = ids.iter().position(|id| id == named).unwrap_or_default();
        Ok(rows[at].id)
    }

    /// The structure nodes of `aspect` in the one order of the structure (`ew_derive::structure_order`, the Project
    /// structure panel's), each with its designation, description, aliases and depth.
    pub fn structure_nodes(&self, aspect: Aspect) -> Vec<StructureNodeRow> {
        let q = self.query();
        let lang = print_language(&q);
        structure_order(&q)
            .into_iter()
            .filter_map(|(id, depth)| {
                let node = q.structure_nodes().get(id)?;
                (node.aspect == Open::Known(aspect)).then(|| StructureNodeRow {
                    id: id.as_uuid(),
                    designation: q.get::<StructurePath>(id).designation(),
                    description: text_in(&node.description, lang.as_ref()).trim().to_owned(),
                    aliases: node.aliases.iter().map(|a| a.as_str().to_owned()).collect(),
                    depth,
                })
            })
            .collect()
    }
}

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
        let designation = texts.first().map(crate::Text::english).unwrap_or_default();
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

        // The pages that stand in the node by their own slot (those of an attached section follow under it).
        let direct_pages: Vec<&std::sync::Arc<Page>> = aspect
            .map(|a| {
                self.ordered_pages
                    .iter()
                    .filter(|p| {
                        self.page_structures
                            .get(&p.id)
                            .and_then(|s| s.slots.get(&a))
                            .is_some_and(|s| s.node == id && s.source == SlotSource::Explicit)
                    })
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
        // An aspect without nodes has nothing to assign to.
        if !self.nodes_by_aspect.contains_key(&Some(aspect)) {
            return;
        }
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
        // A section's pages without a node nest under their section; the others (outside a section, or a `none` of
        // their own in a section that gives a node) stand in the bucket itself.
        for sec in &unassigned_sections {
            let row = self.push_section(b, bucket, sec, aspect_word);
            for page in unassigned_pages
                .iter()
                .filter(|p| p.folio.section == Some(sec.id))
            {
                self.push_page(b, row, page, aspect_word, Vec::new());
            }
        }
        for page in unassigned_pages.iter().filter(|p| {
            !p.folio
                .section
                .is_some_and(|s| unassigned_sections.iter().any(|u| u.id == s))
        }) {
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

/// Project structure navigator: aspect roots, the `StructureNode`s in the one order of the structure with descriptions
/// and counts, nested `LayoutSpace`, `Section`, and `Page` attachments (`table_row: false`), and `Unassigned` buckets.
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

    // The nodes in the one order of the structure: each list of children is in it, and a node whose parent is missing or
    // of another aspect is a root of its aspect.
    let mut nodes_by_aspect: BTreeMap<Option<Aspect>, Vec<Id<StructureNode>>> = BTreeMap::new();
    let mut children_by_parent: ChildrenByParent = BTreeMap::new();
    let mut parent_at_depth: Vec<Id<StructureNode>> = Vec::new();
    for (id, depth) in structure_order(q) {
        let Some(node) = q.structure_nodes().get(id) else {
            continue;
        };
        let aspect = match &node.aspect {
            Open::Known(a) => Some(*a),
            Open::Unknown(_) => None,
        };
        nodes_by_aspect.entry(aspect).or_default().push(id);
        parent_at_depth.truncate(depth);
        let parent = depth.checked_sub(1).and_then(|d| parent_at_depth.get(d).copied());
        parent_at_depth.push(id);
        children_by_parent.entry((aspect, parent)).or_default().push(id);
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

    // The roots in the aspect order of the structure, the aspects of no function or location where they hold something.
    let mut aspects: Vec<Option<Aspect>> = Vec::new();
    for a in PAGE_ASPECTS {
        let populated = cx.nodes_by_aspect.contains_key(&Some(a))
            || cx.sections.iter().any(|s| s.structure.slot(a).is_some())
            || cx.ordered_pages.iter().any(|p| p.structure.slot(a).is_some());
        if PRIMARY_ASPECTS.contains(&a) || show_all_aspects || populated {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_node_reads_in_every_form_the_program_prints_it() {
        let nodes = [
            ("n1", "+MA"),
            ("n2", "+MA+JB1"),
            ("n3", "+CAB"),
            ("n4", "+CAB+DOOR"),
            ("n5", "+MA+DOOR"),
            ("n6", "+DOOR"),
            ("n7", "+CAB+LID"),
            ("n8", "+MA+LID"),
            ("n9", "+A.1"),
            ("n10", "+TWO+UP"),
            ("n11", "+TWO+UP"),
        ];
        let read = |text: &str| named_node(Aspect::Location, &nodes, text).map_err(|why| why.english());
        for (text, id) in [
            ("+MA+JB1", "n2"),
            ("+MA.JB1", "n2"),
            ("MA+JB1", "n2"),
            (" +ma.jb1 ", "n2"),
            ("+JB1", "n2"),
            ("JB1", "n2"),
            ("n2", "n2"),
            // The whole designation of one is no other's own code.
            ("+DOOR", "n6"),
            ("+A.1", "n9"),
            // Two that print alike cannot be told apart by any text.
            ("+TWO+UP", "n10"),
            ("UP", "n10"),
        ] {
            assert_eq!(read(text), Ok(id), "{text}");
        }
        let missing = read("+MA+JB2").unwrap_err();
        assert!(
            missing.contains("+MA+JB2") && missing.contains("such as +A1+B2"),
            "{missing}"
        );
        let several = read("+LID").unwrap_err();
        assert!(
            several.contains("+CAB+LID, +MA+LID"),
            "named by their designations: {several}"
        );
        let other = read("=MA").unwrap_err();
        assert!(other.contains("starts with =, the sign of Function"), "{other}");
    }
}
