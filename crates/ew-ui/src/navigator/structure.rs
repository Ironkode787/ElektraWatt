// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Structure navigator toolbar, Pages tree mode segmented toggle, and drag-and-drop attachment for
//! sections, pages, structure nodes, and panel layout spaces.

use egui::{Rect, Response, Ui};
use ew_viewmodel::key;
use ew_viewmodel::navigator::NavMode;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{DragSource, ShellModel, ShownRow};
use ew_viewmodel::strings;
use serde_json::json;

use super::PagesDrag;
use crate::app::Event;
use crate::components::{Kind, button, segmented, tokens};
use crate::theme;

/// Section IDs / numbers carried while dragging a section row onto a structure node.
#[derive(Clone, Debug)]
pub(super) struct SectionDrag(pub Vec<String>);

/// Structure node ID and aspect carried while dragging a structure node onto a sibling/parent or aspect root.
#[derive(Clone, Debug)]
pub(super) struct StructureNodeDrag {
    pub id: String,
    pub aspect: String,
}

/// Panel `LayoutSpace` ID carried while dragging a panel layout row onto a Location (`+`) node.
#[derive(Clone, Debug)]
pub(super) struct LayoutSpaceDrag(pub String);

/// Renders the `Structure` pane toolbar (`+ Function (=)`, `+ Location (+)`, `More aspects`).
pub(super) fn structure_toolbar(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
    let t = tokens(ui);
    let free = ui.available_rect_before_wrap();
    let strip = Rect::from_min_size(free.min, egui::vec2(free.width(), t.size_control))
        .shrink2(egui::vec2(t.space_4, 0.0));
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(strip)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.set_min_size(strip.size());
            ui.spacing_mut().item_spacing.x = t.space_2;

            let new_reason = ew_viewmodel::command_bar::action_button(shell, "structure.new")
                .and_then(|b| (!b.enabled).then_some(b.reason).flatten());

            if button(
                ui,
                Kind::Subtle,
                strings::text(key!("structure-tb-new-function")),
                new_reason.as_deref(),
                0.0,
            )
            .clicked()
            {
                events.push(Event::Action("structure.new", json!({ "kind": "function" })));
            }

            if button(
                ui,
                Kind::Subtle,
                strings::text(key!("structure-tb-new-location")),
                new_reason.as_deref(),
                0.0,
            )
            .clicked()
            {
                events.push(Event::Action("structure.new", json!({ "kind": "location" })));
            }

            let more_reason = ew_viewmodel::command_bar::action_button(shell, "structure.more_aspects")
                .and_then(|b| (!b.enabled).then_some(b.reason).flatten());
            let active = shell.structure_show_all_aspects();
            let more_kind = if active { Kind::Secondary } else { Kind::Subtle };
            let more_label = strings::text(key!("structure-tb-more-aspects"));
            let resp = button(ui, more_kind, more_label, more_reason.as_deref(), 0.0);
            let enabled = more_reason.is_none();
            let owned = more_label.to_owned();
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, active, &owned));
            if resp.clicked() {
                events.push(Event::Action("structure.more_aspects", json!({ "on": !active })));
            }
        },
    );
    ui.add_space(t.space_2);
}

/// Renders the `Pages` pane mode segmented toggle (`Sections | Structure | Flat`).
pub(super) fn pages_mode_toggle(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
    if !shell.has_project() {
        return;
    }
    let t = tokens(ui);
    let free = ui.available_rect_before_wrap();
    let track = Rect::from_min_size(free.min, egui::vec2(free.width(), t.size_control))
        .shrink2(egui::vec2(t.space_4, 0.0));
    let labels = [
        strings::text(key!("pages-mode-section")),
        strings::text(key!("pages-mode-structure")),
        strings::text(key!("pages-mode-flat")),
    ];
    let modes = [NavMode::Section, NavMode::Structure, NavMode::Flat];
    let current = shell.navigator().mode;
    let chosen = modes.iter().position(|m| *m == current).unwrap_or(0);
    let list_id = ui.scope_id().with("pages-mode-segmented");
    if let Some(next) = segmented(
        ui,
        track,
        list_id,
        strings::text(key!("action-pages-mode")),
        &labels,
        chosen,
    ) && let Some(mode) = modes.get(next)
    {
        events.push(Event::Action("pages.mode", json!({ "mode": mode.word() })));
    }
    ui.allocate_space(egui::vec2(free.width(), t.size_control + t.space_2));
}

/// Attaches drag payloads for structure-related navigator rows (`Section`, `StructureNode`, `LayoutSpace`).
pub(super) fn set_drag_payload(row: &ShownRow, visible: &[ShownRow], response: &Response) {
    match &row.drag {
        Some(DragSource::Section(id)) => {
            let ids: Vec<String> = if row.marked {
                visible
                    .iter()
                    .filter(|r| r.marked)
                    .filter_map(|r| match &r.drag {
                        Some(DragSource::Section(s)) => Some(s.clone()),
                        _ => None,
                    })
                    .collect()
            } else {
                vec![id.clone()]
            };
            response.dnd_set_drag_payload(SectionDrag(ids));
        }
        Some(DragSource::StructureNode { id, aspect }) => {
            response.dnd_set_drag_payload(StructureNodeDrag {
                id: id.clone(),
                aspect: aspect.clone(),
            });
        }
        Some(DragSource::LayoutSpace(id)) => {
            response.dnd_set_drag_payload(LayoutSpaceDrag(id.clone()));
        }
        _ => {}
    }
}

/// Target node / bucket described by a row that can receive structure drops.
#[derive(Debug, PartialEq, Eq)]
enum DropSlot {
    /// An assigned node (`aspect`, `node_token`).
    Node { aspect: String, node: String },
    /// An unassigned bucket (`aspect`).
    Unassigned { aspect: String },
    /// An aspect root (`aspect`), accepting `StructureNodeDrag` to re-parent to root.
    AspectRoot { aspect: String },
}

/// The drop slot of a `Project structure` row from its hierarchical key (`aspect:function`,
/// `aspect:function/unassigned:function`, `aspect:function/structure_node:<uuid>/…`) and what a drag of it carries:
/// only the top-level `aspect:` row is an aspect root, and only an `unassigned:` last segment is the bucket.
fn structure_drop_slot(key: &str, drag: Option<&DragSource>) -> Option<DropSlot> {
    if let Some(a) = key.strip_prefix("aspect:").filter(|a| !a.contains('/')) {
        let a = a.split('#').next().unwrap_or(a);
        return Some(DropSlot::AspectRoot { aspect: a.to_owned() });
    }
    let last = key.rsplit('/').next().unwrap_or(key);
    if let Some(a) = last.strip_prefix("unassigned:") {
        let a = a.split('#').next().unwrap_or(a);
        return Some(DropSlot::Unassigned { aspect: a.to_owned() });
    }
    if last.starts_with("structure_node:")
        && let Some(DragSource::StructureNode { id, aspect }) = drag
    {
        return Some(DropSlot::Node {
            aspect: aspect.clone(),
            node: id.clone(),
        });
    }
    None
}

fn row_drop_slot(kind: NavKind, pages: bool, shell: &ShellModel, row: &ShownRow) -> Option<DropSlot> {
    if kind == NavKind::Structure {
        return structure_drop_slot(&row.key, row.drag.as_ref());
    }
    if pages && shell.navigator().mode == NavMode::Structure {
        if row.role == "function" {
            let token = row.key.rsplit('/').next()?.strip_prefix("f:")?;
            return if token == "-" {
                Some(DropSlot::Unassigned {
                    aspect: "function".to_owned(),
                })
            } else {
                Some(DropSlot::Node {
                    aspect: "function".to_owned(),
                    node: token.to_owned(),
                })
            };
        }
        if row.role == "location" {
            let token = row.key.rsplit('/').next()?.strip_prefix("l:")?;
            return if token == "-" {
                Some(DropSlot::Unassigned {
                    aspect: "location".to_owned(),
                })
            } else {
                Some(DropSlot::Node {
                    aspect: "location".to_owned(),
                    node: token.to_owned(),
                })
            };
        }
    }
    None
}

fn accepts_active_drag(ctx: &egui::Context, slot: &DropSlot) -> bool {
    if !egui::DragAndDrop::has_any_payload(ctx) {
        return false;
    }
    let has_pages = egui::DragAndDrop::payload::<PagesDrag>(ctx).is_some();
    let has_sections = egui::DragAndDrop::payload::<SectionDrag>(ctx).is_some();
    let node_drag = egui::DragAndDrop::payload::<StructureNodeDrag>(ctx);
    let has_layout = egui::DragAndDrop::payload::<LayoutSpaceDrag>(ctx).is_some();
    match slot {
        DropSlot::AspectRoot { aspect } => node_drag.is_some_and(|d| d.aspect == *aspect),
        DropSlot::Unassigned { .. } => has_pages || has_sections,
        DropSlot::Node { aspect, node } => {
            has_pages
                || has_sections
                || node_drag.is_some_and(|d| d.aspect == *aspect && d.id != *node)
                || (aspect == "location" && has_layout)
        }
    }
}

/// Paints an accent drop-target highlight behind a structure row when a compatible drag hovers it.
pub(super) fn paint_drop_highlight(
    ui: &Ui,
    kind: NavKind,
    pages: bool,
    shell: &ShellModel,
    row: &ShownRow,
    rect: Rect,
) {
    if !shell.is_writable() {
        return;
    }
    let Some(slot) = row_drop_slot(kind, pages, shell, row) else {
        return;
    };
    if ui.rect_contains_pointer(rect) && accepts_active_drag(ui.ctx(), &slot) {
        let t = tokens(ui);
        ui.painter()
            .rect_filled(rect, theme::radius(t.radius_sm), t.accent_subtle.color32());
        ui.painter().rect_stroke(
            rect,
            theme::radius(t.radius_sm),
            theme::stroke(t.border_width, t.accent),
            egui::StrokeKind::Inside,
        );
    }
}

/// Handles a drag-and-drop release onto a structure node, aspect root, or unassigned bucket. Returns `true` when
/// handled so generic `Pages` reorder does not hijack `NavMode::Structure` drops.
pub(super) fn handle_drop(
    kind: NavKind,
    pages: bool,
    shell: &ShellModel,
    row: &ShownRow,
    response: &Response,
    events: &mut Vec<Event>,
) -> bool {
    let Some(slot) = row_drop_slot(kind, pages, shell, row) else {
        return false;
    };
    if let Some(payload) = response.dnd_release_payload::<PagesDrag>() {
        let target_ids = payload.0.join(",");
        match &slot {
            DropSlot::Node { aspect, node } => {
                events.push(Event::Action(
                    "structure.assign",
                    json!({
                        "target_kind": "page",
                        "target_ids": target_ids,
                        "aspect": aspect,
                        "node": node,
                    }),
                ));
                return true;
            }
            DropSlot::Unassigned { aspect } => {
                events.push(Event::Action(
                    "structure.assign",
                    json!({
                        "target_kind": "page",
                        "target_ids": target_ids,
                        "aspect": aspect,
                        "node": "__none__",
                    }),
                ));
                return true;
            }
            DropSlot::AspectRoot { .. } => {}
        }
    }
    if let Some(payload) = response.dnd_release_payload::<SectionDrag>() {
        let target_ids = payload.0.join(",");
        match &slot {
            DropSlot::Node { aspect, node } => {
                events.push(Event::Action(
                    "structure.assign",
                    json!({
                        "target_kind": "section",
                        "target_ids": target_ids,
                        "aspect": aspect,
                        "node": node,
                    }),
                ));
                return true;
            }
            DropSlot::Unassigned { aspect } => {
                events.push(Event::Action(
                    "structure.assign",
                    json!({
                        "target_kind": "section",
                        "target_ids": target_ids,
                        "aspect": aspect,
                        "node": "",
                    }),
                ));
                return true;
            }
            DropSlot::AspectRoot { .. } => {}
        }
    }
    if let Some(payload) = response.dnd_release_payload::<StructureNodeDrag>() {
        match &slot {
            DropSlot::AspectRoot { aspect } if payload.aspect == *aspect => {
                events.push(Event::Action(
                    "structure.move_node",
                    json!({
                        "node": payload.id,
                        "parent": "",
                    }),
                ));
                return true;
            }
            DropSlot::Node { aspect, node } if payload.aspect == *aspect && payload.id != *node => {
                events.push(Event::Action(
                    "structure.move_node",
                    json!({
                        "node": payload.id,
                        "parent": node,
                    }),
                ));
                return true;
            }
            _ => {}
        }
    }
    if let Some(payload) = response.dnd_release_payload::<LayoutSpaceDrag>()
        && let DropSlot::Node { aspect, node } = &slot
        && aspect == "location"
    {
        events.push(Event::Action(
            "structure.move_layout",
            json!({
                "space": payload.0,
                "location": node,
            }),
        ));
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "00000000-0000-0000-0000-00000000000a";

    fn node_drag() -> DragSource {
        DragSource::StructureNode {
            id: ID.to_owned(),
            aspect: "function".to_owned(),
        }
    }

    #[test]
    fn only_the_top_level_aspect_row_is_an_aspect_root() {
        assert_eq!(
            structure_drop_slot("aspect:function", None),
            Some(DropSlot::AspectRoot {
                aspect: "function".to_owned()
            })
        );
        assert_eq!(
            structure_drop_slot(
                &format!("aspect:function/structure_node:{ID}"),
                Some(&node_drag())
            ),
            Some(DropSlot::Node {
                aspect: "function".to_owned(),
                node: ID.to_owned()
            })
        );
        assert_eq!(
            structure_drop_slot(
                &format!("aspect:function/structure_node:{ID}/structure_node:{ID}"),
                Some(&node_drag())
            ),
            Some(DropSlot::Node {
                aspect: "function".to_owned(),
                node: ID.to_owned()
            })
        );
    }

    #[test]
    fn the_unassigned_bucket_is_its_last_segment() {
        assert_eq!(
            structure_drop_slot("aspect:function/unassigned:function", None),
            Some(DropSlot::Unassigned {
                aspect: "function".to_owned()
            })
        );
        assert_eq!(
            structure_drop_slot("aspect:location/unassigned:location", None),
            Some(DropSlot::Unassigned {
                aspect: "location".to_owned()
            })
        );
    }

    #[test]
    fn sections_pages_and_layouts_are_no_drop_slots() {
        for key in [
            format!("aspect:function/structure_node:{ID}/section:{ID}"),
            format!("aspect:function/structure_node:{ID}/page:{ID}"),
            format!("aspect:location/structure_node:{ID}/layout:{ID}"),
            format!("aspect:function/unassigned:function/page:{ID}"),
            format!("aspect:function/unassigned:function/section:{ID}"),
        ] {
            assert_eq!(structure_drop_slot(&key, None), None, "{key}");
        }
    }
}
