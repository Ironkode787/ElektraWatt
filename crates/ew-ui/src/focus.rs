// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The one keyboard focus (doc 16 §10.2, architecture §9.6). The shell's `Focus` says which pane has the keyboard: it
//! decides the keymap's context, and what R, Delete and the arrows reach. egui has a focus of its own, the widget that
//! takes Tab and Enter. They are kept one, in three places here:
//!
//! - **The shell moves, the window follows.** A pane's own node asks egui for its focus while the shell's is the pane
//!   (each pane's `show`); F6, and Tab where the canvas has nothing more to step, move the shell's focus
//!   (`ui.focus_next`, `ui.focus_previous`).
//! - **A landing of egui's is told to the shell** ([`reconcile`]): when egui's focus comes to a widget that lies in
//!   another pane than the shell's focus, the frame sends `ui.focus` for that pane at its end, so that no frame
//!   ends with the two apart, whatever moved egui's focus (Tab over the controls of a pane, the pointer).
//! - **The ring shows where the keyboard is** ([`pane`]): a control shows its own, and a pane with no control in it that
//!   holds egui's focus shows the 2 px ring round itself, after a key (Tab, F6) moved the focus and until the pointer
//!   is pressed.

use egui::{Context, Id, Rect, Response, Ui};
use ew_viewmodel::shell::{Focus, ShellModel};

use crate::app::Event;
use crate::components;

/// The panes of this frame: the shell's focus each is, its rectangle, and the id of its own node where it has one (the
/// node the pane gives egui's focus to).
type Panes = Vec<(Focus, Rect, Option<Id>)>;

fn panes_key() -> Id {
    Id::unique("focus-panes")
}

fn landed_key() -> Id {
    Id::unique("focus-landed")
}

/// The pane egui's focus last landed in (a widget of it took the focus, by Tab, a click or the pane's own node).
fn landed_pane_key() -> Id {
    Id::unique("focus-landed-pane")
}

fn visible_key() -> Id {
    Id::unique("focus-visible")
}

fn seen_key() -> Id {
    Id::unique("focus-panes-seen")
}

fn ringed_key() -> Id {
    Id::unique("focus-ringed")
}

/// A control draws its own ring this frame: [`reconcile`] draws none round it (a control with a ring of its own, and a
/// field that shows its focus in its border, say so; every other control that holds the keyboard gets the ring there).
pub(crate) fn note_ring(ctx: &Context, id: Id) {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Vec<Id>>(ringed_key()).push(id));
}

/// The panes the last frame drew, each as the shell's focus it is and the rectangle it fills: what a test asks to see
/// that the shell's focus lies where egui's does.
pub fn panes_seen(ctx: &Context) -> Vec<(Focus, Rect)> {
    ctx.data(|d| d.get_temp::<Vec<(Focus, Rect)>>(seen_key()))
        .unwrap_or_default()
}

/// Notes a pane of this frame: the focus it is and the rectangle it fills, and the id of its own node. A control of a
/// pane that has no node of its own (the command bar, the rail, the status bar) lies in its rectangle.
pub(crate) fn note_pane(ctx: &Context, focus: Focus, rect: Rect, node: Option<Id>) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Panes>(panes_key())
            .push((focus, rect, node));
    });
}

/// A pane's own node (the focusable widget the window gives egui's keyboard focus to while the shell's focus is the
/// pane): notes the pane for [`reconcile`] and draws the pane's ring while the node holds egui's focus. The ring is
/// painted over the pane, on a layer above the panes: the canvas paints its page after its node, which would cover it.
pub(crate) fn pane(ui: &Ui, shell: &ShellModel, focus: Focus, node: &Response) {
    note_pane(ui.ctx(), focus, node.rect, Some(node.id));
    if node.has_focus() && shell.focus() == Some(focus) && shell.dialog().is_none() && visible(ui.ctx()) {
        let t = components::tokens(ui);
        ui.ctx()
            .layer_painter(egui::LayerId::new(
                egui::Order::Middle,
                Id::unique("focus-pane-ring"),
            ))
            .rect_stroke(
                node.rect,
                crate::theme::radius(t.radius_sm),
                crate::theme::stroke(t.focus_width, t.focus),
                egui::StrokeKind::Inside,
            );
    }
}

/// The id of the node [`node_in`] makes for `focus`'s pane.
pub(crate) fn node_id(focus: Focus) -> Id {
    Id::unique(("focus-node", format!("{focus:?}")))
}

/// A pane's own node over `rect` where the pane has none (its controls are the pane's own): a focusable, non-interactive
/// region, created before the pane's controls so that Tab walks into them, named `name` for AccessKit, which the window
/// gives egui's focus to while the shell's focus is the pane ([`keep`]). The node's response.
pub(crate) fn node_in(ui: &Ui, shell: &ShellModel, focus: Focus, rect: Rect, name: &str) -> Response {
    let node = ui.interact(rect, node_id(focus), egui::Sense::focusable_noninteractive());
    node.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, name));
    keep(ui, shell, focus, &node);
    node
}

/// [`node_in`] over what is left of `ui` that shows: its free rectangle within its clip.
pub(crate) fn node(ui: &Ui, shell: &ShellModel, focus: Focus, name: &str) -> Response {
    node_in(
        ui,
        shell,
        focus,
        ui.available_rect_before_wrap().intersect(ui.clip_rect()),
        name,
    )
}

/// What a pane's node does each frame ([`claim`]), with the pane's ring and landing as [`pane`] has them.
pub(crate) fn keep(ui: &Ui, shell: &ShellModel, focus: Focus, node: &Response) {
    claim(ui, shell, focus, node, true);
    pane(ui, shell, focus, node);
}

/// The one rule by which a pane's own node takes egui's focus, for every pane with a node but the canvas (which keeps
/// Tab itself, `Canvas::focus_node`): on the frame after the shell's focus came to the pane (by F6; not when egui's own
/// focus landed in the pane first, by Tab or a click, [`landed_in`]: the control that has it keeps it), or while none
/// holds it, never over a popup, a field being typed in or a dialog, nor in the frame such a field gives its text
/// ([`note_giving`]: the field would never see that it lost the keyboard), nor while the pane leaves its controls the
/// keyboard (`free` false: Properties' open editor, a heading it walks). Tab is egui's: it walks the pane's controls and
/// goes on past the last into the next pane, never back to the node (doc 16 §4).
pub(crate) fn claim(ui: &Ui, shell: &ShellModel, focus: Focus, node: &Response, free: bool) {
    let ours = shell.focus() == Some(focus);
    let want = ours
        && free
        && !egui::Popup::is_any_open(ui.ctx())
        && !ui.ctx().text_edit_focused()
        && !ui.data(|d| d.get_temp(giving_key())).unwrap_or(false)
        && shell.dialog().is_none();
    let was_id = node.id.with("was-want-focus");
    let was = ui.data(|d| d.get_temp::<bool>(was_id).unwrap_or(false));
    ui.data_mut(|d| d.insert_temp(was_id, want));
    if want
        && !node.has_focus()
        && ((!was && !landed_in(ui.ctx(), focus)) || ui.memory(|m| m.focused().is_none()))
    {
        node.request_focus();
    }
}

/// A control of a scrolled list that took the keyboard (Tab walked to it) scrolls into view: the focus is never out of
/// sight.
pub(crate) fn in_view(control: &Response) {
    if control.gained_focus() {
        control.scroll_to_me(None);
    }
}

/// Whether egui's focus last landed in `focus`'s pane by itself (Tab or a click, told by [`reconcile`]): the shell's
/// focus that followed it there is no arrival for the pane's node.
pub(crate) fn landed_in(ctx: &Context, focus: Focus) -> bool {
    ctx.data(|d| d.get_temp::<Option<Focus>>(landed_pane_key()))
        .flatten()
        == Some(focus)
}

/// Whether Escape was pressed in this frame, also where the window's keys took it before the panes were drawn: egui
/// drops a field's focus on it before the frame, so a field that lost the focus asks here whether it was cancelled.
pub(crate) fn escape_pressed(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp(escape_key())).unwrap_or(false)
}

/// Notes that in this frame a text field was made to give its text and lose the keyboard: no pane takes it until the
/// field has seen it.
pub(crate) fn note_giving(ctx: &Context) {
    ctx.data_mut(|d| d.insert_temp(giving_key(), true));
}

/// The key of [`note_giving`] in the context's memory.
fn giving_key() -> Id {
    Id::unique("field-gives-text")
}

/// The key of [`escape_pressed`] in the context's memory.
fn escape_key() -> Id {
    Id::unique("escape-pressed")
}

/// The frame's start: a key that moves the focus (Tab, F6) makes the rings show, a press of the pointer hides the ring
/// of a pane, as a pointer's press says where the person is; and whether Escape was pressed ([`escape_pressed`]).
pub(crate) fn track_input(ctx: &Context) {
    let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    ctx.data_mut(|d| {
        d.insert_temp(escape_key(), escape);
        d.insert_temp(giving_key(), false);
    });
    let seen = ctx.input(|i| {
        i.events.iter().rev().find_map(|e| match e {
            egui::Event::Key {
                key: egui::Key::Tab | egui::Key::F6,
                pressed: true,
                ..
            } => Some(true),
            egui::Event::PointerButton { pressed: true, .. } => Some(false),
            _ => None,
        })
    });
    if let Some(shown) = seen {
        ctx.data_mut(|d| d.insert_temp(visible_key(), shown));
    }
}

/// Whether the panes show their rings: a key moved the focus since the pointer was last pressed.
fn visible(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(visible_key())).unwrap_or(false)
}

/// Every control that holds egui's focus shows where the keyboard is (doc 16a §6.1: a visible focus ring on every
/// focusable element): the one that drew no ring of its own ([`note_ring`], a pane's node, a text field, which shows it in
/// its border) gets the 2 px ring round it, after a key moved the focus.
fn ring_the_rest(ctx: &Context, now: Option<Id>, panes: &Panes) {
    let ringed: Vec<Id> = ctx.data_mut(|d| d.remove_temp(ringed_key()).unwrap_or_default());
    let Some(id) = now else {
        return;
    };
    if !visible(ctx)
        || ringed.contains(&id)
        || ctx.text_edit_focused()
        || panes.iter().any(|(_, _, node)| *node == Some(id))
        // The response is not read in a frame of a press ([`reconcile`]).
        || ctx.input(|i| i.pointer.any_pressed() || i.pointer.any_click())
    {
        return;
    }
    let Some(rect) = ctx.read_response(id).map(|r| r.rect) else {
        return;
    };
    let t = crate::theme::current(ctx);
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        Id::unique("focus-ring"),
    ))
    .rect_stroke(
        rect.expand(1.0),
        crate::theme::radius(t.radius_sm + 1.0),
        crate::theme::stroke(t.focus_width, t.focus),
        egui::StrokeKind::Outside,
    );
}

/// The frame's end: when egui's focus came to a widget since the frame before, and the widget lies in a pane that is
/// not the shell's focus, tells the shell (`ui.focus`). Only a landing is told, never a focus that stayed: the shell's
/// own move (F6, Tab out of the canvas) leaves egui's focus where it was for the frame in which the pane takes it.
pub(crate) fn reconcile(ctx: &Context, shell: &ShellModel, events: &mut Vec<Event>) {
    let panes: Panes = ctx.data_mut(|d| d.remove_temp(panes_key()).unwrap_or_default());
    ctx.data_mut(|d| {
        d.insert_temp(
            seen_key(),
            panes.iter().map(|(f, r, _)| (*f, *r)).collect::<Vec<_>>(),
        );
    });
    let now = ctx.memory(|m| m.focused());
    ring_the_rest(ctx, now, &panes);
    let landed = |ctx: &Context, id: Option<Id>| ctx.data_mut(|d| d.insert_temp(landed_key(), id));
    let before = ctx.data(|d| d.get_temp::<Option<Id>>(landed_key())).flatten();
    let Some(id) = now.filter(|id| Some(*id) != before) else {
        landed(ctx, now);
        return;
    };
    // A dialog, a popup or the palette holds the keys itself, and what it holds is no pane's.
    if shell.dialog().is_some() || shell.palette().is_some() || egui::Popup::is_any_open(ctx) {
        landed(ctx, now);
        return;
    }
    // Reading a widget's response makes it surrender the focus when the pointer pressed elsewhere in this frame
    // (egui's `get_response`): a field that a click has just given the focus would lose it. So none is read in a frame
    // of a press: a landing whose pane is found by the widget's place is decided in the frame after, and stays
    // unrecorded until then.
    let pressed = ctx.input(|i| i.pointer.any_pressed() || i.pointer.any_click());
    let by_node = panes.iter().find(|(_, _, node)| *node == Some(id));
    if by_node.is_none() && pressed {
        return;
    }
    // The widget's place is the part of it that shows: a row Tab reached below the fold of a list lies at its place
    // under the list, over the pane below, until it has scrolled into view ([`in_view`]); it is decided then.
    let shown = match by_node {
        Some(_) => None,
        None => ctx
            .read_response(id)
            .filter(|r| r.layer_id.order == egui::Order::Background)
            .map(|r| r.interact_rect),
    };
    if shown.is_some_and(|r| !r.is_positive()) {
        return;
    }
    landed(ctx, now);
    let pane = by_node.or_else(|| {
        // The pane that holds most of the widget (a row at the foot of a list lies partly outside it), the smallest
        // of those that hold it whole.
        let rect = shown?;
        let share = |pane: &Rect| rect.intersect(*pane).area();
        panes
            .iter()
            .filter(|(_, pane, _)| share(pane) > 0.0)
            .max_by(|a, b| {
                share(&a.1)
                    .total_cmp(&share(&b.1))
                    .then(b.1.area().total_cmp(&a.1.area()))
            })
    });
    ctx.data_mut(|d| d.insert_temp(landed_pane_key(), pane.map(|(focus, ..)| *focus)));
    if let Some((focus, ..)) = pane
        && shell.focus() != Some(*focus)
    {
        events.push(Event::Action("ui.focus", focus.params()));
    }
}
