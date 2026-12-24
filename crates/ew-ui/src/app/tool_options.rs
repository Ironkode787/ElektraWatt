// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tool options card over the page view (doc 16a §5.5): the fields of the tools that have them.

use super::*;
use crate::fields::field_id;
use ew_viewmodel::shell::typed::Field;

impl App {
    /// The tool options card at the page view's top left: the fields of the IP tool,
    /// the Text tool's binding, the Wire marker's fields and the Structure box's style and fields,
    /// which the removed tool strip held, the Tube tool's Line kind and Tube, and the layout place options. Shown only while one of those
    /// tools runs (or Select drags a placement); returns the card's frame (the canvas chips keep off it).
    pub(super) fn tool_options(
        &mut self,
        ctx: &egui::Context,
        pane: egui::Rect,
        events: &mut Vec<Event>,
    ) -> Option<(egui::Rect, bool)> {
        let tool = self.shell.tool().name();
        let (ip, text, marker, structure_box) = (
            tool == "ip",
            tool == "text",
            tool == "marker",
            tool == "structure_box",
        );
        // The name is the first thing the interruption point tool takes when it is chosen from the bar or a menu:
        // the pointer is off the sheet then, and what is typed next is the point's name. (It would go to the canvas,
        // where the letters were lost and Enter placed a point at the grid cursor.)
        // Chosen by its key with the pointer on the sheet (or with no pointer in the window), the keys stay with the
        // tool, so D turns the direction.
        // Noted every frame (noted only while the tool ran, so the tool chosen a second time kept the keys
        // from the name).
        let ip_focus = crate::components::opened(ctx, egui::Id::unique("ip-fields-opened"), ip.then_some(()))
            && ctx.pointer_latest_pos().is_some_and(|p| !pane.contains(p));
        // The layout place tool, or a placement dragged by Select.
        let layout = self
            .shell
            .layout_options_shown()
            .then(|| self.shell.layout_card_options());
        // Where the floating thing stands (a device, a placement, a cable's gland) or where a rail/duct starts or
        // ends, its measures typed on the card (doc 12-3d §12.7); a digit, a minus or a decimal sign typed on the page
        // starts the primary measure.
        let place = self.shell.layout_place_card();
        // Draw rail's and Draw duct's part, grid step, duct size, and precision coordinates.
        let draw = self
            .shell
            .draw_card()
            .map(|card| (card, self.shell.layout_options().grid_mm));
        // A valve terminal's part made in a range asks its count while it hangs on the pointer (doc 11 §3.2 rule 2).
        let positions = self.shell.positions_card();
        let start = (place.is_some() || draw.is_some() || positions.is_some())
            .then_some(())
            .filter(|_| {
                !ctx.text_edit_focused()
                    && matches!(self.shell.focus(), Some(ew_viewmodel::shell::Focus::Canvas(_)))
            })
            .and_then(|()| {
                ctx.input_mut(|i| {
                    let at = i.events.iter().position(|e| {
                        matches!(e, egui::Event::Text(t)
                            if t.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '.' | ',')))
                    })?;
                    match i.events.remove(at) {
                        egui::Event::Text(t) => Some(t),
                        _ => None,
                    }
                })
            });
        let place_start = place.as_ref().and(start.clone());
        let draw_start = draw.as_ref().and(start.clone());
        let positions_start = positions.as_ref().and(start);
        // The Tube tool's Line kind and Tube (doc 11 §7).
        let tube = self.shell.tube_card();
        if !(ip
            || text
            || marker
            || structure_box
            || layout.is_some()
            || place.is_some()
            || draw.is_some()
            || positions.is_some()
            || tube.is_some())
        {
            self.options_rect = None;
            self.options_typing = false;
            return None;
        }
        let t = crate::theme::current(ctx);
        let externals = if ip || structure_box {
            self.shell.external_choices()
        } else {
            Vec::new()
        };
        let text_bind = if text { self.shell.text_bind() } else { None };
        // The IP name field shows the typed name, else the ghost's proposal as its hint.
        let ip_typed = self.shell.ip_typed_name().map(str::to_owned);
        let (ip_proposal, ip_external, ip_direction) = match self.shell.tool_ghost() {
            Some(ew_viewmodel::tools::Ghost::Ip {
                name,
                external,
                direction,
                star,
                ..
            }) if ip => {
                // An external point is always a target and has no choice; a star source is a source.
                let choice = external
                    .is_none()
                    .then_some(if star { "source" } else { direction });
                (Some(name).filter(|n| !n.is_empty()), external, choice)
            }
            _ => (None, None, None),
        };
        // See below. The card stays whole while it is being used: the pointer on it, or a field of it typed into.
        let in_use = ctx.text_edit_focused()
            || self
                .options_rect
                .zip(ctx.pointer_latest_pos())
                .is_some_and(|(card, p)| card.contains(p));
        let faded = !in_use
            && self
                .options_rect
                .zip(self.ghost_screen_point())
                .is_some_and(|(rect, ghost)| rect.contains(ghost));
        // Right under the tab bar, one row high: a fitted page's margin and its frame's band of column numbers hold
        // it, so it covers none of the drawing (with its title and `space.4` padding it lay over
        // the sheet's top left, where terminals are clicked).
        let at = egui::pos2(
            pane.left() + t.space_4,
            pane.top() + t.size_dock_tab_bar + t.space_1,
        );
        let shell = &self.shell;
        // The whole card takes the pointer, as everything drawn over the sheet does (the canvas takes no press, hover
        // or wheel under it, doc 16a §5.5); the fields carry their own labels, so the card has no title. While the
        // tool's ghost is under the card (by the rect the last frame drew, so the card never flips: the grid cursor
        // moved there by the keys) it is drawn at 40 % and is no chip obstacle.
        let opacity = if faded { OPTIONS_FADED_OPACITY } else { 1.0 };
        let frame = crate::components::card_frame(&t)
            .inner_margin(egui::Margin::same(crate::theme::margin_px(t.space_2)))
            .shadow(crate::theme::shadow(&t.elevation_1));
        // The areas are named per tool, so a tool's card sizes itself on a sizing pass rather than inheriting
        // the last tool's size as its bound.
        let id = egui::Id::unique(("tool-options", tool));
        let card = egui::Area::new(id)
            .fixed_pos(at)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.set_opacity(opacity);
                // A card of doc 16a §6.9 (panel fill, a 1-px border, `radius.md`) with `elevation.1`, as it floats
                // over the canvas, and `space.2` padding around its one row.
                frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        // The IP tool's name field and external-reference field.
                        if ip {
                            crate::tool_view::ip_fields(
                                ui,
                                shell,
                                &crate::tool_view::IpFields {
                                    typed: ip_typed.as_deref(),
                                    proposal: ip_proposal.as_deref(),
                                    external: ip_external.as_deref(),
                                    externals: &externals,
                                    focus: ip_focus,
                                    direction: ip_direction,
                                },
                                events,
                            );
                        }
                        // The Text tool's binding.
                        if text {
                            crate::tool_view::text_fields(ui, text_bind.as_deref(), events);
                        }
                        // The Wire marker's fields and the Structure box's style and fields.
                        if marker {
                            crate::tool_view::marker_fields(ui, shell, events);
                        }
                        if structure_box {
                            crate::tool_view::structure_box_fields(ui, shell, &externals, events);
                        }
                        if let Some(card) = &place {
                            crate::tool_view::place_fields(ui, card, place_start.clone(), events);
                        }
                        if let Some(options) = layout {
                            crate::tool_view::layout_fields(ui, options, events);
                        }
                        if let Some(card) = &tube {
                            crate::tool_view::tube_fields(ui, card, events);
                        }
                        if let Some(card) = &positions {
                            crate::tool_view::positions_fields(
                                ui,
                                shell,
                                card,
                                positions_start.clone(),
                                events,
                            );
                        }
                        if let Some((draw_card, grid_mm)) = &draw {
                            crate::tool_view::draw_fields(
                                ui,
                                shell,
                                draw_card,
                                *grid_mm,
                                draw_start.clone(),
                                events,
                            );
                        }
                    });
                });
            });
        // The keys go back to the tool when the pointer goes back to the sheet: with a name typed and the pointer
        // moved to where the point goes, D turns the direction and is not typed into the name. A count the Positions
        // field refused keeps them, to be typed on (doc 11 §3.2 rule 2).
        let to_sheet = ctx.input(|i| {
            i.pointer.delta() != egui::Vec2::ZERO
                && i.pointer
                    .hover_pos()
                    .is_some_and(|p| pane.contains(p) && !card.response.rect.contains(p))
        });
        if to_sheet
            && !positions.as_ref().is_some_and(|c| c.refused.is_some())
            && ctx.text_edit_focused()
            && let Some(focused) = ctx.memory(|m| m.focused())
        {
            ctx.memory_mut(|m| m.surrender_focus(focused));
        }
        self.options_typing = ctx.text_edit_focused()
            && ctx
                .memory(|m| m.focused())
                .and_then(|f| ctx.read_response(f))
                .is_some_and(|r| r.layer_id == card.response.layer_id);
        // A click on the IP card beside its controls means its name: the field takes the keys, so that what is typed
        // next is the name and Ctrl+A selects it (the keys stayed with the sheet, which selected all). Last, as a
        // response of the field read after it in this frame would give the keys up again for the click.
        if ip && card.response.clicked() {
            crate::tool_view::focus_selected(ctx, field_id(&Field::LinkName), &self.link_name());
        }
        self.options_rect = Some(card.response.rect);
        Some((card.response.rect, faded))
    }

    /// Ctrl+A on the page while the tool options card shows the measures of what floats (a place card, Draw rail's
    /// and Draw duct's) or the IP tool's name: the card's first field takes the keys with its text selected, as a digit
    /// typed on the page starts that field. The page's Select all ran under the tool, and a Delete next took what it
    /// selected. Delete and Backspace too while the tool reads the selection (Select dragging a placement), which it
    /// keeps: they were the selection's (doc 12-3d §12.7 item 5). Any other tool dropped the selection when it was
    /// armed, and its Backspace stays its step back. `true` when it was taken.
    pub(super) fn card_keys(&self, ctx: &egui::Context) -> bool {
        use egui::{Key, Modifiers};
        let select_all = ctx.input(|i| i.modifiers.command && i.key_pressed(Key::A));
        let erase = [Key::Delete, Key::Backspace].into_iter().find(|k| {
            self.shell.tool().reads_selection() && ctx.input(|i| i.modifiers.is_none() && i.key_pressed(*k))
        });
        if !select_all && erase.is_none() {
            return false;
        }
        let first = if self.shell.tool().name() == "ip" {
            Some((field_id(&Field::LinkName), self.link_name()))
        } else if let Some(card) = self.shell.layout_place_card() {
            card.fields
                .first()
                .map(|(field, _, value)| (crate::tool_view::place_field_id(field), value.clone()))
        } else {
            self.shell.draw_card().map(|card| {
                let (field, value) = if card.drawing {
                    ("length", card.length)
                } else {
                    ("start_x", card.start_x)
                };
                (crate::tool_view::draw_field_id(field), value)
            })
        };
        let Some((id, text)) = first else {
            return false;
        };
        ctx.input_mut(|i| match erase {
            Some(k) if !select_all => i.consume_key(Modifiers::NONE, k),
            _ => i.consume_key(Modifiers::COMMAND, Key::A),
        });
        crate::tool_view::focus_selected(ctx, id, &text);
        true
    }

    /// The text the IP tool's name field shows.
    fn link_name(&self) -> String {
        let held = self.shell.typed_in(&Field::LinkName).map(|t| t.text.as_str());
        held.or_else(|| self.shell.ip_typed_name())
            .unwrap_or_default()
            .to_owned()
    }

    /// The screen point of the tool's ghost on the focused canvas as its last frame drew it: its insertion point, else
    /// the pointer's; `None` without a ghost.
    fn ghost_screen_point(&self) -> Option<egui::Pos2> {
        use ew_viewmodel::tools::Ghost;
        let ghost = self.shell.tool_ghost()?;
        let canvas = self.shell.canvas()?;
        let at = match ghost {
            Ghost::Place { at_nm, .. }
            | Ghost::Paste { at_nm, .. }
            | Ghost::Ip { at_nm, .. }
            | Ghost::Text { at_nm, .. } => at_nm.map(|p| canvas.page().snapper.page_to_sheet(p)),
            _ => None,
        }
        .or_else(|| canvas.pointer())?;
        let group = self.shell.area().map_or(0, |a| a.focused);
        self.canvas.drawn_screen_of(group, at)
    }
}

/// The opacity of the tool options card while the tool's ghost is under it (doc 16a §5.5).
const OPTIONS_FADED_OPACITY: f32 = 0.4;
