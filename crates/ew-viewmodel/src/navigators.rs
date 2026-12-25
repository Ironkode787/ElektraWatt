// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The navigator framework (doc 16 §5): the state of an open navigator over its
//! [`NavTable`], the visible rows (a depth-first walk over the expanded nodes, or the flat list), the filter over the
//! precomputed tokens and facets, the sort, and the marked rows.
//!
//! The Pages navigator keeps its as-built tree (`crate::navigator`) with its keys, actions and
//! describe lines; it shares this module's filter ([`Query`]), the marks and the selection synchronisation. Every
//! other navigator is a [`Navigator`] over the table that `Session::navigator_table` builds, fetched once per
//! (kind, revision) while the navigator is open.
//!
//! **Visible rows** are rebuilt only when the table, the view, the sort, the filter or an expansion changes, and are
//! cached per those inputs. Siblings sort by the natural key of the label (or of the sort column's cell), ties by node
//! order; descending reverses the key order, ties still by node order. In the flat view the rows are the table rows
//! (for Devices the device nodes), one level.
//!
//! **Filter** (doc 16 §5.3). The query is split at whitespace: a part `<facet>:<value>` with a facet of the closed list
//! (`page`, `potential`, `state`, `kind`, `part`) matches a node with that facet and a case-folded equal value;
//! `unplaced` and `frozen` alone match the flag (in the PLC navigator and the PLC grid also `unassigned`, `spare`,
//! `tbd`, `duplicate` and `safety`, and the facets `config:<name>` and `bus:<net>`); every other part is plain text, split into tokens like the node tokens
//! (`ew_api::output::nav_tokens`). A node matches when every facet and flag matches, and either every plain token is a
//! prefix of one of its tokens or the plain text, case-folded, is a substring of its case-folded label. Matches keep
//! their ancestors, shown and expanded.

pub mod messages;
pub mod paste;
pub mod pattern;
pub mod table;

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::{Arc, Weak};

pub use ew_api::output::{Drawable, NaturalKey, NavKind, NavNode, NavRole, NavTable};

/// A table's identity in a cache key or stamp: a weak reference, compared by allocation. The weak reference keeps the
/// allocation, so no later table takes its address while the key is held; an address alone is reused once the table
/// is dropped (a library write drops the Macros table and fetches a new one of the same revision), and a stale key then matched the new table.
#[derive(Clone, Debug)]
pub(crate) struct TableRef(Weak<NavTable>);

impl TableRef {
    /// The identity of `table`.
    pub(crate) fn of(table: &Arc<NavTable>) -> TableRef {
        TableRef(Arc::downgrade(table))
    }
}

impl PartialEq for TableRef {
    fn eq(&self, other: &TableRef) -> bool {
        Weak::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for TableRef {}

/// The facets of the closed list that take a value (doc 16 §5.3).
pub const FACETS: [&str; 9] = [
    "page",
    "potential",
    "state",
    "kind",
    "part",
    "strip",
    "config",
    "bus",
    "severity",
];

/// The flags that a query word alone matches.
pub const FLAGS: [&str; 2] = ["unplaced", "frozen"];

/// The flags that a query word alone matches in the PLC navigator and the PLC grid besides [`FLAGS`] (FR-PLC-021): a
/// channel without an address, a spare channel, an open address, a duplicate symbol or overlapping address, and
/// safety data on the channel or its module. In the other navigators these words stay plain text.
pub const PLC_FLAGS: [&str; 5] = ["unassigned", "spare", "tbd", "duplicate", "safety"];

/// The two views of a navigator other than Pages.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum NavView {
    /// The tree.
    #[default]
    Tree,
    /// The table rows, one level.
    Flat,
}

impl NavView {
    /// The view's word (`tree`, `flat`).
    pub fn word(self) -> &'static str {
        match self {
            NavView::Tree => "tree",
            NavView::Flat => "flat",
        }
    }

    /// The view of a word.
    pub fn from_word(w: &str) -> Option<NavView> {
        [NavView::Tree, NavView::Flat].into_iter().find(|v| v.word() == w)
    }
}

/// What a navigator's siblings sort by.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum SortBy {
    /// The label.
    #[default]
    Label,
    /// A column, by its key.
    Column(String),
    /// The provider's node order (the Terminal strips navigator's mounting order, the Project structure panel's one
    /// order of the structure; their default).
    Order,
}

impl SortBy {
    /// Whether a navigator kind has an order of its own: the Terminal strips' mounting order, the one order of the
    /// structure (`ew_derive::structure_order`) and the Air consumption report's order (doc 11 §5.7).
    pub fn has_order(kind: NavKind) -> bool {
        matches!(kind, NavKind::Strips | NavKind::Structure | NavKind::Air)
    }

    /// The default sort of a navigator kind: `Order` where it has one ([`SortBy::has_order`]), else the label.
    pub fn default_for(kind: NavKind) -> SortBy {
        if SortBy::has_order(kind) {
            SortBy::Order
        } else {
            SortBy::Label
        }
    }
}

/// The words of a filter text, split at white space; a facet's value in double quotes (`part:"PT 2.5-TWIN"`) is one
/// word without its quotes, as a part number may hold spaces (doc 16 §5.3). A quote left open runs to the end.
fn filter_parts(filter: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    for c in filter.chars() {
        match c {
            '"' if quoted => quoted = false,
            '"' if word.ends_with(':') => quoted = true,
            c if c.is_whitespace() && !quoted => {
                if !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
            }
            c => word.push(c),
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// A filter's facet `facet` on `value` as the filter bar reads it: the value in double quotes where it holds white
/// space ([`filter_parts`]).
pub(crate) fn facet_filter(facet: &str, value: &str) -> String {
    let value = value.trim();
    if value.contains(char::is_whitespace) {
        format!("{facet}:\"{value}\"")
    } else {
        format!("{facet}:{value}")
    }
}

/// A parsed filter query (doc 16 §5.3).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Query {
    /// `(facet, value)` conditions, the value case-folded.
    pub facets: Vec<(String, String)>,
    /// Flags that must be set.
    pub flags: Vec<String>,
    /// The plain tokens.
    pub tokens: Vec<String>,
    /// The sub-tokens of each typed plain word that splits into more than one (`24VDC-4` gives `24`, `vdc`, `4`):
    /// each such group must match within one cell of a row.
    pub words: Vec<Vec<String>>,
    /// The typed numbers with points (a wire's number, `1.1`), case-folded: each must stand in one cell as typed.
    pub numbers: Vec<String>,
    /// The plain text, case-folded and trimmed (the substring alternative).
    pub text: String,
    /// Allowed severities when filtering by severity pills (empty matches any severity; OR-matched when non-empty).
    pub severities: BTreeSet<ew_api::checks::Severity>,
    /// Whether only waived findings match.
    pub waived_only: bool,
}

impl Query {
    /// The query of a filter text in navigator `kind`: [`Query::parse`], with the PLC navigator's own flags
    /// ([`PLC_FLAGS`]).
    pub fn parse_for(kind: NavKind, filter: &str) -> Query {
        let extra: &[&str] = if kind.source() == NavKind::Plc {
            &PLC_FLAGS
        } else {
            &[]
        };
        Query::parse_with(filter, extra)
    }

    /// The query of a filter text.
    pub fn parse(filter: &str) -> Query {
        Query::parse_with(filter, &[])
    }

    /// The query of a filter text with `extra` flags beside [`FLAGS`].
    fn parse_with(filter: &str, extra: &[&str]) -> Query {
        let mut q = Query::default();
        let mut plain: Vec<&str> = Vec::new();
        let parts = filter_parts(filter);
        for part in parts.iter().map(String::as_str) {
            let lower = part.to_lowercase();
            if let Some((facet, value)) = lower.split_once(':')
                && FACETS.contains(&facet)
                && !value.is_empty()
            {
                q.facets.push((facet.to_owned(), value.to_owned()));
                continue;
            }
            if FLAGS.contains(&lower.as_str()) || extra.contains(&lower.as_str()) {
                q.flags.push(lower);
                continue;
            }
            plain.push(part);
        }
        let text = plain.join(" ");
        q.tokens = ew_api::output::nav_tokens(&text);
        // A number with points (a wire's number) matches as typed; any other word of several sub-tokens within a cell.
        let number = |w: &str| w.contains('.') && w.chars().all(|c| c.is_numeric() || c == '.');
        q.numbers = plain
            .iter()
            .filter(|w| number(w))
            .map(|w| w.to_lowercase())
            .collect();
        q.words = plain
            .iter()
            .filter(|w| !number(w))
            .map(|w| ew_api::output::nav_tokens(w))
            .filter(|w| w.len() > 1)
            .collect();
        q.text = text.to_lowercase().trim().to_owned();
        q
    }

    /// Whether the query is empty (everything matches).
    pub fn is_empty(&self) -> bool {
        self.facets.is_empty()
            && self.flags.is_empty()
            && self.tokens.is_empty()
            && self.text.is_empty()
            && self.severities.is_empty()
            && !self.waived_only
    }

    /// Whether a node with these tokens (sorted), facets, label and cells matches (doc 16 §5.3): every facet and flag
    /// holds, and either every query token is a prefix of one of the node's tokens, the sub-tokens of one typed word
    /// all matching within one cell (the label or one column's value) and a typed number with points standing in one
    /// cell as typed, or the plain text is a substring of the label.
    pub fn matches(
        &self,
        tokens: &[String],
        facets: &[(String, String)],
        label: &str,
        cells: &[String],
    ) -> bool {
        self.facets_match(facets) && self.words_match(tokens, label, cells)
    }

    /// The facets and flags of [`Query::matches`].
    fn facets_match(&self, facets: &[(String, String)]) -> bool {
        let facet_ok = self
            .facets
            .iter()
            .all(|(f, v)| facets.iter().any(|(nf, nv)| nf == f && nv.to_lowercase() == *v));
        let flags_ok = self.flags.iter().all(|f| facets.iter().any(|(nf, _)| nf == f));
        let severity_ok = self.severities.is_empty()
            || facets
                .iter()
                .any(|(nf, nv)| nf == "severity" && self.severities.iter().any(|s| s.name() == nv));
        let waived_ok = !self.waived_only || facets.iter().any(|(nf, nv)| nf == "state" && nv == "waived");
        facet_ok && flags_ok && severity_ok && waived_ok
    }

    /// The typed words of [`Query::matches`].
    fn words_match(&self, tokens: &[String], label: &str, cells: &[String]) -> bool {
        if self.tokens.is_empty() && self.text.is_empty() {
            return true;
        }
        let prefixes = !self.tokens.is_empty()
            && self.tokens.iter().all(|t| has_prefix(tokens, t))
            && (self.words.is_empty() || self.words_in_one_cell(label, cells))
            && (self.numbers.is_empty() || self.numbers_in_one_cell(label, cells));
        prefixes || (!self.text.is_empty() && label.to_lowercase().contains(&self.text))
    }

    /// Whether every multi-token typed word has all its sub-tokens within one cell: the label or one cell.
    fn words_in_one_cell(&self, label: &str, cells: &[String]) -> bool {
        let cell_tokens: Vec<Vec<String>> = std::iter::once(label)
            .chain(cells.iter().map(String::as_str))
            .map(|c| {
                let mut t = ew_api::output::nav_tokens(c);
                t.sort();
                t.dedup();
                t
            })
            .collect();
        self.words
            .iter()
            .all(|w| cell_tokens.iter().any(|c| w.iter().all(|t| has_prefix(c, t))))
    }

    /// Whether every typed number with points stands in one cell (the label or one cell) as typed, not right after a
    /// letter or digit: a wire's number `1.1` matches "Wire 1.1 has" and "1.12", not "-1E1:X1" or "11.1".
    fn numbers_in_one_cell(&self, label: &str, cells: &[String]) -> bool {
        self.numbers.iter().all(|n| {
            std::iter::once(label)
                .chain(cells.iter().map(String::as_str))
                .any(|c| {
                    let c = c.to_lowercase();
                    c.match_indices(n.as_str())
                        .any(|(at, _)| !c[..at].chars().next_back().is_some_and(char::is_alphanumeric))
                })
        })
    }
}

/// Whether one of the sorted `tokens` starts with `t`.
fn has_prefix(tokens: &[String], t: &str) -> bool {
    // The tokens are sorted: the first token not below `t` is the only candidate prefix run.
    let at = tokens.partition_point(|n| n.as_str() < t);
    tokens.get(at).is_some_and(|n| n.starts_with(t))
}

/// One visible row of a navigator other than Pages, in display order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct VisRow {
    /// The node's index in the table.
    pub node: u32,
    /// The depth, from 1.
    pub level: usize,
    /// `Some(expanded)` for a node with children on show, `None` for a leaf.
    pub expanded: Option<bool>,
    /// The 1-based position among its siblings on show.
    pub position: usize,
    /// The number of its siblings on show, itself included.
    pub set_size: usize,
}

/// The inputs the visible rows depend on.
#[derive(Clone, PartialEq, Eq, Debug)]
struct VisKey {
    table: TableRef,
    rev: u64,
    view: NavView,
    sort: SortBy,
    descending: bool,
    filter: String,
    severity_filter: BTreeSet<ew_api::checks::Severity>,
    waived_only: bool,
    scope: Option<String>,
    collapsed: BTreeSet<String>,
    table_mode: bool,
}

/// The cache of the visible rows (not part of the state's equality).
#[derive(Default)]
struct VisCache(RefCell<Option<(VisKey, Arc<Vec<VisRow>>)>>);

impl Clone for VisCache {
    fn clone(&self) -> VisCache {
        VisCache::default()
    }
}

impl std::fmt::Debug for VisCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VisCache")
    }
}

/// What a navigator's rows on show depend on: a widget rebuilds its rows only when it changed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NavStamp {
    table: Option<(TableRef, u64)>,
    view: NavView,
    sort: SortBy,
    descending: bool,
    filter: String,
    severity_filter: BTreeSet<ew_api::checks::Severity>,
    waived_only: bool,
    scope: Option<String>,
    collapsed: BTreeSet<String>,
    marked: BTreeSet<String>,
    cursor: Option<String>,
    table_mode: Option<table::TableMode>,
}

/// The state of an open navigator other than Pages.
#[derive(Clone, Debug)]
pub struct Navigator {
    /// Which navigator.
    pub kind: NavKind,
    /// The view.
    pub view: NavView,
    /// What siblings sort by.
    pub sort: SortBy,
    /// Whether the order is descending.
    pub descending: bool,
    /// The filter text.
    pub filter: String,
    /// Active severity filter pills for Messages (empty matches all severities).
    pub severity_filter: BTreeSet<ew_api::checks::Severity>,
    /// Whether only waived findings are shown in Messages.
    pub waived_only: bool,
    /// The key of the one strip whose rows the table shows (`strip.edit` on a strip without a tag yet, by its ID,
    /// never by a filter built from its placeholder tag); cleared by a new filter and by leaving table
    /// mode.
    pub(crate) scope: Option<String>,
    /// The keys of the collapsed nodes (every node starts expanded).
    pub(crate) collapsed: BTreeSet<String>,
    /// The keys of the marked rows.
    pub(crate) marked: BTreeSet<String>,
    /// The row cursor's key.
    pub(crate) cursor: Option<String>,
    /// The key a Shift range starts from.
    pub(crate) anchor: Option<String>,
    /// The table of the current revision.
    pub(crate) table: Option<Arc<NavTable>>,
    /// The selection generation this navigator last applied or followed (the generation guard).
    pub(crate) applied: Option<u64>,
    /// Table mode: Some while the navigator shows its table.
    pub(crate) table_mode: Option<table::TableMode>,
    cache: VisCache,
    /// How many times the visible rows were built (tests).
    pub(crate) rebuilds: std::cell::Cell<u64>,
}

impl Navigator {
    /// A navigator of `kind` in its default state: tree view, by label ascending, no filter, every node expanded; a
    /// table of the bottom dock (the PLC grid) in table mode.
    pub fn new(kind: NavKind) -> Navigator {
        Navigator {
            kind,
            view: NavView::Tree,
            sort: SortBy::default_for(kind),
            descending: false,
            filter: String::new(),
            severity_filter: BTreeSet::new(),
            waived_only: false,
            scope: None,
            collapsed: BTreeSet::new(),
            marked: BTreeSet::new(),
            cursor: None,
            anchor: None,
            table: None,
            applied: None,
            table_mode: kind.bottom_table().then(|| table::TableMode::opening(kind)),
            cache: VisCache::default(),
            rebuilds: std::cell::Cell::new(0),
        }
    }

    /// The table on show (`None` before the first fetch).
    pub fn table(&self) -> Option<&Arc<NavTable>> {
        self.table.as_ref()
    }

    /// The words of the strip the table is scoped to (`strip.edit` on a strip without a tag yet), if any.
    pub fn scope_label(&self) -> Option<String> {
        let (_, node) = self.node_of(self.scope.as_deref()?)?;
        Some(strip_label(&node.label))
    }

    /// The marked keys.
    pub fn marked(&self) -> &BTreeSet<String> {
        &self.marked
    }

    /// Table mode's state, while the navigator shows its table.
    pub fn table_mode(&self) -> Option<&table::TableMode> {
        self.table_mode.as_ref()
    }

    /// The cursor cell on show in table mode: (row key, column index).
    pub fn cursor_cell(&self) -> Option<(String, usize)> {
        let mode = self.table_mode.as_ref()?;
        let table = self.table.as_ref()?;
        Some((self.cursor_key()?, mode.cursor_column(table)?))
    }

    /// What the rows on show depend on.
    pub fn stamp(&self) -> NavStamp {
        NavStamp {
            table: self.table.as_ref().map(|t| (TableRef::of(t), t.rev)),
            view: self.view,
            sort: self.sort.clone(),
            descending: self.descending,
            filter: self.filter.clone(),
            severity_filter: self.severity_filter.clone(),
            waived_only: self.waived_only,
            scope: self.scope.clone(),
            collapsed: self.collapsed.clone(),
            marked: self.marked.clone(),
            cursor: self.cursor.clone(),
            table_mode: self.table_mode.clone(),
        }
    }

    /// The parsed filter query for this navigator, including active Messages severity/state pills.
    pub fn query(&self) -> Query {
        let mut q = Query::parse_for(self.kind, &self.filter);
        if self.kind == NavKind::Messages {
            q.severities = self.severity_filter.clone();
            q.waived_only = self.waived_only;
        }
        q
    }

    /// How many times the visible rows were built (tests: scrolling and repainting build none).
    pub fn rebuilds(&self) -> u64 {
        self.rebuilds.get()
    }

    /// The visible rows, cached per (table, view, sort, filter, expansion).
    pub fn visible(&self) -> Arc<Vec<VisRow>> {
        let Some(table) = &self.table else {
            return Arc::new(Vec::new());
        };
        let key = VisKey {
            table: TableRef::of(table),
            rev: table.rev,
            view: self.view,
            sort: self.sort.clone(),
            descending: self.descending,
            filter: self.filter.clone(),
            severity_filter: self.severity_filter.clone(),
            waived_only: self.waived_only,
            scope: self.scope.clone(),
            collapsed: self.collapsed.clone(),
            table_mode: self.table_mode.is_some(),
        };
        if let Some((k, rows)) = &*self.cache.0.borrow()
            && *k == key
        {
            return Arc::clone(rows);
        }
        let query = self.query();
        let rows = Arc::new(if self.table_mode.is_some() {
            // A scope whose strip is gone (deleted) scopes nothing.
            let scope = self
                .scope
                .as_deref()
                .filter(|s| table.nodes.iter().any(|n| n.key == *s));
            table::table_rows(table, &self.sort, self.descending, &query, scope)
        } else {
            visible_rows(
                table,
                self.view,
                &self.sort,
                self.descending,
                &query,
                &self.collapsed,
            )
        });
        self.rebuilds.set(self.rebuilds.get() + 1);
        *self.cache.0.borrow_mut() = Some((key, Arc::clone(&rows)));
        rows
    }

    /// The key of the row cursor among the visible rows: the row it was put on while it is on show, else the first.
    pub fn cursor_key(&self) -> Option<String> {
        let table = self.table.as_ref()?;
        let rows = self.visible();
        if let Some(k) = &self.cursor
            && rows.iter().any(|r| table.nodes[r.node as usize].key == *k)
        {
            return Some(k.clone());
        }
        rows.first().map(|r| table.nodes[r.node as usize].key.clone())
    }

    /// The node of a key.
    pub fn node_of(&self, key: &str) -> Option<(u32, &NavNode)> {
        let table = self.table.as_ref()?;
        table
            .nodes
            .iter()
            .enumerate()
            .find(|(_, n)| n.key == key)
            .map(|(i, n)| (u32::try_from(i).unwrap_or(u32::MAX), n))
    }

    /// The label the `sort "<label>"` of the describe text names: the column's label, else `Tag` for Devices and
    /// `Label` for the others.
    pub fn sort_label(&self) -> String {
        match &self.sort {
            SortBy::Column(c) => self
                .table
                .as_ref()
                .and_then(|t| t.columns.iter().find(|x| x.key == *c))
                .map_or_else(|| c.clone(), |x| x.label.clone()),
            SortBy::Label if self.kind == NavKind::Devices => "Tag".to_owned(),
            SortBy::Label => "Label".to_owned(),
            SortBy::Order => "Order".to_owned(),
        }
    }

    /// Expands every ancestor of node `i`.
    pub(crate) fn reveal(&mut self, i: u32) {
        let Some(table) = self.table.clone() else { return };
        let mut p = table.nodes.get(i as usize).and_then(|n| n.parent);
        while let Some(at) = p {
            self.collapsed.remove(&table.nodes[at as usize].key);
            p = table.nodes[at as usize].parent;
        }
    }
}

/// The visible rows of `table`: a pure function, so that a test can run it on a synthetic table of any size.
pub fn visible_rows(
    table: &NavTable,
    view: NavView,
    sort: &SortBy,
    descending: bool,
    query: &Query,
    collapsed: &BTreeSet<String>,
) -> Vec<VisRow> {
    let n = table.nodes.len();
    let col = match sort {
        SortBy::Label | SortBy::Order => None,
        SortBy::Column(c) => table.columns.iter().position(|x| x.key == *c),
    };
    let by_order = *sort == SortBy::Order;
    let sort_key = |i: usize| -> Option<&NaturalKey> {
        let node = &table.nodes[i];
        match col {
            Some(c) => node.natural.get(c + 1),
            None => node.natural.first(),
        }
    };
    let order = |v: &mut Vec<usize>| {
        v.sort_by(|&a, &b| {
            // `Order`: the node order alone (ascending or descending).
            let k = if by_order {
                std::cmp::Ordering::Equal
            } else {
                sort_key(a).cmp(&sort_key(b))
            };
            let k = if by_order && descending {
                a.cmp(&b).reverse()
            } else {
                k
            };
            let k = if descending { k.reverse() } else { k };
            k.then(a.cmp(&b))
        });
    };
    let filtering = !query.is_empty();
    // In the tree of Devices the words found in a row hold for what stands under it: a device found by its tag keeps its
    // contacts, those no page draws yet too. (A parent stands before its children.)
    let handed_down = table.kind == NavKind::Devices && view == NavView::Tree;
    let mut words: Vec<bool> = Vec::new();
    let mut hit: Vec<bool> = Vec::new();
    if filtering {
        for x in &table.nodes {
            let above = handed_down && x.parent.is_some_and(|p| words.get(p as usize) == Some(&true));
            let found = above || query.words_match(&x.tokens, &x.label, &x.cells);
            words.push(found);
            hit.push(found && query.facets_match(&x.facets));
        }
    }
    if view == NavView::Flat {
        let mut rows: Vec<usize> = (0..n)
            .filter(|&i| {
                let node = &table.nodes[i];
                let flat = if table.kind == NavKind::Devices {
                    node.role == NavRole::Device
                } else {
                    node.table_row
                };
                flat && (!filtering || hit[i])
            })
            .collect();
        order(&mut rows);
        let size = rows.len();
        return rows
            .into_iter()
            .enumerate()
            .map(|(k, i)| VisRow {
                node: u32::try_from(i).unwrap_or(u32::MAX),
                level: 1,
                expanded: None,
                position: k + 1,
                set_size: size,
            })
            .collect();
    }
    // Which nodes are on show: every node without a filter; with one, the matches and their ancestors.
    let mut shown = vec![!filtering; n];
    if filtering {
        for (i, _) in hit.iter().enumerate().filter(|(_, h)| **h) {
            {
                let mut at = Some(i);
                while let Some(j) = at {
                    if shown[j] {
                        break;
                    }
                    shown[j] = true;
                    at = table.nodes[j].parent.map(|p| p as usize);
                }
            }
        }
    }
    // A location of the Unplaced devices navigator whose devices are all placed is not on show
    // (the table keeps it, so that the empty state can name it).
    if table.kind == NavKind::Unplaced {
        let mut has_child = vec![false; n];
        for (i, node) in table.nodes.iter().enumerate() {
            if let Some(p) = node.parent.filter(|_| shown[i]) {
                has_child[p as usize] = true;
            }
        }
        for (i, node) in table.nodes.iter().enumerate() {
            if node.role == NavRole::Location && !has_child[i] {
                shown[i] = false;
            }
        }
    }
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut roots: Vec<usize> = Vec::new();
    for (i, _) in shown.iter().enumerate().filter(|(_, s)| **s) {
        match table.nodes[i].parent {
            Some(p) => children[p as usize].push(i),
            None => roots.push(i),
        }
    }
    let mut out = Vec::with_capacity(n);
    // An explicit stack instead of recursion: a deep synthetic tree must not overflow.
    order(&mut roots);
    let mut stack: Vec<(Vec<usize>, usize, usize)> = vec![(roots, 0, 1)];
    while let Some((list, at, level)) = stack.pop() {
        if at >= list.len() {
            continue;
        }
        let i = list[at];
        let size = list.len();
        let has = !children[i].is_empty();
        let expanded = filtering || !collapsed.contains(&table.nodes[i].key);
        out.push(VisRow {
            node: u32::try_from(i).unwrap_or(u32::MAX),
            level,
            expanded: has.then_some(expanded),
            position: at + 1,
            set_size: size,
        });
        stack.push((list, at + 1, level));
        if has && expanded {
            let mut kids = std::mem::take(&mut children[i]);
            order(&mut kids);
            stack.push((kids, 0, level + 1));
        }
    }
    out
}

/// The text of `node`'s cell in column `col` as the window shows it: the cell, except that the Terminal strips table's
/// Strip column names a strip without a tag yet in words ([`strip_label`]).
pub fn cell_text(table: &NavTable, node: &NavNode, col: usize) -> String {
    let cell = node.cells.get(col).map_or("", String::as_str);
    if table.kind == NavKind::Strips && table.columns.get(col).is_some_and(|c| c.key == "strip") {
        strip_label(cell)
    } else {
        cell.to_owned()
    }
}

/// The hover text of a library copy's state, its row's `state` facet `code` (`current`, `source_missing`, …): what
/// the state means and what a person can do (a bare "Source missing" leaves a person
/// guessing); `None` for another code.
pub fn library_state_tip(code: &str) -> Option<String> {
    let code = if code.is_empty() { "current" } else { code };
    crate::strings::lookup(&format!("library-state-tip-{code}")).map(str::to_owned)
}

/// The strips a terminal can go to, as a list offers them: each one's ID and its tag in the window's words, New strip
/// last.
pub(crate) fn strip_options(session: &ew_api::Session) -> Vec<(String, String)> {
    let new = crate::strings::text(crate::key!("form-terminal-strip-new-plain")).to_owned();
    (session.strip_choices().into_iter())
        .map(|(id, tag)| (id.to_string(), strip_label(&tag)))
        .chain([(ew_api::output::NEW_STRIP.to_owned(), new)])
        .collect()
}

/// A terminal strip's label as the window shows it: a tag with a part not derived yet (`-X??`, a
/// new strip before its first terminal) reads "New terminal strip · no tag yet"; any other tag as it is.
pub fn strip_label(tag: &str) -> String {
    if tag.contains('?') {
        crate::strings::text(crate::key!("strip-no-tag-yet")).to_owned()
    } else {
        tag.to_owned()
    }
}

/// Whether a label starts with a type-ahead prefix (case-folded).
pub fn starts_with_folded(label: &str, prefix: &str) -> bool {
    label.to_lowercase().starts_with(&prefix.to_lowercase())
}

/// The added-part number of an Unplaced devices row of one of a device's added parts, keyed
/// `device:<device>:<part>:<added>` (`ew-api`'s unplaced table); `None` for another row.
pub(crate) fn unplaced_added(key: &str) -> Option<u16> {
    let row = key.rsplit('/').next()?.strip_prefix("device:")?;
    row.split(':').nth(2)?.parse().ok()
}

/// What the row of something no page draws yet places: a function's row in Devices, a terminal's in Terminal strips (its
/// record is the terminal's device; `place.pick` takes its main function). The drag of the row, its Place on canvas… and
/// Enter on a terminal ask it. `None` for every other row.
pub fn undrawn_function<W>(node: &NavNode<W>) -> Option<ew_api::output::Uuid> {
    (matches!(node.role, NavRole::Function | NavRole::Terminal)
        && node.badges.iter().any(|b| b == "unplaced"))
    .then(|| node.records.first().copied())
    .flatten()
}

/// What a device row of the Unplaced devices navigator carries when it is dragged onto a panel page, in the tree and in
/// the table alike: `<device>`, a further part use's row (a door coupling handle) `<device>/<part>`, an added part's
/// `<device>/<part>/<added>`, so that the drop places the use of that row. `None` for a node without a record.
pub fn unplaced_device_drag<W>(node: &NavNode<W>) -> Option<String> {
    let device = node.records.first()?;
    Some(match (node.records.get(1), unplaced_added(&node.key)) {
        (Some(part), Some(n)) => format!("{device}/{part}/{n}"),
        (Some(part), None) => format!("{device}/{part}"),
        (None, _) => device.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use ew_api::output::{NavColumn, nav_tokens};

    fn node(key: &str, parent: Option<u32>, role: NavRole, label: &str, facets: &[(&str, &str)]) -> NavNode {
        let mut tokens = nav_tokens(label);
        tokens.sort();
        tokens.dedup();
        NavNode {
            key: key.to_owned(),
            parent,
            role,
            label: label.to_owned(),
            badges: Vec::new(),
            records: Vec::new(),
            kinds: Vec::new(),
            define_at: None,
            links: Vec::new(),
            meta: None,
            drawables: Vec::new(),
            open: None,
            cells: Vec::new(),
            table_row: role == NavRole::Device,
            tokens,
            facets: facets
                .iter()
                .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
                .collect(),
            natural: vec![ew_api::output::nav_natural_key(label)],
        }
    }

    fn table(nodes: Vec<NavNode>) -> NavTable {
        NavTable {
            kind: NavKind::Devices,
            rev: 1,
            columns: Vec::<NavColumn>::new(),
            nodes,
            index: BTreeMap::new(),
        }
    }

    fn fixture() -> NavTable {
        table(vec![
            node("function:=P01", None, NavRole::Function, "=P01", &[]),
            node(
                "function:=P01/device:b",
                Some(0),
                NavRole::Device,
                "-102K10",
                &[("state", "spare")],
            ),
            node(
                "function:=P01/device:a",
                Some(0),
                NavRole::Device,
                "-102K2",
                &[("page", "102")],
            ),
            node(
                "function:=P01/device:c",
                Some(0),
                NavRole::Device,
                "-201U3",
                &[("unplaced", "")],
            ),
            node(
                "function:=P01/device:c/function:f",
                Some(3),
                NavRole::Function,
                "coil",
                &[],
            ),
        ])
    }

    fn labels(t: &NavTable, rows: &[VisRow]) -> Vec<String> {
        rows.iter()
            .map(|r| t.nodes[r.node as usize].label.clone())
            .collect()
    }

    fn show(t: &NavTable, filter: &str) -> Vec<String> {
        labels(
            t,
            &visible_rows(
                t,
                NavView::Tree,
                &SortBy::Label,
                false,
                &Query::parse(filter),
                &BTreeSet::new(),
            ),
        )
    }

    #[test]
    fn natural_order_collapse_and_flat() {
        let t = fixture();
        assert_eq!(show(&t, ""), ["=P01", "-102K2", "-102K10", "-201U3", "coil"]);
        let mut collapsed = BTreeSet::new();
        collapsed.insert("function:=P01/device:c".to_owned());
        let rows = visible_rows(
            &t,
            NavView::Tree,
            &SortBy::Label,
            false,
            &Query::default(),
            &collapsed,
        );
        assert_eq!(labels(&t, &rows), ["=P01", "-102K2", "-102K10", "-201U3"]);
        assert_eq!(rows[3].expanded, Some(false));
        assert_eq!((rows[1].level, rows[1].position, rows[1].set_size), (2, 1, 3));
        let flat = visible_rows(
            &t,
            NavView::Flat,
            &SortBy::Label,
            true,
            &Query::default(),
            &collapsed,
        );
        assert_eq!(labels(&t, &flat), ["-201U3", "-102K10", "-102K2"], "descending");
    }

    #[test]
    fn the_filter_prefix_substring_facets_and_flags() {
        let t = fixture();
        // Every token a prefix: `102k` splits into `102` and `k`.
        assert_eq!(show(&t, "102k"), ["=P01", "-102K2", "-102K10"]);
        // The substring of the label as the alternative: `02` prefixes no token of -102K10, but `02k1` is in its label.
        assert_eq!(show(&t, "02k1"), ["=P01", "-102K10"]);
        assert_eq!(show(&t, "page:102"), ["=P01", "-102K2"]);
        assert_eq!(show(&t, "state:spare"), ["=P01", "-102K10"]);
        assert_eq!(show(&t, "unplaced"), ["=P01", "-201U3"]);
        // A device found by its tag keeps its functions; a facet still asks each row itself.
        assert_eq!(show(&t, "201u3"), ["=P01", "-201U3", "coil"]);
        assert_eq!(show(&t, "201u3 unplaced"), ["=P01", "-201U3"]);
        // An unknown facet is a plain token: `colour:red` splits into `colour` and `red`.
        assert_eq!(show(&t, "colour:red"), Vec::<String>::new());
        // A match deep in the tree shows and expands its ancestors.
        let mut collapsed = BTreeSet::new();
        collapsed.insert("function:=P01/device:c".to_owned());
        let rows = visible_rows(
            &t,
            NavView::Tree,
            &SortBy::Label,
            false,
            &Query::parse("coil"),
            &collapsed,
        );
        assert_eq!(labels(&t, &rows), ["=P01", "-201U3", "coil"]);
        assert_eq!(rows[1].expanded, Some(true));
    }

    /// A table dropped and replaced by a new one of the same revision (a library write drops
    /// the Macros table) must not hit the cache of the old table's visible rows or keep the old stamp, even when the
    /// allocator hands the new table the old one's address (glibc does at once; the loop gives others the chance).
    #[test]
    fn a_new_table_of_the_same_revision_rebuilds_the_visible_rows() {
        let mut nav = Navigator::new(NavKind::Devices);
        nav.table = Some(Arc::new(fixture()));
        let all = ["=P01", "-102K2", "-102K10", "-201U3", "coil"];
        assert_eq!(labels(&fixture(), &nav.visible()), all);
        for i in 0..64 {
            let stamp = nav.stamp();
            let before = nav.rebuilds();
            // Even rounds add the device -9K1 under =P01, odd rounds take it away again.
            let mut t = fixture();
            let mut expected: Vec<&str> = all.to_vec();
            if i % 2 == 0 {
                t.nodes.push(node(
                    "function:=P01/device:n",
                    Some(0),
                    NavRole::Device,
                    "-9K1",
                    &[],
                ));
                expected.insert(1, "-9K1");
            }
            nav.table = None;
            nav.table = Some(Arc::new(t));
            let table = Arc::clone(nav.table().expect("the table"));
            assert_eq!(
                labels(&table, &nav.visible()),
                expected,
                "round {i}: the new table's rows, not the old one's"
            );
            assert_eq!(nav.rebuilds(), before + 1, "round {i}: one rebuild");
            assert_ne!(nav.stamp(), stamp, "round {i}: a new table is a new stamp");
        }
    }

    /// A table row with cells, its tokens the label's and the cells' (as the provider builds them).
    fn row(label: &str, cells: &[&str]) -> (Vec<String>, Vec<String>) {
        let cells: Vec<String> = cells.iter().map(|c| (*c).to_owned()).collect();
        let mut tokens: Vec<String> = std::iter::once(label)
            .chain(cells.iter().map(String::as_str))
            .flat_map(nav_tokens)
            .collect();
        tokens.sort();
        tokens.dedup();
        (tokens, cells)
    }

    /// The sub-tokens of one typed word match within one cell; separate words may match different
    /// cells.
    #[test]
    fn one_typed_word_matches_within_one_cell() {
        let (t1, c1) = row("24VDC-1", &["24VDC-1", "4"]);
        let (t2, c2) = row("24VDC-4", &["24VDC-4", "1"]);
        let q = Query::parse("24VDC-4");
        assert!(
            !q.matches(&t1, &[], "24VDC-1", &c1),
            "24vdc and 4 in different cells"
        );
        assert!(q.matches(&t2, &[], "24VDC-4", &c2));
        // Two typed words may match different cells.
        assert!(Query::parse("24VDC 4").matches(&t1, &[], "24VDC-1", &c1));
        // A word with its sub-tokens in the label alone (no cells) still matches.
        assert!(q.matches(&t2, &[], "24VDC-4", &[]));
        // The label substring alternative is unchanged.
        assert!(Query::parse("vdc-4").matches(&t2, &[], "24VDC-4", &c2));
    }

    /// A typed number with points matches as typed: a wire's number `1.1` finds the finding that names the wire, not
    /// every message with two 1s in it.
    #[test]
    fn a_wire_number_matches_as_typed() {
        let q = Query::parse("1.1");
        for other in [
            "-1B2:BN has no wire.",
            "-1E1:X1 has no wire.",
            "-1S1:14 has no wire.",
            "Wire 11.1 has none.",
        ] {
            let (t, c) = row("Warning", &[other]);
            assert!(!q.matches(&t, &[], "Warning", &c), "{other}");
        }
        for named in [
            "Wire 1.1 has its cross-section 0.75 mm² set by hand.",
            "Wire 1.12 has none.",
        ] {
            let (t, c) = row("Warning", &[named]);
            assert!(q.matches(&t, &[], "Warning", &c), "{named}");
        }
    }
}
