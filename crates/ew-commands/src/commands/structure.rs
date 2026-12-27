// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Project structure commands: `structure.create_node`, `section.create`, `report_block.create`,
//! `external_ref.create`.

use ew_drafting::consts::SUPPLY_GROUP_REACH;
use ew_ids::Id;
use ew_mltext::{Ident, MlText, natural_key};
use ew_model::{AnyKey, Model, ModelError};
use ew_rds::Aspect;
use ew_schema::{
    ContinuationPolicy, Device, EmbedSpec, EmptyPolicy, ExternalRef, Extra, FormDef, Function, FunctionKind,
    GroupSpec, Kind, LayoutSpace, LibCopy, LibDocument, ManualSelection, Open, Page, PageType, ReportBlock,
    ReportColumn, ReportKind, ReportSource, Representation, Section, Set, Slot, SortKey, StructureAssignment,
    StructureBox, StructureNode,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::{Command, Outcome};
use crate::error::CmdError;
use crate::meta::{CommandMeta, Cost};
use crate::proxy::{AspectS, IdentS, MlTextS, UuidS};
use crate::tx::TxBuilder;
use ew_l10n::Text;

/// `structure.create_node`: one identifier in one aspect tree (doc 03 §5, FR-PRJ-017).
///
/// Creates `StructureNode {aspect, code, aliases (sorted set), parent, description, order}`, its `order` one past its
/// last sibling's, so a new node comes last among them (`ew_derive::structure_order`). Rejected:
/// the product aspect (the device tree is never a structure node); a parent of another aspect
/// (EW-INV-011, checked here with a message); a sibling (same aspect and parent) with the same code. The
/// parent must exist. Outcome: the new node.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateStructureNode {
    /// The aspect tree.
    #[schemars(with = "AspectS")]
    pub aspect: Aspect,
    /// The atomic code ("J-E-2416").
    #[schemars(with = "IdentS")]
    pub code: Ident,
    /// The parent node of the same aspect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub parent: Option<Id<StructureNode>>,
    /// Import spellings that map to this node.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(with = "Vec<IdentS>")]
    pub aliases: Vec<Ident>,
    /// Description.
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub description: MlText,
}

impl Command for CreateStructureNode {
    const NAME: &'static str = "structure.create_node";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        if self.aspect == Aspect::Product {
            return tx.reject(text!("refusal-structure-product-aspect"));
        }
        let aspect = Open::Known(self.aspect);
        if let Some(parent) = self.parent {
            let parent = tx.require::<StructureNode>(parent)?;
            if parent.aspect != aspect {
                return tx.reject(text!("refusal-structure-parent-aspect"));
            }
        }
        let clash = tx
            .iter::<StructureNode>()
            .iter()
            .any(|n| n.aspect == aspect && n.parent == self.parent && n.code == self.code);
        if clash {
            return tx.reject(text!("refusal-structure-code-used", self.code.as_str()));
        }
        let next_order = tx
            .iter::<StructureNode>()
            .iter()
            .filter(|n| n.aspect == aspect && n.parent == self.parent)
            .filter_map(|n| n.order.checked_add(1))
            .max()
            .unwrap_or(0);
        let id: Id<StructureNode> = tx.mint();
        tx.insert(StructureNode {
            id,
            v: 1,
            aspect,
            code: self.code.clone(),
            aliases: Set::from(self.aliases.clone()),
            parent: self.parent,
            description: self.description.clone(),
            order: next_order,
            source_ref: None,
            extra: Extra::new(),
        })?;
        Ok(Outcome::primary((Kind::StructureNode, id.cast())))
    }
}

/// `structure.move_node`: reparents or reorders a structure node within its aspect tree.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveStructureNode {
    /// The structure node to move.
    #[schemars(with = "UuidS")]
    pub node: Id<StructureNode>,
    /// The new parent of the same aspect (`null` for top level).
    #[serde(default)]
    #[schemars(with = "Option<UuidS>")]
    pub parent: Option<Id<StructureNode>>,
    /// New 0-based position among the target parent's children (defaults to appending at the end).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
}

impl Command for MoveStructureNode {
    const NAME: &'static str = "structure.move_node";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn cost(&self, model: &Model) -> Cost {
        match model.delete_plan(&(Kind::StructureNode, self.node.cast())) {
            Err(ModelError::Referenced { .. }) => Cost::Bulk,
            _ => Cost::Interactive,
        }
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let node = tx.require::<StructureNode>(self.node)?;
        if let Some(parent_id) = self.parent {
            let parent = tx.require::<StructureNode>(parent_id)?;
            if parent.aspect != node.aspect {
                return tx.reject(text!("refusal-structure-move-aspect"));
            }
            let mut cur = Some(parent_id);
            let mut steps = 0usize;
            let limit = tx.iter::<StructureNode>().len() + 1;
            while let Some(id) = cur {
                if id == self.node {
                    return tx.reject(text!("refusal-structure-move-cycle"));
                }
                steps += 1;
                if steps > limit {
                    break;
                }
                cur = tx.get::<StructureNode>(id).and_then(|n| n.parent);
            }
        }
        let clash = tx.iter::<StructureNode>().iter().any(|n| {
            n.id != self.node && n.aspect == node.aspect && n.parent == self.parent && n.code == node.code
        });
        if clash {
            return tx.reject(text!("refusal-structure-code-used", node.code.as_str()));
        }
        let mut siblings: Vec<_> = tx
            .iter::<StructureNode>()
            .into_iter()
            .filter(|n| n.id != self.node && n.aspect == node.aspect && n.parent == self.parent)
            .collect();
        siblings.sort_by(|a, b| {
            a.order
                .cmp(&b.order)
                .then_with(|| natural_key(a.code.as_str()).cmp(&natural_key(b.code.as_str())))
                .then_with(|| a.id.cmp(&b.id))
        });
        let insert_at = self
            .order
            .map_or(siblings.len(), |o| (o as usize).min(siblings.len()));
        let mut ordered_ids: Vec<Id<StructureNode>> = siblings.into_iter().map(|n| n.id).collect();
        ordered_ids.insert(insert_at, self.node);
        for (idx, id) in ordered_ids.into_iter().enumerate() {
            let new_order = u32::try_from(idx).unwrap_or(u32::MAX);
            if id == self.node {
                let target_parent = self.parent;
                tx.update::<StructureNode>(id, |n| {
                    n.parent = target_parent;
                    n.order = new_order;
                })?;
            } else if tx.get::<StructureNode>(id).is_some_and(|n| n.order != new_order) {
                tx.update::<StructureNode>(id, |n| n.order = new_order)?;
            }
        }
        Ok(Outcome::primary((Kind::StructureNode, self.node.cast())))
    }
}

fn default_true() -> bool {
    true
}

/// `structure.merge_nodes` (FR-PRJ-018): merges `from` into `into` within the same aspect, rewiring all
/// children, sections, pages, devices, structure boxes, external references, any layout space and the project's
/// estimated lengths, then deletes `from`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MergeStructureNodes {
    /// The node to merge away (deleted).
    #[schemars(with = "UuidS")]
    pub from: Id<StructureNode>,
    /// The surviving node of the same aspect.
    #[schemars(with = "UuidS")]
    pub into: Id<StructureNode>,
    /// Preserve `from.code` (and its aliases) in `into.aliases` (default `true`).
    #[serde(default = "default_true")]
    pub keep_alias: bool,
}

impl Command for MergeStructureNodes {
    const NAME: &'static str = "structure.merge_nodes";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME).bulk()
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let notices = rewire_structure_node(tx, self.from, self.into, self.keep_alias)?;
        tx.delete((Kind::StructureNode, self.from.cast()))?;
        Ok(Outcome {
            notices,
            ..Outcome::primary((Kind::StructureNode, self.into.cast()))
        })
    }
}

/// How [`DeleteStructureNode`] handles a node that has children or references.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeleteNodeMode {
    /// Refuse if the node has children or any reference.
    #[default]
    FailIfUsed,
    /// Reassign all children and references to another node of the same aspect.
    ReassignTo(#[schemars(with = "UuidS")] Id<StructureNode>),
    /// Clear all references (optionally deleting descendant nodes).
    ClearReferences {
        /// Delete descendant nodes as well; otherwise reparent direct children to this node's parent.
        #[serde(default)]
        delete_children: bool,
    },
}

/// `structure.delete_node`: safely deletes a structure node, optionally reassigning or clearing references.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteStructureNode {
    /// The structure node to delete.
    #[schemars(with = "UuidS")]
    pub node: Id<StructureNode>,
    /// How to handle children and references.
    #[serde(default)]
    pub mode: DeleteNodeMode,
}

impl Command for DeleteStructureNode {
    const NAME: &'static str = "structure.delete_node";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn cost(&self, model: &Model) -> Cost {
        match self.mode {
            DeleteNodeMode::FailIfUsed => Cost::Interactive,
            DeleteNodeMode::ReassignTo(_) | DeleteNodeMode::ClearReferences { .. } => {
                match model.delete_plan(&(Kind::StructureNode, self.node.cast())) {
                    Err(ModelError::Referenced { .. }) => Cost::Bulk,
                    _ => Cost::Interactive,
                }
            }
        }
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let node = tx.require::<StructureNode>(self.node)?;
        let mut outcome = Outcome::default();
        match self.mode {
            DeleteNodeMode::FailIfUsed => {
                if node_is_used(tx, self.node) {
                    return tx.reject(text!("refusal-structure-delete-used", node.code.as_str()));
                }
                tx.delete((Kind::StructureNode, self.node.cast()))?;
            }
            DeleteNodeMode::ReassignTo(target) => {
                outcome.notices = rewire_structure_node(tx, self.node, target, false)?;
                tx.delete((Kind::StructureNode, self.node.cast()))?;
            }
            DeleteNodeMode::ClearReferences { delete_children } => {
                let mut to_delete = Vec::new();
                if delete_children {
                    collect_subtree_bottom_up(tx, self.node, &mut to_delete);
                } else {
                    let children: Vec<_> = tx
                        .iter::<StructureNode>()
                        .into_iter()
                        .filter(|n| n.parent == Some(self.node))
                        .collect();
                    let siblings: Vec<_> = tx
                        .iter::<StructureNode>()
                        .into_iter()
                        .filter(|n| n.id != self.node && n.aspect == node.aspect && n.parent == node.parent)
                        .collect();
                    for child in &children {
                        if siblings.iter().any(|s| s.code == child.code) {
                            return tx
                                .reject(text!("refusal-structure-merge-child-clash", child.code.as_str()));
                        }
                    }
                    for child in children {
                        let new_parent = node.parent;
                        tx.update::<StructureNode>(child.id, |c| c.parent = new_parent)?;
                    }
                    to_delete.push(self.node);
                }
                let deleted_set: std::collections::BTreeSet<Id<StructureNode>> =
                    to_delete.iter().copied().collect();
                for space in tx.iter::<LayoutSpace>() {
                    if deleted_set.contains(&space.location) {
                        let loc_code = tx
                            .get::<StructureNode>(space.location)
                            .map_or_else(|| node.code.as_str().to_owned(), |n| n.code.as_str().to_owned());
                        return tx.reject(text!("refusal-structure-delete-has-layout", loc_code));
                    }
                }
                clear_slot_refs(tx, &deleted_set)?;
                let keys: Vec<AnyKey> = to_delete
                    .into_iter()
                    .map(|id| (Kind::StructureNode, id.cast()))
                    .collect();
                tx.delete_many(&keys)?;
            }
        }
        Ok(outcome)
    }
}

fn node_is_used(tx: &TxBuilder<'_>, id: Id<StructureNode>) -> bool {
    let slot_has = |a: &StructureAssignment| {
        a.slots()
            .iter()
            .any(|(_, _, s)| matches!(s, Some(Slot::Node(n)) if *n == id))
    };
    tx.iter::<StructureNode>().iter().any(|n| n.parent == Some(id))
        || tx.iter::<Section>().iter().any(|s| slot_has(&s.structure))
        || tx.iter::<Page>().iter().any(|p| slot_has(&p.structure))
        || tx.iter::<Device>().iter().any(|d| slot_has(&d.structure))
        || tx.iter::<StructureBox>().iter().any(|b| slot_has(&b.assigns))
        || tx.iter::<ExternalRef>().iter().any(|e| e.location == Some(id))
        || tx.iter::<LayoutSpace>().iter().any(|l| l.location == id)
}

fn collect_subtree_bottom_up(tx: &TxBuilder<'_>, root: Id<StructureNode>, out: &mut Vec<Id<StructureNode>>) {
    let children: Vec<Id<StructureNode>> = tx
        .iter::<StructureNode>()
        .into_iter()
        .filter(|n| n.parent == Some(root))
        .map(|n| n.id)
        .collect();
    for child in children {
        if child != root && !out.contains(&child) {
            collect_subtree_bottom_up(tx, child, out);
        }
    }
    if !out.contains(&root) {
        out.push(root);
    }
}

fn rewrite_slots(a: &mut StructureAssignment, mut f: impl FnMut(&mut Option<Slot>) -> bool) -> bool {
    let mut changed = false;
    for slot in [
        &mut a.functional_assignment,
        &mut a.function,
        &mut a.installation_site,
        &mut a.location,
        &mut a.document_kind,
        &mut a.user_defined,
        &mut a.type_,
    ] {
        if f(slot) {
            changed = true;
        }
    }
    changed
}

fn rewrite_structure_refs(
    tx: &mut TxBuilder<'_>,
    mut rewrite_assign: impl FnMut(&mut StructureAssignment) -> bool,
    mut rewrite_ext_loc: impl FnMut(&mut Option<Id<StructureNode>>) -> bool,
) -> Result<(), CmdError> {
    for s in tx.iter::<Section>() {
        let mut a = s.structure.clone();
        if rewrite_assign(&mut a) {
            tx.update::<Section>(s.id, |r| r.structure = a)?;
        }
    }
    for p in tx.iter::<Page>() {
        let mut a = p.structure.clone();
        if rewrite_assign(&mut a) {
            tx.update::<Page>(p.id, |r| r.structure = a)?;
        }
    }
    for d in tx.iter::<Device>() {
        let mut a = d.structure.clone();
        if rewrite_assign(&mut a) {
            tx.update::<Device>(d.id, |r| r.structure = a)?;
        }
    }
    for b in tx.iter::<StructureBox>() {
        let mut a = b.assigns.clone();
        if rewrite_assign(&mut a) {
            tx.update::<StructureBox>(b.id, |r| r.assigns = a)?;
        }
    }
    for e in tx.iter::<ExternalRef>() {
        let mut loc = e.location;
        if rewrite_ext_loc(&mut loc) {
            tx.update::<ExternalRef>(e.id, |r| r.location = loc)?;
        }
    }
    Ok(())
}

fn replace_slots(
    a: &mut StructureAssignment,
    from: Id<StructureNode>,
    to: Option<Id<StructureNode>>,
) -> bool {
    rewrite_slots(a, |slot| {
        if matches!(slot, Some(Slot::Node(n)) if *n == from) {
            *slot = to.map(Slot::Node);
            true
        } else {
            false
        }
    })
}

fn clear_slot_refs(
    tx: &mut TxBuilder<'_>,
    deleted: &std::collections::BTreeSet<Id<StructureNode>>,
) -> Result<(), CmdError> {
    rewrite_structure_refs(
        tx,
        |a| {
            rewrite_slots(a, |slot| {
                if let Some(Slot::Node(n)) = slot
                    && deleted.contains(n)
                {
                    *slot = None;
                    true
                } else {
                    false
                }
            })
        },
        |loc| {
            if loc.is_some_and(|l| deleted.contains(&l)) {
                *loc = None;
                true
            } else {
                false
            }
        },
    )
}

/// Moves every reference to `from` onto `into` (a merge, a delete that reassigns); the notices of the estimates moved.
fn rewire_structure_node(
    tx: &mut TxBuilder<'_>,
    from: Id<StructureNode>,
    into: Id<StructureNode>,
    keep_alias: bool,
) -> Result<Vec<Text>, CmdError> {
    if from == into {
        return tx.reject(text!("refusal-structure-merge-same"));
    }
    let from_node = tx.require::<StructureNode>(from)?;
    let into_node = tx.require::<StructureNode>(into)?;
    if from_node.aspect != into_node.aspect {
        return tx.reject(text!("refusal-structure-merge-aspect"));
    }
    let mut cur = into_node.parent;
    let mut steps = 0usize;
    let limit = tx.iter::<StructureNode>().len() + 1;
    while let Some(id) = cur {
        if id == from {
            return tx.reject(text!("refusal-structure-merge-descendant"));
        }
        steps += 1;
        if steps > limit {
            break;
        }
        cur = tx.get::<StructureNode>(id).and_then(|n| n.parent);
    }
    let from_children: Vec<_> = tx
        .iter::<StructureNode>()
        .into_iter()
        .filter(|n| n.parent == Some(from))
        .collect();
    let into_children: Vec<_> = tx
        .iter::<StructureNode>()
        .into_iter()
        .filter(|n| n.parent == Some(into))
        .collect();
    for child in &from_children {
        if into_children.iter().any(|c| c.code == child.code) {
            return tx.reject(text!("refusal-structure-merge-child-clash", child.code.as_str()));
        }
    }
    let spaces = tx.iter::<LayoutSpace>();
    let from_space = spaces.iter().find(|s| s.location == from);
    let into_space = spaces.iter().find(|s| s.location == into);
    if from_space.is_some() && into_space.is_some() {
        return tx.reject(text!("refusal-structure-merge-both-layouts"));
    }
    let mut next_order = into_children
        .iter()
        .filter_map(|n| n.order.checked_add(1))
        .max()
        .unwrap_or(0);
    for child in from_children {
        let ord = next_order;
        next_order = next_order.saturating_add(1);
        tx.update::<StructureNode>(child.id, |c| {
            c.parent = Some(into);
            c.order = ord;
        })?;
    }
    rewrite_structure_refs(
        tx,
        |a| replace_slots(a, from, Some(into)),
        |loc| {
            if *loc == Some(from) {
                *loc = Some(into);
                true
            } else {
                false
            }
        },
    )?;
    if let Some(space) = from_space {
        tx.update::<LayoutSpace>(space.id, |s| s.location = into)?;
    }
    if keep_alias {
        tx.update::<StructureNode>(into, |n| {
            if from_node.code != n.code {
                n.aliases.insert(from_node.code.clone());
            }
            for a in from_node.aliases.iter() {
                if *a != n.code {
                    n.aliases.insert(a.clone());
                }
            }
        })?;
    }
    move_estimates(tx, from, into)
}

/// Moves the project's estimated lengths that name the location `from` onto `into` (doc 11 §2.4): an estimate names its
/// locations without a link (`ew_model::NOT_LINKS`), so the merge follows it here. Where a moved row then names the pair
/// of an earlier row, the earlier row stays and the later one goes, as Fluid settings… holds a pair once. The notices
/// say what moved and which rows went, by their numbers before the merge.
fn move_estimates(
    tx: &mut TxBuilder<'_>,
    from: Id<StructureNode>,
    into: Id<StructureNode>,
) -> Result<Vec<Text>, CmdError> {
    let mut project = (*tx.project()).clone();
    let rows = std::mem::take(&mut project.settings.fluid.estimates);
    if !rows.iter().any(|e| e.a == from || e.b == from) {
        return Ok(Vec::new());
    }
    let base = ew_derive::Q::new(tx.base_model());
    let location = |n: Id<StructureNode>| ew_derive::layout::location_text(&base, n);
    let mut notices = vec![text!(
        "notice-structure-estimates-moved",
        location(from),
        location(into)
    )];
    let mut kept: Vec<(usize, ew_schema::LengthEstimate)> = Vec::new();
    for (row, mut e) in (1usize..).zip(rows) {
        for end in [&mut e.a, &mut e.b] {
            if *end == from {
                *end = into;
            }
        }
        match kept.iter().find(|(_, k)| super::settings::same_pair(k, &e)) {
            Some((first, _)) => notices.push(text!(
                "notice-structure-estimate-dropped",
                row.to_string(),
                first.to_string()
            )),
            None => kept.push((row, e)),
        }
    }
    project.settings.fluid.estimates = kept.into_iter().map(|(_, e)| e).collect();
    tx.set_project(project)?;
    Ok(notices)
}

/// The folio range `range` of section `section` numbered `number` (`None`: a new one), as `section.create` and
/// `fields.set` of a section's `folio_range` take it: refused in words when it runs backwards, overlaps another
/// section's range, stands out of the sections' order (a section's number and its range stand in the same order as
/// every other section's, doc 03 §6), or leaves a page of the section outside it. What holds a folio in a section: its
/// pages and the first folio of its page-oriented report blocks (a list's pages; an embedded block stands on its page,
/// a legend list after its layout page, and the divider prints the range's own first folio). The refusal names the
/// lowest folio left out.
pub(crate) fn refuse_section_range(
    tx: &TxBuilder<'_>,
    section: Option<Id<Section>>,
    number: u16,
    (from, to): (u32, u32),
) -> Result<(), CmdError> {
    if from > to {
        return tx.reject(text!("refusal-section-range-order"));
    }
    let others: Vec<_> = tx
        .iter::<Section>()
        .into_iter()
        .filter(|o| Some(o.id) != section)
        .collect();
    for other in &others {
        let (a, b) = other.folio_range;
        if from <= b && a <= to {
            return tx.reject(text!(
                "refusal-section-range-overlap",
                from.to_string(),
                to.to_string(),
                other.number.to_string(),
                a.to_string(),
                b.to_string()
            ));
        }
    }
    // The range lies after the last range of the sections numbered before, and before the first of those numbered after;
    // a refusal names the one it does not clear, which says where the range may go.
    let before = others
        .iter()
        .filter(|o| o.number < number)
        .max_by_key(|o| o.folio_range.1)
        .filter(|o| from < o.folio_range.0);
    let after = others
        .iter()
        .filter(|o| o.number > number)
        .min_by_key(|o| o.folio_range.0)
        .filter(|o| from > o.folio_range.0);
    if let Some(o) = before {
        let (a, b) = o.folio_range;
        return tx.reject(text!(
            "refusal-section-range-below-earlier",
            number.to_string(),
            from.to_string(),
            to.to_string(),
            o.number.to_string(),
            a.to_string(),
            b.to_string()
        ));
    }
    if let Some(o) = after {
        let (a, b) = o.folio_range;
        return tx.reject(text!(
            "refusal-section-range-above-later",
            number.to_string(),
            from.to_string(),
            to.to_string(),
            o.number.to_string(),
            a.to_string(),
            b.to_string()
        ));
    }
    let Some(section) = section else {
        return Ok(());
    };
    let pages = super::page::section_pages(tx, Some(section))
        .into_iter()
        .map(|(_, f)| (f.number, super::page::printed_folio(f.number, f.label.as_ref())));
    let blocks = tx
        .iter::<ReportBlock>()
        .iter()
        .filter(|b| b.section == Some(section) && b.embedded.is_none())
        .filter_map(|b| b.first_folio)
        .map(|n| (n, n.to_string()))
        .collect::<Vec<_>>();
    let outside = pages
        .chain(blocks)
        .filter(|(n, _)| !(from..=to).contains(n))
        .min_by_key(|(n, _)| *n);
    if let Some((_, folio)) = outside {
        let number = tx.require::<Section>(section)?.number;
        return tx.reject(text!(
            "refusal-section-range-leaves-page",
            from.to_string(),
            to.to_string(),
            folio,
            number.to_string()
        ));
    }
    Ok(())
}

/// `section.create`: a folio range with a title (doc 03 §6, FR-PAG-008).
///
/// Creates `Section {number, folio_range, title, divider}`. Rejected: a section with the same number; a range that runs
/// backwards, overlaps another section's range or stands out of the sections' number order ([`refuse_section_range`]).
/// Outcome: the new section.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateSection {
    /// Section number.
    pub number: u16,
    /// First and last folio.
    pub folio_range: (u32, u32),
    /// Title.
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub title: MlText,
    /// Whether a divider page is generated.
    #[serde(default)]
    pub divider: bool,
    /// Default structure assignment inherited by pages in this section.
    #[serde(default, skip_serializing_if = "StructureAssignment::is_empty")]
    pub structure: StructureAssignment,
}

impl Command for CreateSection {
    const NAME: &'static str = "section.create";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        crate::commands::structure_box::check_structure_assignment(
            tx,
            Self::NAME,
            "/structure",
            &self.structure,
        )?;
        if tx
            .iter::<Section>()
            .iter()
            .any(|other| other.number == self.number)
        {
            return tx.reject(text!("refusal-section-number-used", self.number.to_string()));
        }
        refuse_section_range(tx, None, self.number, self.folio_range)?;
        let id: Id<Section> = tx.mint();
        tx.insert(Section {
            id,
            v: 1,
            number: self.number,
            folio_range: self.folio_range,
            title: self.title.clone(),
            divider: self.divider,
            source_ref: None,
            structure: self.structure.clone(),
            extra: Extra::new(),
        })?;
        Ok(Outcome::primary((Kind::Section, id.cast())))
    }
}

impl CreateSection {
    /// The section made for a page that a command makes where no section is for it (doc 06 §2.3, "Where a made page
    /// goes"), refused as `section.create` refuses it: its ID and the notice that says so.
    pub(crate) fn make(&self, tx: &mut TxBuilder<'_>) -> Result<(Id<Section>, ew_l10n::Text), CmdError> {
        let made = self.run(tx)?;
        let Some((_, id)) = made.primary else {
            return Err(CmdError::internal("section.create made no section"));
        };
        let (number, first, last) = (
            self.number.to_string(),
            self.folio_range.0.to_string(),
            self.folio_range.1.to_string(),
        );
        let notice = match self.title.neutral_or_first().filter(|t| !t.trim().is_empty()) {
            Some(title) => text!("notice-section-made", number, title, first, last),
            None => text!("notice-section-made-untitled", number, first, last),
        };
        Ok((id.cast(), notice))
    }
}

/// `report_block.create`: a report block (doc 03 §6, doc 09 §2.2).
///
/// Creates a `ReportBlock` with the given members (`manual`, `sort`, `group`, `continuation`, `empty`
/// default). Rejected with a message: a page-oriented block (no `embedded`) without `first_folio`
/// (EW-INV-014): `first_folio` is required unless `embedded` is set; a first folio whose generated pages a page of the
/// section, its divider page included, already holds (see `held_folio`); a `layout_page` on a block that is not a page
/// block of kind `enclosure_legend`, or that names a page of another kind than a panel layout, or a layout page that a
/// legend list follows already (one layout, one legend, doc 12 §5.4: both would print 902.1 …), and a legend list
/// given a first folio or a section. A legend list (`layout_page`) stores neither: its pages are numbered after the
/// layout page and stand in its section (doc 09 §2.2, §3.2). The form copy, the section and the embedding or layout page must exist
/// (else not found). Outcome: the new block.
///
/// **The form from the library**. The block's form is a library item; a project holds it as an embedded
/// copy (doc 05 §13.2). `form_copies`, when given, are the library documents of that item and of its closure (the
/// title-block form a frame names) in the `lib/` JSON form of `library.embed`, each checked by the same rules at
/// `/form_copies/i` (a document of kind form, the copy identity, not a project-local item, the hash of its item,
/// not listed twice); one of them must be `form` (else invalid at `/form`). A copy the project does not hold is
/// embedded in the same transaction, so one undo step removes the block and the copies; a copy of an item it holds
/// in the same version (the same `sha256`) is used as held; another version is rejected ("update from library" is
/// a previewed command of its own, FR-PRT-014). The lookups are structural reads of the transaction,
/// never derived queries.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateReportBlock {
    /// What the block lists.
    pub source: ReportSource,
    /// The report form copy.
    #[schemars(with = "UuidS")]
    pub form: Id<FormDef>,
    /// The section.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub section: Option<Id<Section>>,
    /// The first folio of a page-oriented block.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_folio: Option<u32>,
    /// Title.
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub title: MlText,
    /// Manual inclusions and exclusions.
    #[serde(default, skip_serializing_if = "ManualSelection::is_empty")]
    pub manual: ManualSelection,
    /// Sort keys.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sort: Vec<SortKey>,
    /// Grouping.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<GroupSpec>,
    /// Overflow policy.
    #[serde(default)]
    pub continuation: ContinuationPolicy,
    /// What an empty report prints.
    #[serde(default)]
    pub empty: EmptyPolicy,
    /// Embedding into a drawn page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embedded: Option<EmbedSpec>,
    /// The printed columns of an embedded block (each a column key of the report kind with its relative width);
    /// absent: the kind's own layout.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<ReportColumn>,
    /// The panel layout page a page block of kind `enclosure_legend` lists and follows (doc 09 §2.2): its pages are
    /// numbered after that page and stand in its section, so `first_folio` and `section` are not given with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub layout_page: Option<Id<Page>>,
    /// The library documents of the form and of its closure (`lib/` JSON form, kind form), embedded with the block
    /// where the project does not hold them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub form_copies: Vec<serde_json::Value>,
}

impl CreateReportBlock {
    /// Embeds `form_copies` where the project does not hold the same items (see the type's documentation).
    fn embed_forms(&self, tx: &mut TxBuilder<'_>) -> Result<(), CmdError> {
        let project = tx.project().id.as_uuid();
        let mut copies = Vec::with_capacity(self.form_copies.len());
        let mut seen = std::collections::BTreeSet::new();
        for (i, value) in self.form_copies.iter().enumerate() {
            let at = format!("/form_copies/{i}");
            let (doc, lineage) = crate::commands::library::check_copy(Self::NAME, &at, value, project)?;
            let LibDocument::Form(copy) = doc else {
                return Err(CmdError::invalid_params(
                    Self::NAME,
                    at,
                    text!("refusal-report-block-not-form"),
                ));
            };
            if !seen.insert(lineage.id) {
                return Err(CmdError::invalid_params(
                    Self::NAME,
                    at,
                    text!("refusal-params-item-twice"),
                ));
            }
            copies.push((copy, lineage.item));
        }
        if !copies.iter().any(|(c, _)| c.id == self.form) {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/form",
                text!("refusal-report-block-form-not-given", self.form.to_string()),
            ));
        }
        for (copy, _) in copies {
            match tx.get::<LibCopy<FormDef>>(copy.id) {
                Some(held) if held.sha256 == copy.sha256 => {}
                Some(_) => {
                    return tx.reject(text!("refusal-report-block-form-version"));
                }
                None => {
                    tx.insert(copy)?;
                }
            }
        }
        Ok(())
    }
}

/// The printed folio of a page of `section` that the generated pages of a page-oriented block from `first` on would
/// take (as `page.create` keeps a folio free): a page of folio `first`, with sub-page continuation
/// one of `<first>.<k>`, the section's divider page when `first` is the first folio of a section with a divider
/// (FR-PAG-009), or the first folio of another page-oriented block of the section than `own` (the block
/// itself when it is edited). `None` when it is free.
pub(super) fn held_folio(
    tx: &TxBuilder<'_>,
    section: Option<Id<Section>>,
    first: u32,
    continuation: &ContinuationPolicy,
    own: Option<Id<ReportBlock>>,
) -> Option<String> {
    let head = first.to_string();
    let generated = |printed: &str| {
        printed == head
            || (*continuation == ContinuationPolicy::SubPage
                && printed
                    .strip_prefix(&head)
                    .is_some_and(|rest| rest.starts_with('.')))
    };
    let page = super::page::section_pages(tx, section)
        .into_iter()
        .map(|(_, f)| super::page::printed_folio(f.number, f.label.as_ref()))
        .find(|printed| generated(printed));
    let divider = section
        .and_then(|s| tx.get::<Section>(s))
        .is_some_and(|s| s.divider && s.folio_range.0 == first);
    page.or_else(|| divider.then(|| head.clone())).or_else(|| {
        tx.iter::<ReportBlock>()
            .iter()
            .any(|b| {
                Some(b.id) != own
                    && b.section == section
                    && b.embedded.is_none()
                    && b.layout_page.is_none()
                    && b.first_folio == Some(first)
            })
            .then_some(head.clone())
    })
}

impl Command for CreateReportBlock {
    const NAME: &'static str = "report_block.create";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        // A legend list follows its layout page: its pages are numbered after that page, in its section.
        let layout = match self.layout_page {
            Some(page) => {
                let p = tx.require::<Page>(page)?;
                let legend = matches!(self.source, ReportSource::Kind(ReportKind::EnclosureLegend));
                if !legend || self.embedded.is_some() || p.kind != PageType::PanelLayout {
                    return tx.reject(text!("refusal-report-block-layout-page"));
                }
                if self.first_folio.is_some() || self.section.is_some() {
                    return tx.reject(text!("refusal-report-block-legend-folio"));
                }
                // One plate, one legend (doc 12 §5.4): a legend follows the first layout page of its plate, so a
                // second list of the plate, from this page or another that shows it, would print the first one's
                // folios.
                let plate = shown_surface(tx, page);
                if tx.iter::<ReportBlock>().iter().any(|b| {
                    b.layout_page.is_some_and(|other| {
                        other == page || (plate.is_some() && shown_surface(tx, other) == plate)
                    })
                }) {
                    let folio = super::page::printed_folio(p.folio.number, p.folio.label.as_ref());
                    return tx.reject(text!("refusal-report-block-legend-taken", folio));
                }
                Some(page)
            }
            None => None,
        };
        let (first_folio, section) = (self.first_folio, self.section);
        if self.embedded.is_none() && layout.is_none() && first_folio.is_none() {
            return tx.reject(text!("refusal-report-block-first-folio"));
        }
        if !self.form_copies.is_empty() {
            self.embed_forms(tx)?;
        }
        tx.require::<LibCopy<FormDef>>(self.form)?;
        if let Some(section) = section {
            tx.require::<Section>(section)?;
        }
        if let Some(embed) = &self.embedded {
            tx.require::<Page>(embed.page)?;
        }
        if let (None, None, Some(first)) = (&self.embedded, layout, first_folio) {
            if let Some(held) = held_folio(tx, section, first, &self.continuation, None) {
                return tx.reject(text!("refusal-page-create-exists", held));
            }
        }
        let id: Id<ReportBlock> = tx.mint();
        tx.insert(ReportBlock {
            id,
            v: 1,
            source: self.source.clone(),
            manual: self.manual.clone(),
            sort: self.sort.clone(),
            group: self.group.clone(),
            form: self.form,
            section,
            first_folio,
            continuation: self.continuation.clone(),
            title: self.title.clone(),
            empty: self.empty.clone(),
            embedded: self.embedded.clone(),
            source_ref: None,
            extra: Extra::new(),
            columns: self.columns.clone(),
            caption: Default::default(),
            legend: Default::default(),
            added_rows: Vec::new(),
            layout_page: self.layout_page,
        })?;
        Ok(Outcome::primary((Kind::ReportBlock, id.cast())))
    }
}

/// The plate a panel page shows: the surface of its first view by ID, as the page draws it.
fn shown_surface(tx: &TxBuilder<'_>, page: Id<Page>) -> Option<Id<ew_schema::MountingSurface>> {
    let mut items: Vec<_> = tx.page_items_on_page(page).into_iter().collect();
    items.sort();
    items.into_iter().find_map(|id| {
        let item = tx.get::<ew_schema::PageItem>(id)?;
        match &item.kind {
            ew_schema::PageItemKind::SurfaceView(v) => Some(v.surface),
            _ => None,
        }
    })
}

/// Rejects the node `id` unless it stands and is a location.
fn require_location(tx: &TxBuilder<'_>, id: Id<StructureNode>) -> Result<(), CmdError> {
    let node = tx.require::<StructureNode>(id)?;
    if node.aspect != Open::Known(Aspect::Location) {
        return tx.reject(text!("refusal-external-ref-not-location", node.code.as_str()));
    }
    Ok(())
}

/// `external_ref.create` (`CreateExternalRef`): a point outside the project that an interruption point or
/// a structure box can name (doc 03 §6, FR-XRF-011): a device, and optionally its connection, at a
/// location node, optionally in another project ("JE-N1000-03", connection "L", at +J-E-206).
///
/// Creates `ExternalRef {project, location, device, connection}`, each part only where it is known (doc 06 §3.5: a
/// device or an address alone, a location alone, or nothing for a far end not known). A given location node must exist
/// and be of the location aspect (else rejected). Its fields are edited with `fields.set`; it is named by
/// `ip.place`'s `external`. Outcome: the new reference.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateExternalRef {
    /// The location node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub location: Option<Id<StructureNode>>,
    /// The device there, or an address there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub device: Option<Ident>,
    /// The connection there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub connection: Option<Ident>,
    /// The other project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub project: Option<Ident>,
}

impl Command for CreateExternalRef {
    const NAME: &'static str = "external_ref.create";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        if let Some(location) = self.location {
            require_location(tx, location)?;
        }
        let id: Id<ExternalRef> = tx.mint();
        tx.insert(ExternalRef {
            id,
            v: 1,
            project: self.project.clone(),
            location: self.location,
            device: self.device.clone(),
            connection: self.connection.clone(),
            source_ref: None,
            extra: Extra::new(),
        })?;
        Ok(Outcome::primary((Kind::ExternalRef, id.cast())))
    }
}

/// `ip.supply_in` (`MarkSupplyIn`): the interruption points `points` are where the supply comes into the
/// drawing set from another one (L1, L2, L3, N, PE from another drawing), or signals from another cabinet: each
/// becomes an external point of one external reference, the device (or address) `device` at the location
/// `location_node` or `location`, in one transaction. Either may be left out where it is not known, both for a far end
/// not known (doc 06 §3.5).
///
/// The location is the node `location_node` (of the location aspect, else rejected), else the top-level location coded
/// `location`, made where there is none; the reference is the first of that location and device (each given or not)
/// without a connection or another project, else a new one. The
/// project's supply takes it as its origin (`supply.origin.source`) when the project has a supply without one, or the
/// place of the infeed that stood first before it ([`ew_derive::ProjectSupply`]). With `remove`, the points lose their external reference instead (the node and the reference stay). Nothing is stored
/// that the format did not hold: an external point is `ip.external` naming an `ExternalRef` (doc 03 §6, FR-XRF-012).
/// Rejected: a target that is no interruption point; a starred point (an external point takes no star). Outcome: the
/// reference (none with `remove`).
///
/// **Groups** (`IpSpec::group`): points that stand together print where they come from once. Several points
/// marked at once become one group; one point marked joins the group of a marked point of the same reference in its
/// column on its page at most 20 mm above or below it (with that point a new group when it has none).
/// With `group` and no place: `true` makes the points one group (all marked, from one place, else refused in words),
/// `false` takes them out of their group.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MarkSupplyIn {
    /// The interruption points' functions.
    #[schemars(with = "Vec<UuidS>")]
    pub points: Vec<Id<Function>>,
    /// The code of a location at the top that the points come from, with or without its sign; none where it is not
    /// known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub location: Option<Ident>,
    /// The location the points come from where it stands already, at any depth; it goes before `location`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub location_node: Option<Id<StructureNode>>,
    /// The device there that feeds the points, or an address there; none where it is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub device: Option<Ident>,
    /// Takes the mark off the points.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub remove: bool,
    /// Without a place: groups the points (`true`) or takes them out of their group (`false`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<bool>,
}

impl Command for MarkSupplyIn {
    const NAME: &'static str = "ip.supply_in";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        if self.points.is_empty() {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/points",
                text!("refusal-supply-in-no-point"),
            ));
        }
        for p in &self.points {
            let f = tx.require::<Function>(*p)?;
            let FunctionKind::Ip(ip) = &f.kind else {
                return tx.reject(text!("refusal-supply-in-not-ip"));
            };
            if !self.remove
                && let Some(problem) =
                    crate::commands::connection::star_problem(&ip.direction, ip.star_source, true)
            {
                return tx.reject(text!(
                    "refusal-fields-ip-star",
                    crate::words::interruption_point(tx, *p),
                    problem
                ));
            }
        }
        if self.remove {
            for p in &self.points {
                tx.update::<Function>(*p, |f| {
                    if let FunctionKind::Ip(ip) = &mut f.kind {
                        ip.external = None;
                        ip.group = None;
                    }
                })?;
            }
            return Ok(Outcome::default());
        }
        if let (Some(join), None, None, None) = (self.group, &self.location, self.location_node, &self.device)
        {
            return group_points(tx, &self.points, join);
        }
        let location = Open::Known(Aspect::Location);
        // A code is taken with or without its sign (`+UP` is the node `UP`), validated by `node_code`.
        let code = match &self.location {
            None => None,
            Some(c) => {
                let bare = ew_derive::node_code(Aspect::Location, c.as_str())
                    .map_err(|why| CmdError::invalid_params(Self::NAME, "/location", why))?;
                Some(Ident::from_input(&bare).map_err(|_| {
                    CmdError::invalid_params(Self::NAME, "/location", text!("refusal-ident-empty"))
                })?)
            }
        };
        if let Some(node) = self.location_node {
            require_location(tx, node)?;
        }
        let node = match &code {
            _ if self.location_node.is_some() => self.location_node,
            None => None,
            Some(code) => Some(
                match tx
                    .iter::<StructureNode>()
                    .iter()
                    .find(|n| n.aspect == location && n.parent.is_none() && n.code == *code)
                    .map(|n| n.id)
                {
                    Some(id) => id,
                    None => {
                        let id: Id<StructureNode> = tx.mint();
                        tx.insert(StructureNode {
                            id,
                            v: 1,
                            aspect: location,
                            code: code.clone(),
                            aliases: Set::default(),
                            parent: None,
                            description: MlText::default(),
                            order: 0,
                            source_ref: None,
                            extra: Extra::new(),
                        })?;
                        id
                    }
                },
            ),
        };
        let found = tx
            .iter::<ExternalRef>()
            .iter()
            .find(|x| {
                x.location == node && x.device == self.device && x.connection.is_none() && x.project.is_none()
            })
            .map(|x| x.id);
        let external = match found {
            Some(id) => id,
            None => {
                let id: Id<ExternalRef> = tx.mint();
                tx.insert(ExternalRef {
                    id,
                    v: 1,
                    project: None,
                    location: node,
                    device: self.device.clone(),
                    connection: None,
                    source_ref: None,
                    extra: Extra::new(),
                })?;
                id
            }
        };
        for p in &self.points {
            tx.update::<Function>(*p, |f| {
                // A point that moves to another place leaves its group; one marked again keeps it.
                if let FunctionKind::Ip(ip) = &mut f.kind
                    && ip.external != Some(external)
                {
                    ip.external = Some(external);
                    ip.group = None;
                }
            })?;
        }
        // Several points marked at once are one group (unless they are one already); one point joins the group of a
        // point of the same place that stands with it.
        let groups: std::collections::BTreeSet<Option<u32>> = self
            .points
            .iter()
            .map(|p| supply_of(tx, *p).and_then(|(_, g)| g))
            .collect();
        let one_group = groups.len() == 1 && groups.iter().all(Option::is_some);
        let group = match self.points.as_slice() {
            _ if one_group => None,
            [one] => match neighbour(tx, *one, external) {
                Some((_, Some(g))) => Some((vec![*one], g)),
                Some((other, None)) => Some((vec![*one, other], next_group(tx))),
                None => None,
            },
            many => Some((many.to_vec(), next_group(tx))),
        };
        if let Some((points, g)) = group {
            set_group(tx, &points, Some(g))?;
        }
        // A supply that came in before this one stays the project's.
        let first = (ew_derive::Q::new(tx.base_model()).get::<ew_derive::ProjectSupply>(())).home;
        let now = ew_derive::Q::new(tx.planning_model()?);
        let stands = |x: &Id<ExternalRef>| {
            let of = |f: &Function| matches!(&f.kind, FunctionKind::Ip(ip) if ip.external == Some(*x));
            now.functions().iter().any(|(_, f)| of(f))
        };
        let home = first.filter(stands).unwrap_or(external);
        let mut project = (*tx.project()).clone();
        if let Some(supply) = project.supply.as_mut()
            && supply.origin.as_ref().and_then(|o| o.source).is_none()
        {
            supply
                .origin
                .get_or_insert_with(|| ew_schema::SupplyOrigin {
                    upstream_rating: None,
                    ik_max: None,
                    source: None,
                    extra: Extra::new(),
                })
                .source = Some(home);
            tx.set_project(project)?;
        }
        Ok(Outcome::primary((Kind::ExternalRef, external.cast())))
    }
}

/// The external point `p` (its interruption point's function): its reference and group.
fn supply_of(tx: &TxBuilder<'_>, p: Id<Function>) -> Option<(Id<ExternalRef>, Option<u32>)> {
    match &tx.get::<Function>(p)?.kind {
        FunctionKind::Ip(ip) => Some((ip.external?, ip.group)),
        _ => None,
    }
}

/// The first representation of the function `f`: its page and point.
fn drawn_at(tx: &TxBuilder<'_>, f: Id<Function>) -> Option<(Id<Page>, ew_units::Pt2)> {
    tx.iter::<Representation>()
        .iter()
        .filter(|r| r.functions.contains(&f))
        .map(|r| (r.page, r.pos))
        .min_by_key(|(_, at)| (at.y, at.x))
}

/// The nearest point of the reference `external` in the column of the point `p` on its page, at most
/// [`SUPPLY_GROUP_REACH`] above or below it, with its group.
fn neighbour(
    tx: &TxBuilder<'_>,
    p: Id<Function>,
    external: Id<ExternalRef>,
) -> Option<(Id<Function>, Option<u32>)> {
    let (page, at) = drawn_at(tx, p)?;
    tx.iter::<Function>()
        .iter()
        .filter(|f| f.id != p)
        .filter_map(|f| {
            let (x, group) = supply_of(tx, f.id)?;
            let (other_page, other) = drawn_at(tx, f.id)?;
            let dy = (other.y.0 - at.y.0).abs();
            (x == external && other_page == page && other.x == at.x && dy <= SUPPLY_GROUP_REACH.0)
                .then_some((dy, f.id, group))
        })
        .min_by_key(|(dy, id, _)| (*dy, *id))
        .map(|(_, id, group)| (id, group))
}

/// A group number no point has yet.
fn next_group(tx: &TxBuilder<'_>) -> u32 {
    tx.iter::<Function>()
        .iter()
        .filter_map(|f| match &f.kind {
            FunctionKind::Ip(ip) => ip.group,
            _ => None,
        })
        .max()
        .map_or(1, |g| g.saturating_add(1))
}

/// Sets the group of the points `points`.
fn set_group(tx: &mut TxBuilder<'_>, points: &[Id<Function>], group: Option<u32>) -> Result<(), CmdError> {
    for p in points {
        tx.update::<Function>(*p, |f| {
            if let FunctionKind::Ip(ip) = &mut f.kind {
                ip.group = group;
            }
        })?;
    }
    Ok(())
}

/// `ip.supply_in {group}` without a place (see [`MarkSupplyIn`]): `join` makes the marked points of one place one
/// group, else they leave their groups. A point without the mark, or points from two places, are refused in words.
fn group_points(tx: &mut TxBuilder<'_>, points: &[Id<Function>], join: bool) -> Result<Outcome, CmdError> {
    if !join {
        set_group(tx, points, None)?;
        return Ok(Outcome::default());
    }
    let mut places = std::collections::BTreeSet::new();
    for p in points {
        let Some((x, _)) = supply_of(tx, *p) else {
            return tx.reject(text!(
                "refusal-supply-group-unmarked",
                crate::words::interruption_point(tx, *p)
            ));
        };
        places.insert(x);
    }
    if places.len() > 1 {
        return tx.reject(text!("refusal-supply-group-places"));
    }
    let g = next_group(tx);
    set_group(tx, points, Some(g))?;
    Ok(Outcome::default())
}
