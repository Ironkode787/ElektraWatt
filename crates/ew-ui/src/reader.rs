// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The reader (doc 07 §5.15): the strip over the open document (its title, kind, page, zoom, Open in another program and
//! close) and its pages in one column on the canvas's surround. A page not drawn yet is an empty white sheet; the
//! wheel scrolls, Ctrl+wheel zooms at the pointer, a page wider than the reader drags sideways. A zoom from the strip
//! keeps the page the view is on in view.

use egui::scroll_area::ScrollSource;
use egui::{Align, Color32, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Ui, Vec2, pos2, vec2};
use ew_viewmodel::ew_api::{PagePixels, page_is_drawn, page_pixels};
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::shell::parts::documents::kind_word;
use ew_viewmodel::shell::parts::reader::{Pages, Reader, Seen, Zoom};
use ew_viewmodel::{key, strings};
use serde_json::json;

use crate::app::Event;
use crate::components::{self, Kind, Tip as _};
use crate::fields::view_field;
use crate::icons::IconId;
use crate::theme::{self, Tokens};

/// The height of the strip over the pages.
const STRIP: f32 = 40.0;
/// The room left and right of a page as it opens.
const MARGIN: f32 = 24.0;
/// The room between two pages.
const GAP: f32 = 16.0;
/// The widest a page opens.
const WIDEST: f32 = 1200.0;
/// The points of the window one point of paper takes at 100 per cent (96 to the inch).
const PAPER: f32 = 96.0 / 72.0;
/// The shape of the sheet that stands for a page that is not drawn (A4).
const STAND_IN: (f32, f32) = (595.0, 842.0);

/// What the reader's view keeps between frames.
#[derive(Default)]
pub(crate) struct ReaderView {
    /// The document it shows ([`Reader::opening`]).
    opening: u64,
    textures: Vec<((usize, u32), egui::TextureHandle)>,
    offset: Vec2,
    /// The page the view is on, which a zoom keeps in view: the one at its top where the person scrolled to, else the
    /// one turned to.
    page: usize,
    /// The room and the pages' places of the last frame's column.
    laid: (Vec2, Vec<Rect>),
    /// Where in the view the pointer was as Ctrl+wheel zoomed: the next column keeps the point under it there.
    pointer: Option<Vec2>,
    /// The zoom Ctrl+wheel has reached, in per cent with its fraction.
    wheel: f32,
    /// The last ask to scroll that was done.
    jumped: u64,
    /// What was last told the shell.
    told: Option<Seen>,
    /// The page number while it is typed.
    typed: Option<String>,
}

/// A page as it stands in the column.
struct Sheet {
    at: Rect,
    /// The width of its picture in pixels, which it shows one to one.
    pixels: u32,
    /// Its per cent of the size on paper.
    percent: f32,
    /// Whether it is drawn at all.
    drawn: bool,
}

/// The window a page is shown on: its pixels a point, and its largest texture.
#[derive(Clone, Copy)]
struct Screen {
    ppp: f32,
    max_side: usize,
}

/// The shape a page of `size` points shows in: its own, or the stand-in's where it is not drawn.
fn shape(size: (f32, f32)) -> (f32, f32) {
    if page_is_drawn(size) { size } else { STAND_IN }
}

/// The per cent of the size on paper a page `paper` points wide has at `pixels` wide on `screen`.
fn per_cent(pixels: u32, paper: f32, screen: Screen) -> f32 {
    pixels as f32 / screen.ppp / (paper * PAPER) * 100.0
}

/// The picture a page of `size` points shows in a room `room` large: what the zoom asks, no larger than the page can be
/// drawn ([`page_pixels`]).
fn shown_pixels(zoom: Zoom, size: (f32, f32), room: Vec2, screen: Screen) -> (u32, u32) {
    let (w, h) = shape(size);
    let width = match zoom {
        Zoom::Width => (room.x - 2.0 * MARGIN).min(WIDEST),
        Zoom::Page => (room.x - 2.0 * MARGIN).min((room.y - 2.0 * GAP) * w / h),
        Zoom::Percent(p) => w * PAPER * f32::from(p) / 100.0,
    };
    let asked = (width.max(1.0) * screen.ppp).round() as u32;
    page_pixels((w, h), asked, screen.max_side)
}

/// The pages in one column in a room `room` large, and the column's size.
fn column(zoom: Zoom, sizes: &[(f32, f32)], room: Vec2, screen: Screen) -> (Vec<Sheet>, Vec2) {
    let shown: Vec<(u32, u32)> = (sizes.iter())
        .map(|&s| shown_pixels(zoom, s, room, screen))
        .collect();
    let points = |(w, h): (u32, u32)| vec2(w as f32, h as f32) / screen.ppp;
    let width = (shown
        .iter()
        .map(|&s| points(s).x + 2.0 * MARGIN)
        .fold(room.x, f32::max))
    .ceil();
    let mut y = GAP;
    let sheets = (shown.iter().zip(sizes))
        .map(|(&pixels, &paper)| {
            let size = points(pixels);
            let at = Rect::from_min_size(pos2((width - size.x) / 2.0, y).round(), size);
            y = at.max.y + GAP;
            Sheet {
                at,
                pixels: pixels.0,
                percent: per_cent(pixels.0, shape(paper).0, screen),
                drawn: page_is_drawn(paper),
            }
        })
        .collect();
    (sheets, vec2(width, y))
}

impl ReaderView {
    /// The reader in `ui`'s room.
    pub(crate) fn show(&mut self, ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
        let Some(reader) = shell.reader() else {
            return;
        };
        if reader.opening != self.opening {
            *self = ReaderView {
                opening: reader.opening,
                ..ReaderView::default()
            };
        }
        let t = theme::current(ui.ctx());
        let whole = ui.available_rect_before_wrap();
        ui.allocate_rect(whole, Sense::hover());
        let (top, body) = whole.split_top_bottom_at_y(whole.top() + STRIP);
        ui.painter().rect_filled(body, 0.0, t.canvas_surround.color32());
        let mut strip = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(top.shrink2(vec2(t.space_3, 0.0)))
                .layout(Layout::right_to_left(Align::Center)),
        );
        self.strip(&mut strip, &t, shell, reader, events);
        let mut pages = ui.new_child(egui::UiBuilder::new().max_rect(body));
        match &reader.pages {
            Pages::Reading => {}
            Pages::Unreadable => sentence(&mut pages, &t, body),
            Pages::Read(sizes) => self.pages(&mut pages, &t, reader, sizes, events),
        }
    }

    /// The strip, from its right end: close, Open in another program, Whole page, Fit width, + per cent −, Next, the
    /// page, Previous, and in the room left the title and the kind.
    fn strip(
        &mut self,
        ui: &mut Ui,
        t: &Tokens,
        shell: &ShellModel,
        reader: &Reader,
        events: &mut Vec<Event>,
    ) {
        let close = strings::text(key!("reader-close"));
        if components::icon_button(ui, IconId::x, close).clicked() {
            events.push(Event::Action("document.close", json!({})));
        }
        let external = strings::text(key!("reader-external"));
        if components::button(ui, Kind::Subtle, external, None, 0.0).clicked() {
            events.push(Event::Action("document.external", json!({})));
        }
        // A file that cannot be read has no pages to size.
        if reader.pages == Pages::Unreadable {
            self.name(ui, t, reader);
            return;
        }
        for (zoom, to, word) in [
            (Zoom::Page, "page", key!("reader-whole-page")),
            (Zoom::Width, "width", key!("reader-fit-width")),
        ] {
            let kind = if reader.zoom == zoom {
                Kind::Secondary
            } else {
                Kind::Subtle
            };
            if components::button(ui, kind, strings::text(word), None, 0.0).clicked() {
                events.push(Event::Action("document.zoom", json!({ "to": to })));
            }
        }
        let larger = strings::text(key!("reader-zoom-in"));
        let largest = (reader.percent >= reader.most).then(|| strings::text(key!("reader-zoom-most")));
        if components::icon_toggle(ui, IconId::zoom_in, larger, largest, None).clicked() {
            events.push(Event::Action("document.zoom", json!({ "to": "in" })));
        }
        ui.label(RichText::new(format!("{} %", reader.percent)).color(t.text_secondary.color32()));
        let smaller = strings::text(key!("reader-zoom-out"));
        let smallest = (reader.percent <= reader.least).then(|| strings::text(key!("reader-zoom-least")));
        if components::icon_toggle(ui, IconId::zoom_out, smaller, smallest, None).clicked() {
            events.push(Event::Action("document.zoom", json!({ "to": "out" })));
        }
        if let Some(count) = reader.count() {
            ui.add_space(t.space_4);
            self.page_field(ui, t, shell, reader, count, events);
        }
        ui.add_space(t.space_4);
        self.name(ui, t, reader);
    }

    /// The document's title and kind, in the room the strip's controls leave at its left.
    fn name(&self, ui: &mut Ui, t: &Tokens, reader: &Reader) {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let kind = kind_word(&reader.kind);
            let kind_width = ui.fonts_mut(|f| {
                f.layout_no_wrap(kind.clone(), theme::font(&t.type_small), theme::NONE)
                    .size()
                    .x
            });
            let room = (ui.available_width() - kind_width - t.space_3).max(0.0);
            ui.allocate_ui_with_layout(vec2(room, STRIP), Layout::left_to_right(Align::Center), |ui| {
                let title = RichText::new(&reader.title).font(theme::font(&t.type_body_strong));
                ui.add(egui::Label::new(title).truncate()).tip(&reader.title);
            });
            ui.label(components::small_secondary(t, kind));
        });
    }

    /// Previous, "Page 3 of 48" (the number to type), and Next, each button with the key of its neighbour
    /// (`page.previous`, `page.next`) in its tooltip.
    fn page_field(
        &mut self,
        ui: &mut Ui,
        t: &Tokens,
        shell: &ShellModel,
        reader: &Reader,
        count: usize,
        events: &mut Vec<Event>,
    ) {
        let tip = |name: &str, action: &str| {
            let key = ew_viewmodel::actions::find(action)
                .map(|m| ew_viewmodel::keymap::short_display(&shell.shortcut_text(m)))
                .unwrap_or_default();
            if key.is_empty() {
                name.to_owned()
            } else {
                strings::format(key!("name-with-key"), &[name, &key])
            }
        };
        let next = strings::text(key!("reader-next"));
        let next_tip = tip(next, "page.next");
        let last = (reader.page + 1 >= count).then(|| strings::text(key!("reader-last-page")));
        if components::icon_toggle_tip(ui, IconId::chevron_right, next, &next_tip, last, None).clicked() {
            events.push(Event::Action("document.page", json!({ "to": "next" })));
        }
        let of = strings::format(key!("reader-page-of"), &[&count.to_string()]);
        ui.label(RichText::new(of).color(t.text_secondary.color32()));
        let mut text = self
            .typed
            .clone()
            .unwrap_or_else(|| (reader.page + 1).to_string());
        let edit = view_field(ui, &mut text, |ui, e| {
            ui.add(e.desired_width(40.0).align(egui::Align2::CENTER_CENTER))
        });
        let label = strings::text(key!("reader-page"));
        edit.widget_info(|| {
            let mut info = egui::WidgetInfo::text_edit(true, "", &text, "");
            info.label = Some(label.to_owned());
            info
        });
        ui.label(RichText::new(label).color(t.text_secondary.color32()));
        let previous = strings::text(key!("reader-previous"));
        let previous_tip = tip(previous, "page.previous");
        let first = (reader.page == 0).then(|| strings::text(key!("reader-first-page")));
        if components::icon_toggle_tip(ui, IconId::chevron_left, previous, &previous_tip, first, None)
            .clicked()
        {
            events.push(Event::Action("document.page", json!({ "to": "previous" })));
        }
        if edit.lost_focus() {
            let typed = self.typed.take().is_some() || edit.changed();
            // Escape gives the page number back: nothing is sent, as for a field left without typing.
            if typed
                && !crate::focus::escape_pressed(ui.ctx())
                && let Ok(page) = text.trim().parse::<u64>()
            {
                events.push(Event::Action("document.page", json!({ "page": page })));
            }
        } else if edit.has_focus() && (edit.changed() || self.typed.is_some()) {
            self.typed = Some(text);
        }
    }

    fn pages(
        &mut self,
        ui: &mut Ui,
        t: &Tokens,
        reader: &Reader,
        sizes: &[(f32, f32)],
        events: &mut Vec<Event>,
    ) {
        let area = ui.max_rect();
        let room = area.size();
        let screen = Screen {
            ppp: ui.ctx().pixels_per_point(),
            max_side: ui.input(|i| i.max_texture_side),
        };
        let (sheets, content) = column(reader.zoom, sizes, room, screen);
        let places: Vec<Rect> = sheets.iter().map(|s| s.at).collect();
        let pointer = self.pointer.take();
        let mut to = None;
        if reader.jump.0 != self.jumped {
            self.jumped = reader.jump.0;
            if let Some(sheet) = sheets.get(reader.jump.1) {
                self.page = reader.jump.1;
                to = Some(vec2(self.offset.x, sheet.at.top() - GAP));
            }
        } else if !self.laid.1.is_empty() && (self.laid.0 != room || self.laid.1 != places) {
            to = Some(self.kept(&places, room, pointer));
        }
        self.laid = (room, places);
        self.zoom_at_pointer(ui, reader, area, events);
        // When every page fits in the viewport and ScrollArea cannot scroll, a plain vertical wheel still turns pages.
        if content.y <= room.y + 1.0 && sizes.len() > 1 {
            let (dy, pointer, zoom) = ui.input(|i| {
                (
                    i.smooth_scroll_delta.y,
                    i.pointer.hover_pos(),
                    i.zoom_delta() != 1.0,
                )
            });
            if !zoom && pointer.is_some_and(|p| area.contains(p)) && dy.abs() > 0.5 {
                if dy < 0.0 && reader.page + 1 < sizes.len() {
                    events.push(Event::Action("document.page", json!({ "to": "next" })));
                } else if dy > 0.0 && reader.page > 0 {
                    events.push(Event::Action("document.page", json!({ "to": "previous" })));
                }
            }
        }
        components::visible_scroll_bars(ui, t, 0.0);
        // A drag stops at the page's edge. egui's rubber band would also spring an offset set for a larger page back
        // towards the end of the smaller one.
        ui.spacing_mut().scroll.kinetic.rubber_band = false;
        let mut scroll = ScrollArea::both()
            .id_salt(("reader", reader.opening))
            .scroll_source(ScrollSource::ALL)
            .auto_shrink([false, false]);
        if let Some(to) = to {
            scroll = scroll.scroll_offset(to.max(Vec2::ZERO));
        }
        let mut wanted = Vec::new();
        let output = scroll.show_viewport(ui, |ui, view| {
            let (column, _) = ui.allocate_exact_size(content, Sense::hover());
            let origin: Pos2 = column.min;
            let first = sheets
                .partition_point(|s| s.at.bottom() <= view.top() + GAP)
                .min(sheets.len().saturating_sub(1));
            for (page, sheet) in sheets.iter().enumerate().skip(first) {
                if sheet.at.top() >= view.bottom() {
                    // The one after the screen is drawn ahead.
                    if sheet.drawn {
                        wanted.push((page, sheet.pixels));
                    }
                    break;
                }
                let at = sheet.at.translate(origin.to_vec2());
                ui.painter().rect_filled(at, 0.0, Color32::WHITE);
                if !sheet.drawn {
                    sentence(ui, t, at);
                    continue;
                }
                wanted.push((page, sheet.pixels));
                // A page not drawn yet stays an empty white sheet.
                if let Some(drawn) = reader.drawn(page, sheet.pixels) {
                    match &drawn.pixels {
                        Some(pixels) => self.paint(ui, t, (page, drawn.width), pixels, at),
                        None => sentence(ui, t, at),
                    }
                }
            }
        });
        let offset = output.state.clamped_offset();
        // Scrolled by the person, or zoomed at the pointer: the view is on the page at its middle (read from the new
        // offset, after this frame's wheel delta). A page turned to, or kept through a zoom from the strip, stays the
        // one even where the column ends before it reaches the top.
        if pointer.is_some() || (to.is_none() && offset != self.offset) {
            let mid = offset.y + room.y / 2.0;
            self.page = sheets
                .partition_point(|s| s.at.bottom() <= mid)
                .min(sheets.len().saturating_sub(1));
        }
        self.offset = offset;
        self.textures
            .retain(|((page, width), _)| reader.drawn(*page, *width).is_some_and(|d| d.width == *width));
        let (percent, most, whole) = sizes.get(self.page).map_or((100.0, 100.0, 100.0), |&size| {
            let (w, h) = shape(size);
            let at = |pixels: u32| per_cent(pixels, w, screen);
            (
                sheets[self.page].percent,
                at(page_pixels((w, h), u32::MAX, screen.max_side).0),
                at(shown_pixels(Zoom::Page, size, room, screen).0),
            )
        });
        let number = |p: f32| p.round().clamp(1.0, 9999.0) as u16;
        let seen = Seen {
            page: self.page,
            percent: number(percent),
            most: number(most),
            whole: number(whole),
            max_side: screen.max_side,
            wanted,
        };
        if self.told.as_ref() != Some(&seen) {
            self.told = Some(seen.clone());
            events.push(Event::Reader(seen));
        }
    }

    /// Where the column with its pages at `places` scrolls to, so that what was in view stays: the point under `pointer`
    /// under it; else the page the view is on, as far down it as before, and from its top where all of it fits.
    fn kept(&self, places: &[Rect], room: Vec2, pointer: Option<Vec2>) -> Vec2 {
        let at = pointer.unwrap_or(vec2(room.x / 2.0, GAP));
        let before = self.offset + at;
        let page = match pointer {
            Some(_) => (self.laid.1.partition_point(|p| p.bottom() < before.y))
                .min(self.laid.1.len().saturating_sub(1)),
            None => self.page,
        };
        let (Some(from), Some(to)) = (self.laid.1.get(page), places.get(page)) else {
            return self.offset;
        };
        let mut into = (before - from.min.to_vec2()) / from.size();
        if pointer.is_none() {
            let fits = to.height() + 2.0 * GAP <= room.y + 1.0;
            into.y = if fits { 0.0 } else { into.y.max(0.0) };
        }
        to.min.to_vec2() + into * to.size() - at
    }

    /// Ctrl+wheel over the pages: larger or smaller, from the smallest zoom to the largest, the point under the pointer
    /// staying there.
    fn zoom_at_pointer(&mut self, ui: &mut Ui, reader: &Reader, area: Rect, events: &mut Vec<Event>) {
        let (by, pointer) = ui.input(|i| (i.zoom_delta(), i.pointer.hover_pos()));
        let Some(pointer) = pointer.filter(|p| area.contains(*p) && by != 1.0) else {
            return;
        };
        // egui gives a turn of the wheel in parts: what no whole per cent shows yet is kept for the next one.
        let mut from = f32::from(reader.percent);
        if self.wheel.round() == from {
            from = self.wheel;
        }
        self.wheel = (from * by)
            .max(f32::from(reader.least))
            .min(f32::from(reader.most));
        let to = self.wheel.round() as u16;
        if to == reader.percent {
            return;
        }
        events.push(Event::Action("document.zoom", json!({ "percent": to })));
        self.pointer = Some(pointer - area.min);
    }

    /// The picture `pixels` of a page over `at`; the page's sentence for one the window has no texture for, which egui
    /// would stop the program over.
    fn paint(&mut self, ui: &mut Ui, t: &Tokens, key: (usize, u32), pixels: &PagePixels, at: Rect) {
        let size = [pixels.width as usize, pixels.height as usize];
        let most = ui.input(|i| i.max_texture_side);
        if size.contains(&0) || size[0].max(size[1]) > most {
            sentence(ui, t, at);
            return;
        }
        let texture = match self.textures.iter().find(|(k, _)| *k == key) {
            Some((_, texture)) => texture.clone(),
            None => {
                let image = egui::ColorImage::from_rgba_premultiplied(size, &pixels.rgba);
                let name = format!("reader-{}-{}-{}", self.opening, key.0, key.1);
                let texture = ui.ctx().load_texture(name, image, egui::TextureOptions::LINEAR);
                self.textures.push((key, texture.clone()));
                texture
            }
        };
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(texture.id(), at, uv, Color32::WHITE);
    }
}

/// The sentence of a page that cannot be shown, in the middle of `at` (of what of it is on screen).
fn sentence(ui: &mut Ui, t: &Tokens, at: Rect) {
    let seen = at.intersect(ui.clip_rect());
    if seen.height() < t.size_row {
        return;
    }
    let width = (seen.width() - 2.0 * MARGIN).max(t.size_control);
    let words = strings::text(key!("reader-page-unreadable"));
    let galley = ui.painter().layout(
        words.to_owned(),
        theme::font(&t.type_body),
        Color32::from_gray(64),
        width,
    );
    let place = Rect::from_center_size(seen.center(), galley.size());
    ui.painter()
        .rect_filled(place.expand(t.space_3), t.radius_md, Color32::WHITE);
    ui.painter().galley(place.min, galley, Color32::from_gray(64));
    let name = words.to_owned();
    ui.interact(
        place,
        egui::Id::unique(("reader-sentence", at.min.y as i64)),
        Sense::hover(),
    )
    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &name));
}
