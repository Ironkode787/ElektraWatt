// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chrome snapshots: the main window on the sample's folio 101 at 1920 × 1080, the main resolution (doc 16a §2), in
//! light and dark at both densities, the main views at 2560 × 1440, its extension, and the component gallery in the
//! four themes, rendered offscreen (`offscreen`)
//! and written as PNG files under `target/ew-ui-snapshots/` (or `EW_SNAPSHOT_DIR`) for the reviewer, who compares
//! them with the mockup side by side.
//!
//! The pixel gate (no `egui_kittest` render feature): the main window in light and dark at both
//! densities and the gallery in the four themes at ppp 1 are compared with the blessed PNG files under
//! `tests/expected/snapshots/`. A pixel differs when a channel differs by more than
//! [`offscreen::CHANNEL_TOLERANCE`]; an image fails with more than [`offscreen::MAX_DIFFERING_PIXELS`] differing
//! pixels, and a diff image (differences in red) is written next to the output. `EW_BLESS=1` writes the blessed
//! files. On Windows (DX12 WARP) and on Linux (Mesa's lavapipe), in every test run (they were behind a feature that
//! only `--all-features` set, so a plain `cargo nextest run` passed without them): one software rasteriser per platform keeps the pixels stable, and no adapter
//! is a failure. On Linux an image is compared with its override `tests/expected/snapshots/linux/<name>` when that
//! file exists, else with the shared one; a bless on Linux writes an override only for an image that differs from the
//! shared one beyond the tolerance, and removes an override that no longer differs. A picture of a dialog's footer is
//! compared on Windows only ([`compares_footer_pictures`]): its buttons stand in the platform's order.
//!
//! One image per screen: each cropped screen is gated in light Comfortable, plus dark
//! Compact for the Messages pane and the Terminal strips grid. The theme tokens are gated by `theme.rs` (`dl2_the_dump_equals_the_blessed_file`,
//! `density_changes_sizes_only`, `apply_maps_the_tokens_onto_egui`) and the whole window in light and dark at
//! both densities by `main-*`, so a dark or Compact copy of every crop guards nothing more. Every image this file
//! writes is gated: nothing is rendered for review only.

#![cfg(any(windows, target_os = "linux"))]

mod gallery;
mod offscreen;

use crate::support;

use std::path::PathBuf;

use egui::Vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ew_ui::app::{App, setup};
use ew_ui::clock::Clock;
use ew_viewmodel::shell::{Mode, Outcome, ShellConfig, ShellModel};
use serde_json::json;
use support::{Scripted, Tmp};

/// Where the images go.
// Program boundary of the test binary: the reviewer's output directory; no image depends on it.
#[allow(clippy::disallowed_methods)]
fn out_dir() -> PathBuf {
    std::env::var_os("EW_SNAPSHOT_DIR").map_or_else(
        || {
            PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../target/ew-ui-snapshots"
            ))
        },
        PathBuf::from,
    )
}

/// Whether this platform compares the pictures of a dialog's footer: Windows, where the gate blesses them. A footer's
/// buttons stand in the platform's order (Windows puts the Primary first, Linux last: `dialog::footer_order`, doc
/// 16a), so Linux draws them in another order; there a test of such pictures says so and is skipped.
fn compares_footer_pictures() -> bool {
    if cfg!(windows) {
        return true;
    }
    println!("skipped: pictures are compared on Windows (a dialog's buttons stand in the platform's order)");
    false
}

fn device() -> ew_render2d::gpu::HeadlessDevice {
    offscreen::device()
        .expect("no adapter: DX12 WARP on Windows or Mesa's lavapipe on Linux at least must be found")
}

/// Writes `image` for review as `name` and, when `gated`, compares it with the blessed file (or blesses it). Returns
/// the failure, if any.
fn record(name: &str, image: &ew_render_cpu::RgbaImage, gated: bool) -> Option<String> {
    let out = out_dir();
    offscreen::write_png(image, &out.join(format!("{name}.png")));
    if !gated {
        return None;
    }
    let expected = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/expected/snapshots"));
    let shared = expected.join(format!("{name}.png"));
    // Linux reads its override where lavapipe and WARP differ beyond the tolerance.
    let linux = expected.join("linux").join(format!("{name}.png"));
    let blessed = if cfg!(target_os = "linux") && linux.is_file() {
        linux.clone()
    } else {
        shared.clone()
    };
    if ew_testdir::bless() {
        if cfg!(target_os = "linux") {
            let differs = offscreen::read_png(&shared).is_none_or(|old| {
                offscreen::compare(&old, image)
                    .is_none_or(|(count, _)| count > offscreen::MAX_DIFFERING_PIXELS)
            });
            if differs {
                offscreen::write_png(image, &linux);
            } else if linux.is_file() {
                std::fs::remove_file(&linux).unwrap();
            }
        } else {
            offscreen::write_png(image, &blessed);
        }
        return None;
    }
    let Some(old) = offscreen::read_png(&blessed) else {
        return Some(format!("{name}: no blessed image (run with EW_BLESS=1)"));
    };
    match offscreen::compare(&old, image) {
        None => Some(format!(
            "{name}: {}x{} against the blessed {}x{}",
            image.width, image.height, old.width, old.height
        )),
        Some((count, diff)) if count > offscreen::MAX_DIFFERING_PIXELS => {
            let path = out.join(format!("{name}.diff.png"));
            offscreen::write_png(&diff, &path);
            Some(format!(
                "{name}: {count} pixels differ (at most {} may); see {}",
                offscreen::MAX_DIFFERING_PIXELS,
                path.display()
            ))
        }
        Some(_) => None,
    }
}

/// The main window on a copy of the sample in `theme` and `density`, with the temporary directory that holds the copy:
/// the caller drops it after the harness, so no copy is left in the temporary directory.
fn main_window(theme: &str, density: &str) -> (Harness<'static, App>, offscreen::Recorder, Tmp) {
    main_window_at(theme, density, 1.0)
}

/// [`main_window`] at `ppp` physical pixels per point (the system's display scale; the window stays 1920 × 1080
/// points).
fn main_window_at(theme: &str, density: &str, ppp: f32) -> (Harness<'static, App>, offscreen::Recorder, Tmp) {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let (h, recorder) = window_on(tmp.config(), dir, theme, density, ppp, true, WINDOW);
    (h, recorder, tmp)
}

/// The window size of the gated whole-window images, in points (doc 16a's main resolution at 100 %).
const WINDOW: Vec2 = Vec2::new(1920.0, 1080.0);

/// The extension of the main resolution (doc 16a §2), in points.
const EXTENSION: Vec2 = Vec2::new(2560.0, 1440.0);

/// The main window with `config` on the project `dir` (a copy the test may have prepared) in `theme` and `density` at
/// `ppp` and `size` points, with its page on show; on folio 101 when `goto_101` (the recovery dialog refuses the
/// action).
fn window_on(
    config: ShellConfig,
    dir: PathBuf,
    theme: &str,
    density: &str,
    ppp: f32,
    goto_101: bool,
    size: Vec2,
) -> (Harness<'static, App>, offscreen::Recorder) {
    let mut shell = ShellModel::new(Mode::Gui, config);
    assert_eq!(
        shell.dispatch("settings.set", &json!({"key": "theme", "value": theme})),
        Outcome::Done
    );
    // A base without the density setting refuses the key; the image is then Comfortable.
    let _ = shell.dispatch("settings.set", &json!({"key": "density", "value": density}));
    let recorder = offscreen::Recorder::default();
    let app = App::new(shell, Box::new(Scripted::default()), Some(dir), Clock::Wall);
    let mut h = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(ppp)
        .with_context_setup(setup)
        .renderer(recorder.clone())
        .build_ui_state(|ui, app: &mut App| app.ui(ui), app);
    h.run_ok();
    support::wait_for_page(&mut h);
    if goto_101 {
        assert_eq!(
            h.state_mut()
                .shell_mut()
                .dispatch("page.goto", &json!({"folio": "101"})),
            Outcome::Done
        );
        h.run_ok();
        support::wait_for_page(&mut h);
    }
    h.run_ok();
    (h, recorder)
}

/// The main window, light and Comfortable, at 1920 × 1080: one of the two whole-window pictures (the other is the
/// extension, `main-light-comfortable-2560`). A whole-window picture differs with every change of the command bar,
/// a panel or a row, so there are two and no more: dark and the high-contrast themes are gated by the gallery,
/// Compact and the parts of the window by the cropped pictures below.
#[test]
fn the_main_window_in_light() {
    let dev = device();
    let (h, recorder, tmp) = main_window("light", "comfortable");
    let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
    assert_eq!((image.width, image.height), (1920, 1080));
    assert_eq!(record("main-light-comfortable", &image, true), None);
    // The project closes before its directory is removed.
    drop(h);
    drop(tmp);
}

/// The 200 % variant: the main window, light and Comfortable, at 1920 × 1080 points on a 200 % display (a 3840 × 2160
/// screen) is drawn at that size. The setting `ui_scale` reaches 300 % too (`UI_SCALES`); this variant takes 200 % as
/// the system's scale (egui's native pixels per point), which is how a high-density display reaches the window. No
/// picture is kept of it.
#[test]
fn the_main_window_is_drawn_at_200_percent() {
    let dev = device();
    let (h, recorder, tmp) = main_window_at("light", "comfortable", 2.0);
    let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
    assert_eq!((image.width, image.height), (3840, 2160));
    drop(h);
    drop(tmp);
}

/// The main views at the extension, 2560 × 1440 (doc 16a §2: the extra space goes to the work), light and
/// Comfortable at ppp 1, each the whole window: the main window on schematic folio 101, the Devices navigator in
/// table mode, a form dialog (New page…) and the print pre-dialog (no page chosen yet: its empty state, so no
/// render thread's picture decides a pixel). Each is drawn at that size; only the main window keeps a picture
/// (the second of the two whole-window pictures). Four shards that run side by side, a view each.
fn the_main_views_at_2560(k: usize, of: usize) {
    let dev = device();
    let mut failures = Vec::new();
    type Open = fn(&mut Harness<'static, App>);
    let views: [(&str, Open); 4] = [
        ("main-light-comfortable-2560", |_| {}),
        ("devices-table-light-2560", |h| {
            act(h, "navigator.show", json!({"kind": "devices"}));
            act(h, "navigator.table", json!({"kind": "devices", "on": true}));
        }),
        ("form-dialog-light-2560", |h| act(h, "page.new", json!({}))),
        ("print-light-2560", |h| {
            act(h, "file.print", json!({"range": "pages", "pages": ""}));
        }),
    ];
    for (name, open) in support::shard(views, k, of) {
        let tmp = Tmp::new();
        let dir = tmp.sample("s.ew");
        let (mut h, recorder) = window_on(tmp.config(), dir, "light", "comfortable", 1.0, true, EXTENSION);
        // The form's caret blinks on the wall clock: steady for a stable image.
        h.ctx.all_styles_mut(|s| s.visuals.text_cursor.blink = false);
        open(&mut h);
        for _ in 0..4 {
            h.run_ok();
        }
        let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
        assert_eq!((image.width, image.height), (2560, 1440), "{name}");
        if name == "main-light-comfortable-2560" {
            failures.extend(record(name, &image, true));
        }
        h.state_mut().shell_mut().shutdown();
        drop(h);
        drop(tmp);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

support::shard_tests!(
    the_main_views_at_2560, 4:
    the_main_views_at_2560_shard_1_of_4 = 0,
    the_main_views_at_2560_shard_2_of_4 = 1,
    the_main_views_at_2560_shard_3_of_4 = 2,
    the_main_views_at_2560_shard_4_of_4 = 3,
);

/// The component gallery in the four themes at ppp 1 (the only gated image of the high-contrast themes).
#[test]
fn the_component_gallery_in_every_theme() {
    let dev = device();
    let mut failures = Vec::new();
    for theme in ["light", "dark", "hc-dark", "hc-light"] {
        let recorder = offscreen::Recorder::default();
        let mut h = Harness::builder()
            .with_size(Vec2::new(640.0, 560.0))
            .with_pixels_per_point(1.0)
            .with_context_setup(setup)
            .renderer(recorder.clone())
            .build_ui_state(move |ui, _: &mut ()| gallery::show(ui, theme), ());
        h.run_ok();
        let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
        failures.extend(record(&format!("gallery-{theme}-ppp1"), &image, true));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// `image`'s pixels inside `rect` (points at ppp 1), clamped to the image.
/// The vertical centre of the ink (pixels that differ from the field's fill) between `x0` and `x1` inside `field`,
/// 3 px in from its top and bottom (the border).
fn ink_centre(image: &ew_render_cpu::RgbaImage, field: egui::Rect, x0: f32, x1: f32) -> f32 {
    let at = |x: u32, y: u32| {
        let i = ((y * image.width + x) * 4) as usize;
        [image.pixels[i], image.pixels[i + 1], image.pixels[i + 2]]
    };
    let fill = at(field.center().x as u32, (field.top() + 4.0) as u32);
    let ink =
        |y: u32| (x0 as u32..x1 as u32).any(|x| at(x, y).iter().zip(fill).any(|(a, b)| a.abs_diff(b) > 60));
    let rows: Vec<u32> = ((field.top() + 3.0) as u32..(field.bottom() - 3.0) as u32)
        .filter(|y| ink(*y))
        .collect();
    let (first, last) = (
        rows.first().copied().unwrap_or(0),
        rows.last().copied().unwrap_or(0),
    );
    (first + last) as f32 / 2.0
}

fn crop(image: &ew_render_cpu::RgbaImage, rect: egui::Rect) -> ew_render_cpu::RgbaImage {
    let x0 = (rect.left().max(0.0) as u32).min(image.width);
    let y0 = (rect.top().max(0.0) as u32).min(image.height);
    let x1 = (rect.right().ceil() as u32).clamp(x0, image.width);
    let y1 = (rect.bottom().ceil() as u32).clamp(y0, image.height);
    let mut pixels = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
    for y in y0..y1 {
        let start = ((y * image.width + x0) * 4) as usize;
        pixels.extend_from_slice(&image.pixels[start..start + ((x1 - x0) * 4) as usize]);
    }
    ew_render_cpu::RgbaImage {
        width: x1 - x0,
        height: y1 - y0,
        pixels,
    }
}

/// CB7: the command bar alone, cropped to its frame, light Comfortable. Every tab is shown and drawn; the
/// Draw tab keeps a picture, as the look of the bar. What a tab holds is tested as data (every command once, nothing
/// folds at 1920, one icon per concept), not as a picture that every new button changes.
#[test]
fn the_command_bar_on_every_tab() {
    let dev = device();
    let mut failures = Vec::new();
    {
        let (theme, density) = ("light", "comfortable");
        let (mut h, recorder, tmp) = main_window(theme, density);
        for tab in ew_viewmodel::command_bar::Tab::ALL.map(|t| t.word()) {
            assert_eq!(
                h.state_mut()
                    .shell_mut()
                    .dispatch("view.command_tab", &json!({"tab": tab})),
                Outcome::Done,
                "{tab}"
            );
            h.run_ok();
            h.run_ok();
            let (bar, _, _) = h.state().command_surface_rects();
            let bar = bar.expect("the command bar");
            let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
            let bar = crop(&image, bar);
            if tab == "draw" {
                failures.extend(record(
                    &format!("command-bar-{tab}-{theme}-{density}"),
                    &bar,
                    true,
                ));
            }
        }
        drop(h);
        drop(tmp);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The luma (Rec. 709 weights, 0 to 255) of the pixel at `x`, `y`.
fn luma(image: &ew_render_cpu::RgbaImage, x: u32, y: u32) -> f32 {
    let i = ((y * image.width + x) * 4) as usize;
    let p = &image.pixels[i..i + 3];
    0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2])
}

/// The quit prompt over the toast (its scrim dims the window behind it), the app menu's File submenu, the command
/// palette and the Preview tab with the property grid's "Preview open" strip are opened and drawn in light and dark.
/// No whole-window picture is kept of them: the dialogs, toasts and cards have their cropped pictures below.
/// Two shards that run side by side, a theme each.
fn dialogs_toasts_menu_palette_and_preview(k: usize, of: usize) {
    let dev = device();
    for theme in support::shard(["light", "dark"], k, of) {
        // An edit gives the toast and the dirty project; closing asks to save.
        let (mut h, recorder, tmp) = main_window(theme, "comfortable");
        // The palette's caret blinks on the wall clock: steady for a stable image.
        h.ctx.all_styles_mut(|s| s.visuals.text_cursor.blink = false);
        let shell = h.state_mut().shell_mut();
        for (action, params) in [
            ("select.set", json!({"refs": ["tag:-101F1", "tag:-102F1"]})),
            (
                "props.set",
                json!({"row": "device/function_text", "value": "Spare"}),
            ),
        ] {
            assert_eq!(shell.dispatch(action, &params), Outcome::Done, "{action}");
        }
        h.run_ok();
        h.run_ok();
        let before = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
        let _ = h.state_mut().shell_mut().dispatch("file.close", &json!({}));
        h.run_ok();
        h.run_ok();
        let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
        // The scrim dims the whole window, the command bar, the rail, the navigator, Properties and the status
        // bar included, not only the canvas.
        for (x, y, part) in [
            (900, 60, "command bar"),
            (20, 400, "rail"),
            (200, 330, "navigator"),
            (200, 700, "Properties"),
            (500, 780, "status bar"),
            // The toast goes below the backdrop and dims with the rest (a plain spot of its fill).
            (1150, 205, "toast"),
        ] {
            let (a, b) = (luma(&before, x, y), luma(&image, x, y));
            // Visibly, not only measurably: at least 15 % darker (light measured about 21 %, dark about 39 %).
            assert!(
                a - b >= 8.0 && b <= 0.85 * a,
                "{theme}: the scrim dims the {part} ({a} to {b})"
            );
        }
        let _ = h.state_mut().shell_mut().dispatch("ui.dismiss", &json!(null));
        // The toast leaves on the wall clock, so it is dismissed before the shots that do not show it.
        let shell = h.state_mut().shell_mut();
        let serials: Vec<u64> = shell.notifications().visible().iter().map(|n| n.serial).collect();
        for serial in serials {
            shell.dismiss_toast(serial);
        }
        h.run_ok();
        // The app menu with its File submenu.
        support::open_menu(&mut h, &["File"]);
        h.run_ok();
        let _ = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
        h.key_press(egui::Key::Escape);
        h.run_ok();
        h.key_press(egui::Key::Escape);
        h.run_ok();
        // The palette.
        assert_eq!(
            h.state_mut().shell_mut().dispatch("tools.palette", &json!({})),
            Outcome::Done
        );
        h.run_ok();
        h.run_ok();
        let _ = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
        h.key_press(egui::Key::Escape);
        h.run_ok();
        // A card in the Preview tab and the grid's strip.
        let shell = h.state_mut().shell_mut();
        for (action, params) in [
            ("select.set", json!({"refs": ["tag:-101F1", "tag:-102F1"]})),
            ("props.show", json!({"on": true})),
            ("props.set", json!({"row": "device/tag.counter", "value": "9"})),
        ] {
            assert_eq!(shell.dispatch(action, &params), Outcome::Done, "{action}");
        }
        h.run_ok();
        support::wait_for_page(&mut h);
        h.run_ok();
        let _ = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
        h.state_mut().shell_mut().shutdown();
        drop(h);
        drop(tmp);
    }
}

support::shard_tests!(
    dialogs_toasts_menu_palette_and_preview, 2:
    dialogs_toasts_menu_palette_and_preview_in_light_and_dark_shard_1_of_2 = 0,
    dialogs_toasts_menu_palette_and_preview_in_light_and_dark_shard_2_of_2 = 1,
);

/// The rectangle of the first node named `name` (its label, or a label node's value).
fn node_rect(h: &Harness<'_, App>, name: &str) -> Option<egui::Rect> {
    use egui_kittest::kittest::NodeT as _;
    h.root().children_recursive().find_map(|n| {
        let a = n.accesskit_node();
        (a.label().as_deref() == Some(name) || a.value().as_deref() == Some(name)).then(|| n.rect())
    })
}

/// The Messages pane's rectangle: from its toolbar to the status bar, across its tree and detail inspector.
fn messages_pane(h: &Harness<'_, App>) -> egui::Rect {
    let list = node_rect(h, "Messages navigator").expect("the Messages tree");
    let right = node_rect(h, "Message details").map_or(list.right(), |d| list.right().max(d.right()));
    let shell = h.state().shell();
    let top = shell
        .messages_counts()
        .and_then(|c| {
            let scheme = shell.messages_scheme().unwrap_or_default();
            node_rect(
                h,
                &format!(
                    "{scheme} · E {} · W {} · I {} · waived {} · pending {}",
                    c.errors, c.warnings, c.infos, c.waived, c.pending
                ),
            )
        })
        .map_or(list.top(), |r| r.top());
    // The pane ends at the status bar (it has no footer).
    let bottom = crate::messages::status_top(h) - 8.0;
    egui::Rect::from_min_max(
        egui::pos2(list.left(), top - 4.0),
        egui::pos2(right, bottom + 4.0),
    )
}

/// The Messages pane in tree mode (the sample's infos and a pending finding, then the
/// cursor on the pending finding with its detail block) and the History panel (three steps, a save marker, one undone), each cropped to its pane,
/// gated: all three in light Comfortable, the detail block in dark Compact.
/// Two shards that run side by side, a theme each.
fn messages_and_history(k: usize, of: usize) {
    let dev = device();
    let mut failures = Vec::new();
    for (theme, density) in support::shard([("light", "comfortable"), ("dark", "compact")], k, of) {
        let light = theme == "light";
        {
            let (mut h, recorder, tmp) = main_window(theme, density);
            assert_eq!(
                h.state_mut()
                    .shell_mut()
                    .dispatch("messages.show", &json!({"on": true})),
                Outcome::Done
            );
            h.run_ok();
            let shell = h.state_mut().shell_mut();
            // An unpaired interruption point on 101: a pending completeness finding there.
            assert_eq!(shell.dispatch("tool.ip", &json!({})), Outcome::Done);
            let (x, y) = {
                let sn = &shell.canvas().unwrap().page().snapper;
                sn.page_to_sheet((sn.page_of_index(60), sn.page_of_index(3)))
            };
            for (action, params) in [
                (
                    "cursor.set",
                    json!({"x_mm": x as f64 / 1e6, "y_mm": y as f64 / 1e6}),
                ),
                ("ip.name", json!({"text": "SNAP"})),
            ] {
                assert_eq!(shell.dispatch(action, &params), Outcome::Done, "{action}");
            }
            for _ in 0..3 {
                let state: serde_json::Value =
                    serde_json::from_str(&ew_viewmodel::script::state_json(shell)).unwrap();
                if state["canvas"]["ghost"]["direction"] == "target" {
                    break;
                }
                assert_eq!(shell.dispatch("tool.ip_direction", &json!({})), Outcome::Done);
            }
            for (action, params) in [("canvas.activate", json!({})), ("ui.dismiss", json!({}))] {
                assert_eq!(shell.dispatch(action, &params), Outcome::Done, "{action}");
            }
            h.run_ok();
            h.run_ok();
            let shell = h.state_mut().shell_mut();
            assert!(
                shell.messages_counts().is_some_and(|c| c.pending > 0),
                "a pending finding: {:?}",
                shell.messages_counts()
            );
            // The toast of the edit leaves on the wall clock: dismissed for a stable image.
            let serials: Vec<u64> = shell.notifications().visible().iter().map(|n| n.serial).collect();
            for serial in serials {
                shell.dismiss_toast(serial);
            }
            let pending = shell
                .shown_rows(ew_viewmodel::navigators::NavKind::Messages)
                .into_iter()
                .find(|r| r.finding.is_some_and(|f| f.pending))
                .expect("the pending row");
            // First the rows alone (no cursor, no detail block), then the cursor on the pending finding with its
            // detail block (`messages.next` would open another page and end the pending).
            for (name, cursor) in [("messages", false), ("messages-detail", true)] {
                if cursor {
                    assert_eq!(
                        h.state_mut()
                            .shell_mut()
                            .dispatch("navigator.row", &json!({"kind": "messages", "key": pending.key})),
                        Outcome::Done
                    );
                }
                h.run_ok();
                h.run_ok();
                if !light && !cursor {
                    continue;
                }
                let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
                failures.extend(record(
                    &format!("dk12-{name}-{theme}-{density}"),
                    &crop(&image, messages_pane(&h)),
                    true,
                ));
            }
            if !light {
                h.state_mut().shell_mut().shutdown();
                drop(h);
                drop(tmp);
                continue;
            }
            // History: three steps, a save, one undone.
            let shell = h.state_mut().shell_mut();
            for text in ["one", "two", "three"] {
                assert_eq!(
                    shell.dispatch(
                        "command.run",
                        &json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": "tag:-101F1"}],
                            "path": "function_text", "value": text}}),
                    ),
                    Outcome::Done
                );
            }
            for (action, params) in [
                ("file.save", json!({})),
                ("edit.undo", json!({})),
                ("history.show", json!({})),
            ] {
                assert_eq!(shell.dispatch(action, &params), Outcome::Done, "{action}");
            }
            let serials: Vec<u64> = shell.notifications().visible().iter().map(|n| n.serial).collect();
            for serial in serials {
                shell.dismiss_toast(serial);
            }
            h.run_ok();
            h.run_ok();
            let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
            let pane = h
                .get_all_by_role(egui::Role::Group)
                .find(|n| {
                    use egui_kittest::kittest::NodeT as _;
                    n.accesskit_node().label().as_deref() == Some("History")
                })
                .map(|n| n.rect())
                .expect("the History panel");
            failures.extend(record(
                &format!("dk12-history-{theme}-{density}"),
                &crop(&image, pane),
                true,
            ));
            h.state_mut().shell_mut().shutdown();
            drop(h);
            drop(tmp);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

support::shard_tests!(
    messages_and_history, 2:
    messages_and_history_in_light_with_one_dark_compact_shard_1_of_2 = 0,
    messages_and_history_in_light_with_one_dark_compact_shard_2_of_2 = 1,
);

/// A drag with the primary button from `from` by `by`, in eight steps, one frame each.
fn drag(h: &mut Harness<'_, App>, from: egui::Pos2, by: egui::Vec2) {
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.input_mut().events.push(egui::Event::PointerMoved(from));
    h.run_ok();
    h.input_mut().events.push(button(from, true));
    h.run_ok();
    for i in 1..=8 {
        let at = from + by * (i as f32 / 8.0);
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        h.run_ok();
    }
    h.input_mut().events.push(button(from + by, false));
    h.run_ok();
    // The pointer leaves the window so that no hover is painted.
    h.input_mut().events.push(egui::Event::PointerGone);
    h.run_ok();
}

/// The grid (doc 16a §6.21): the sample's Terminal strips navigator in table mode, filtered `x1021`, sorted
/// by Terminal, with the derived Potential column moved next to Terminal so that it is on show, two marked rows and
/// the cursor cell in the second (`dk12-grid-*`), then the editing cell opened on the cursor cell
/// (`dk12-grid-edit-*`; the editor opens where the cursor is, so the cursor ring and the editor are two images).
/// Cropped to the pane from its tool line to the grid's bottom, light Comfortable and dark Compact, gated.
/// Two shards that run side by side, a theme each.
fn the_data_grid(k: usize, of: usize) {
    let dev = device();
    let mut failures = Vec::new();
    for (theme, density) in support::shard([("light", "comfortable"), ("dark", "compact")], k, of) {
        {
            let (mut h, recorder, tmp) = main_window(theme, density);
            // The editor's caret blinks on the wall clock: steady for a stable image.
            h.ctx.all_styles_mut(|s| s.visuals.text_cursor.blink = false);
            let shell = h.state_mut().shell_mut();
            for (action, params) in [
                ("props.show", json!({"on": false})),
                ("navigator.show", json!({"kind": "strips"})),
                ("navigator.table", json!({"kind": "strips"})),
                // The Pos column is hidden: this image is of the grid in its as-built layout.
                ("table.columns", json!({"kind": "strips", "hide": ["pos"]})),
                // A filter without a descender: the check below measures its ink against the icon's.
                (
                    "navigator.filter",
                    json!({"kind": "strips", "text": "x1021 kind:terminal"}),
                ),
                ("navigator.sort", json!({"kind": "strips", "by": "terminal"})),
            ] {
                assert_eq!(shell.dispatch(action, &params), Outcome::Done, "{action}");
            }
            // The derived Potential column right after Terminal.
            let order: Vec<String> = {
                let nav = shell.nav(ew_viewmodel::navigators::NavKind::Strips).unwrap();
                let table = nav.table().unwrap();
                let movable: Vec<&ew_viewmodel::ew_api::output::NavColumn> = nav
                    .table_mode()
                    .unwrap()
                    .shown_columns(table)
                    .into_iter()
                    .map(|c| &table.columns[c])
                    .filter(|c| !c.key_column)
                    .collect();
                let derived = movable
                    .iter()
                    .find(|c| c.derived)
                    .map(|c| c.key.clone())
                    .expect("a derived column on show");
                let mut order: Vec<String> = movable
                    .iter()
                    .map(|c| c.key.clone())
                    .filter(|k| *k != derived)
                    .collect();
                order.insert(1, derived);
                order
            };
            for (action, params) in [
                ("table.columns", json!({"kind": "strips", "order": order})),
                ("ui.focus", json!({"area": "navigator", "kind": "strips"})),
            ] {
                assert_eq!(shell.dispatch(action, &params), Outcome::Done, "{action}");
            }
            support::settle(&mut h);
            // The left column dragged 200 points wider by its splitter, so that the derived column is on show.
            let splitter = h
                .get_all_by_role(egui::Role::Splitter)
                .find(|n| {
                    use egui_kittest::kittest::NodeT as _;
                    n.accesskit_node()
                        .label()
                        .is_some_and(|l| l.ends_with(" and Page view"))
                })
                .map(|n| n.rect().center())
                .expect("the left column's splitter");
            drag(&mut h, splitter, egui::vec2(200.0, 0.0));
            support::settle(&mut h);
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Home);
            support::settle(&mut h);
            h.key_press(egui::Key::ArrowRight);
            support::settle(&mut h);
            h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowDown);
            support::settle(&mut h);
            let shell = h.state_mut().shell_mut();
            assert_eq!(
                shell
                    .nav(ew_viewmodel::navigators::NavKind::Strips)
                    .unwrap()
                    .marked()
                    .len(),
                2,
                "two marked rows"
            );
            let serials: Vec<u64> = shell.notifications().visible().iter().map(|n| n.serial).collect();
            for serial in serials {
                shell.dismiss_toast(serial);
            }
            for (name, edit) in [("grid", false), ("grid-edit", true)] {
                if edit {
                    assert_eq!(
                        h.state_mut()
                            .shell_mut()
                            .dispatch("table.edit", &json!({"kind": "strips"})),
                        Outcome::Done
                    );
                }
                h.run_ok();
                h.run_ok();
                let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
                let grid = node_rect(&h, "Terminal strips table").expect("the grid");
                let top = node_rect(&h, "Table").map_or(grid.top(), |r| r.top());
                let pane = egui::Rect::from_min_max(
                    egui::pos2(grid.left(), top - 4.0),
                    egui::pos2(grid.right(), grid.bottom()),
                );
                if !edit {
                    // Doc 16a §6.5: the filter's text is centred on the field like its leading icon (it sat 3 px high).
                    let field = h
                        .get_all_by_role(egui::Role::TextInput)
                        .map(|n| n.rect())
                        .find(|r| (r.center().y - (top + 12.0)).abs() < 16.0 && r.left() > grid.left())
                        .expect("the filter field");
                    let (icon, text) = (
                        ink_centre(&image, field, field.left() + 6.0, field.left() + 24.0),
                        ink_centre(&image, field, field.left() + 28.0, field.left() + 60.0),
                    );
                    assert!(
                        (icon - text).abs() <= 1.0,
                        "{theme} {density}: filter text centre {text}, icon centre {icon}"
                    );
                }
                failures.extend(record(
                    &format!("dk12-{name}-{theme}-{density}"),
                    &crop(&image, pane),
                    true,
                ));
            }
            h.state_mut().shell_mut().shutdown();
            drop(h);
            drop(tmp);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

support::shard_tests!(
    the_data_grid, 2:
    the_data_grid_in_light_comfortable_and_dark_compact_shard_1_of_2 = 0,
    the_data_grid_in_light_comfortable_and_dark_compact_shard_2_of_2 = 1,
);

/// Dismisses every toast on show: they leave on the wall clock, so no gated image may show one.
fn dismiss_toasts(h: &mut Harness<'_, App>) {
    let shell = h.state_mut().shell_mut();
    let serials: Vec<u64> = shell.notifications().visible().iter().map(|n| n.serial).collect();
    for serial in serials {
        shell.dismiss_toast(serial);
    }
}

/// The smallest rectangle around `rects`, grown by `margin` on every side.
fn around(rects: impl IntoIterator<Item = egui::Rect>, margin: f32) -> egui::Rect {
    rects
        .into_iter()
        .reduce(|a, b| a.union(b))
        .expect("at least one rectangle")
        .expand(margin)
}

/// CP6: every dialog of the shell one by one that the sample opens with one action, each cropped to the dialog's
/// frame with its shadow, light Comfortable, gated. Not here: the quit prompt (`part4-dialog-toast-*`)
/// and the three dialogs that need a fixture (the recovery dialog, the question of discarding its journal and the
/// purge question), gated by [`the_fixture_dialogs_in_light`]. Two shards that run
/// side by side, each in a window of its own.
fn cp6_every_dialog(k: usize, of: usize) {
    if !compares_footer_pictures() {
        return;
    }
    let dev = device();
    let mut failures = Vec::new();
    {
        let theme = "light";
        let (mut h, recorder, tmp) = main_window(theme, "comfortable");
        // The fields' caret blinks on the wall clock: steady for a stable image.
        h.ctx.all_styles_mut(|s| s.visuals.text_cursor.blink = false);
        for (name, action) in support::shard(
            [
                ("about", "help.about"),
                ("shortcuts", "help.shortcuts"),
                ("notices", "help.notices"),
                ("goto", "nav.goto"),
                ("save-layout", "view.workspace_save"),
                ("new-page", "page.new"),
                ("new-structure", "structure.new"),
                ("new-external-ref", "external_ref.new"),
                ("renumber-pages", "pages.renumber"),
                ("renumber-devices", "devices.renumber"),
            ],
            k,
            of,
        ) {
            assert_eq!(
                h.state_mut().shell_mut().dispatch(action, &json!({})),
                Outcome::Done,
                "{action}"
            );
            failures.extend(shoot_dialog(
                &dev,
                &mut h,
                &recorder,
                &format!("cp6-dialog-{name}-{theme}"),
            ));
            let _ = h.state_mut().shell_mut().dispatch("ui.dismiss", &json!(null));
            h.run_ok();
            assert!(h.state().shell().dialog().is_none(), "{action}: dismissed");
        }
        h.state_mut().shell_mut().shutdown();
        drop(h);
        drop(tmp);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

support::shard_tests!(
    cp6_every_dialog, 2:
    cp6_every_dialog_one_by_one_in_light_shard_1_of_2 = 0,
    cp6_every_dialog_one_by_one_in_light_shard_2_of_2 = 1,
);

/// Records the open dialog as `name`, cropped to the dialog's frame with its shadow, gated; the toasts (they leave on
/// the wall clock) are dismissed first.
fn shoot_dialog(
    dev: &ew_render2d::gpu::HeadlessDevice,
    h: &mut Harness<'static, App>,
    recorder: &offscreen::Recorder,
    name: &str,
) -> Option<String> {
    dismiss_toasts(h);
    // A few frames: the modal's area sizes itself and centres on the frames after it opens.
    for _ in 0..4 {
        h.run_ok();
    }
    assert!(h.state().shell().dialog().is_some(), "{name}: a dialog");
    let area = h
        .ctx
        .memory(|m| m.area_rect(egui::Id::unique("ew-dialog")))
        .expect("the dialog's area");
    // A footer wider than the dialog grows to the left of the area's rectangle (the About dialog's four buttons): the
    // footer row's buttons (the lowest row of buttons inside the area, and the buttons on its line) are taken in.
    let all: Vec<egui::Rect> = h.get_all_by_role(egui::Role::Button).map(|n| n.rect()).collect();
    let footer_top = all
        .iter()
        .filter(|r| area.contains_rect(**r))
        .map(|r| r.top())
        .fold(f32::NEG_INFINITY, f32::max);
    let frame = around(
        std::iter::once(area).chain(
            all.into_iter()
                .filter(|r| (r.top() - footer_top).abs() < 1.0 && r.right() > area.left() - 300.0),
        ),
        0.0,
    );
    let image = offscreen::render(dev, &h.ctx, h.output(), recorder);
    record(name, &crop(&image, frame.expand(24.0)), true)
}

/// The last change of the recovery fixture's journal: 2026-10-28 12:00 UTC, in epoch milliseconds.
const FIXTURE_LAST_CHANGE_MS: u64 = 1_793_188_800_000;

/// The recovery dialog's now in the fixture: two hours after [`FIXTURE_LAST_CHANGE_MS`].
const FIXTURE_NOW_MS: u64 = FIXTURE_LAST_CHANGE_MS + 2 * 3_600_000;

/// Sets the time of every transaction in the journals under `dir` to `t` (epoch milliseconds): a journal's `tx` line
/// carries the wall clock of its write, and the recovery dialog shows the newest.
fn pin_journal_times(dir: &std::path::Path, t: u64) {
    const KEY: &str = r#","t":"#;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            pin_journal_times(&path, t);
            continue;
        }
        let in_journal = path.components().any(|c| c.as_os_str() == "journal");
        if !in_journal || path.extension().is_none_or(|e| e != "jsonl") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let mut pinned = String::with_capacity(text.len());
        for line in text.split_inclusive('\n') {
            let at = if line.starts_with(r#"{"j":"tx","#) {
                line.find(KEY)
            } else {
                None
            };
            match at {
                Some(at) => {
                    let digits = at + KEY.len();
                    let end = digits
                        + line[digits..]
                            .find(|c: char| !c.is_ascii_digit())
                            .expect("a value after the time");
                    pinned.push_str(&line[..digits]);
                    pinned.push_str(&t.to_string());
                    pinned.push_str(&line[end..]);
                }
                None => pinned.push_str(line),
            }
        }
        std::fs::write(&path, pinned).unwrap();
    }
}

/// CP6: the three dialogs that need a fixture, each cropped to the dialog's frame with its shadow, light
/// Comfortable, gated: the recovery dialog (an earlier session's journal on a copy of the sample, its last change
/// pinned to 2026-10-28 12:00 UTC and the dialog's clock to two hours later), the question of discarding that journal
/// (Discard… of the recovery dialog) and the purge question (a copy of the sample whose first new logo was replaced and saved,
/// re-opened).
#[test]
fn the_fixture_dialogs_in_light() {
    use ew_viewmodel::shell::Dialog;
    if !compares_footer_pictures() {
        return;
    }
    let dev = device();
    let mut failures = Vec::new();
    {
        let theme = "light";
        // The recovery dialog and the question of discarding the journal.
        let tmp = Tmp::new();
        let dir = tmp.sample("s.ew");
        {
            let mut crashed = ShellModel::new(Mode::Gui, tmp.config());
            for (action, params) in [
                ("file.open", json!({ "dir": dir.to_string_lossy() })),
                (
                    "command.run",
                    json!({"cmd": "page.create", "params": {"number": 996}}),
                ),
            ] {
                assert_eq!(crashed.dispatch(action, &params), Outcome::Done, "{action}");
            }
            // A dirty end without a clean close: the journal stays.
            crashed.shutdown();
        }
        pin_journal_times(&tmp.0, FIXTURE_LAST_CHANGE_MS);
        let (mut h, recorder) = window_on(tmp.config(), dir, theme, "comfortable", 1.0, false, WINDOW);
        h.ctx.all_styles_mut(|s| s.visuals.text_cursor.blink = false);
        ew_ui::set_now_for_tests(&h.ctx, FIXTURE_NOW_MS);
        assert!(
            matches!(
                h.state().shell().dialog(),
                Some(Dialog::Recovery {
                    last_change_ms: FIXTURE_LAST_CHANGE_MS,
                    ..
                })
            ),
            "{:?}",
            h.state().shell().dialog()
        );
        failures.extend(shoot_dialog(
            &dev,
            &mut h,
            &recorder,
            &format!("cp6-dialog-recovery-{theme}"),
        ));
        assert!(h.query_by_label("Last change: 2 hours ago").is_some());
        assert!(h.query_by_label_contains("2026-10-28 12:00 UTC").is_some());
        assert_eq!(
            h.state_mut()
                .shell_mut()
                .dispatch("file.discard_journal", &json!({})),
            Outcome::Done
        );
        assert_eq!(h.state().shell().dialog(), Some(&Dialog::ConfirmJournalDiscard));
        failures.extend(shoot_dialog(
            &dev,
            &mut h,
            &recorder,
            &format!("cp6-dialog-journal-discard-{theme}"),
        ));
        h.state_mut().shell_mut().shutdown();
        drop(h);
        drop(tmp);

        // The purge question: the first logo is unused once the project is re-opened (the undo history named it).
        let tmp = Tmp::new();
        let dir = tmp.sample("s.ew");
        {
            let mut shell = ShellModel::new(Mode::Gui, tmp.config());
            let logo = |svg: &str| {
                json!({"cmd": "project.company.set",
                    "params": {"logo": ew_viewmodel::ew_api::base64_encode(svg.as_bytes())}})
            };
            for (action, params) in [
                ("file.open", json!({ "dir": dir.to_string_lossy() })),
                (
                    "command.run",
                    logo(r#"<svg viewBox="0 0 8 2"><rect width="8" height="2"/></svg>"#),
                ),
                ("file.save", json!({})),
                (
                    "command.run",
                    logo(r#"<svg viewBox="0 0 3 3"><circle r="1"/></svg>"#),
                ),
                ("file.save", json!({})),
                ("file.close", json!({})),
            ] {
                assert_eq!(shell.dispatch(action, &params), Outcome::Done, "{action}");
            }
            shell.shutdown();
        }
        let (mut h, recorder) = window_on(tmp.config(), dir, theme, "comfortable", 1.0, true, WINDOW);
        h.ctx.all_styles_mut(|s| s.visuals.text_cursor.blink = false);
        assert_eq!(
            h.state_mut()
                .shell_mut()
                .dispatch("project.purge_assets", &json!({})),
            Outcome::Done
        );
        assert!(matches!(
            h.state().shell().dialog(),
            Some(Dialog::ConfirmPurge { .. })
        ));
        failures.extend(shoot_dialog(
            &dev,
            &mut h,
            &recorder,
            &format!("cp6-dialog-purge-{theme}"),
        ));
        let _ = h.state_mut().shell_mut().dispatch("ui.dismiss", &json!(null));
        h.run_ok();
        h.state_mut().shell_mut().shutdown();
        drop(h);
        drop(tmp);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The rectangles of the buttons named one of `labels`.
fn buttons(h: &Harness<'_, App>, labels: &[&str]) -> Vec<egui::Rect> {
    use egui_kittest::kittest::NodeT as _;
    h.get_all_by_role(egui::Role::Button)
        .filter(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| labels.contains(&l.as_str()))
        })
        .map(|n| n.rect())
        .collect()
}

/// CP9: the quick-fix card in the Messages pane (EW-CORE-023's fix on folio 102, cropped to the pane with the
/// card) and the table card in the Terminal strips pane (a paste onto a read-only cell, cropped to the grid with the
/// card), light Comfortable, gated.
#[test]
fn the_quick_fix_card_and_the_table_card_in_light() {
    if !compares_footer_pictures() {
        return;
    }
    let dev = device();
    let mut failures = Vec::new();
    {
        let theme = "light";
        // The quick-fix card.
        let (mut h, recorder, tmp) = main_window(theme, "comfortable");
        let shell = h.state_mut().shell_mut();
        assert_eq!(
            shell.dispatch("page.goto", &json!({"folio": "102"})),
            Outcome::Done
        );
        let page = shell
            .page_rows()
            .iter()
            .find(|r| r.folio == "102")
            .map(|r| r.id.to_string())
            .expect("folio 102");
        for (action, params) in [
            (
                "command.run",
                json!({"cmd": "fields.set", "params": {"kind": "page", "targets": [page],
                    "path": "description_override", "value": "Overridden"}}),
            ),
            ("messages.show", json!({"on": true})),
        ] {
            assert_eq!(shell.dispatch(action, &params), Outcome::Done, "{action}");
        }
        let key = shell
            .nav(ew_viewmodel::navigators::NavKind::Messages)
            .and_then(|n| n.table())
            .and_then(|t| {
                t.nodes
                    .iter()
                    // the page override's fix (EW-CORE-023), the sample's one finding with a fix
                    .find(|n| n.badges.iter().any(|b| b == "fix"))
                    .map(|n| n.key.clone())
            })
            .expect("a finding with a fix");
        // Every card opens the Preview tab (closing it cancels the card), where the inline card stands as its strip:
        // the Messages tab brought back to the front shows the card's strip.
        assert_eq!(
            shell.dispatch("messages.fix", &json!({"key": key})),
            Outcome::Done
        );
        support::settle(&mut h);
        h.get_by_role_and_label(egui::Role::Button, "Messages").click();
        support::settle(&mut h);
        // The pointer leaves the window so that no hover is painted.
        h.input_mut().events.push(egui::Event::PointerGone);
        dismiss_toasts(&mut h);
        support::wait_for_page(&mut h);
        h.run_ok();
        h.run_ok();
        assert!(
            h.state().shell().properties().card().is_some(),
            "the quick-fix card"
        );
        // The "Infos" group title drawn in the accent is the cursor row (a cursor row's title takes the
        // selection colour, as the Pages list's), not a group title in the wrong colour: the sample's findings are
        // infos.
        let cursor = h
            .state()
            .shell()
            .nav_cursor(ew_viewmodel::navigators::NavKind::Messages);
        assert!(
            cursor.as_deref().is_some_and(|k| k.ends_with("severity:info")),
            "the Messages cursor is on the Infos group: {cursor:?}"
        );
        let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
        let mut parts = vec![messages_pane(&h)];
        parts.extend(buttons(&h, &["Apply", "Cancel"]));
        failures.extend(record(
            &format!("cp9-fix-card-{theme}"),
            &crop(&image, around(parts, 4.0)),
            true,
        ));
        h.state_mut().shell_mut().shutdown();
        drop(h);
        drop(tmp);

        // The table card.
        let (mut h, recorder, tmp) = main_window(theme, "comfortable");
        let shell = h.state_mut().shell_mut();
        for (action, params) in [
            ("props.show", json!({"on": false})),
            ("navigator.show", json!({"kind": "strips"})),
            ("navigator.table", json!({"kind": "strips"})),
            (
                "navigator.filter",
                json!({"kind": "strips", "text": "strip:-X1021 kind:terminal"}),
            ),
            ("navigator.sort", json!({"kind": "strips", "by": "terminal"})),
            ("ui.focus", json!({"area": "navigator", "kind": "strips"})),
        ] {
            assert_eq!(shell.dispatch(action, &params), Outcome::Done, "{action}");
        }
        support::settle(&mut h);
        h.event(egui::Event::Paste("X".into()));
        support::settle(&mut h);
        assert!(h.state().shell().table_gesture().is_some(), "the table card");
        dismiss_toasts(&mut h);
        h.run_ok();
        h.run_ok();
        let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
        let grid = node_rect(&h, "Terminal strips table").expect("the grid");
        let top = node_rect(&h, "Table").map_or(grid.top(), |r| r.top());
        let mut parts = vec![egui::Rect::from_min_max(egui::pos2(grid.left(), top), grid.max)];
        // The card's buttons, not the Preview tab's.
        parts.extend(
            buttons(&h, &["Apply", "Cancel", "Leave out"])
                .into_iter()
                .filter(|r| r.right() <= grid.right()),
        );
        failures.extend(record(
            &format!("cp9-table-card-{theme}"),
            &crop(&image, around(parts, 4.0)),
            true,
        ));
        h.state_mut().shell_mut().shutdown();
        drop(h);
        drop(tmp);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Doc 16a §6.4: the bottom dock with Messages and History open, History active, cropped to the
/// dock's tab bar, light Comfortable, gated.
#[test]
fn the_bottom_dock_tab_bar_in_light() {
    let dev = device();
    let mut failures = Vec::new();
    {
        let theme = "light";
        let (mut h, recorder, tmp) = main_window(theme, "comfortable");
        let shell = h.state_mut().shell_mut();
        for action in ["messages.show", "history.show"] {
            assert_eq!(shell.dispatch(action, &json!({})), Outcome::Done, "{action}");
        }
        dismiss_toasts(&mut h);
        support::settle(&mut h);
        h.run_ok();
        let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
        let pane = h
            .get_all_by_role(egui::Role::Group)
            .find(|n| {
                use egui_kittest::kittest::NodeT as _;
                n.accesskit_node().label().as_deref() == Some("History")
            })
            .map(|n| n.rect())
            .expect("the History panel");
        let tabs: Vec<egui::Rect> = h
            .get_all_by_role(egui::Role::Button)
            .filter_map(|n| {
                use egui_kittest::kittest::NodeT as _;
                let label = n.accesskit_node().label()?;
                let r = n.rect();
                ((label.starts_with("Messages") || label.starts_with("History"))
                    && r.bottom() <= pane.top() + 1.0
                    && r.top() >= pane.top() - 60.0)
                    .then_some(r)
            })
            .collect();
        assert!(tabs.len() >= 2, "two dock tabs: {tabs:?}");
        let bar = around(tabs, 0.0);
        let bar = egui::Rect::from_min_max(
            egui::pos2(pane.left(), bar.top()),
            egui::pos2(pane.right(), bar.bottom() + 1.0),
        );
        let strip = crop(&image, bar);
        // The bar's top rows between the tabs and the right-hand buttons are its plain fill: no band from the page
        // view's floating HUD (its shadow used to spill onto the bar).
        let at = |x: u32, y: u32| {
            let i = ((y * strip.width + x) * 4) as usize;
            strip.pixels[i..i + 3].to_vec()
        };
        let fill = at(strip.width / 2, strip.height / 2);
        for y in 0..3 {
            for x in strip.width / 5..strip.width * 4 / 5 {
                assert_eq!(at(x, y), fill, "{theme}: the tab bar's fill at ({x}, {y})");
            }
        }
        failures.extend(record(&format!("dock-tabs-{theme}-comfortable"), &strip, true));
        h.state_mut().shell_mut().shutdown();
        drop(h);
        drop(tmp);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Doc 16a §6.24: the chip line "Not on this page" with its pill jump chips, for the valve terminal -201K1 selected
/// on folio 102 (its representations are on 201 and 105), cropped to the chip line, light Comfortable, gated.
#[test]
fn the_chip_line_in_light() {
    let dev = device();
    let mut failures = Vec::new();
    {
        let theme = "light";
        let (mut h, recorder, tmp) = main_window(theme, "comfortable");
        let shell = h.state_mut().shell_mut();
        for (action, params) in [
            ("navigator.show", json!({"kind": "devices"})),
            ("page.goto", json!({"folio": "102"})),
        ] {
            assert_eq!(shell.dispatch(action, &params), Outcome::Done, "{action}");
        }
        support::wait_for_page(&mut h);
        // -201K1 is placed on 201 and 105: revealed by its row, then marked (the navigator's selection makes the chips).
        let shell = h.state_mut().shell_mut();
        let key = shell
            .nav(ew_viewmodel::navigators::NavKind::Devices)
            .and_then(|n| n.table())
            .and_then(|t| {
                t.nodes
                    .iter()
                    .find(|n| n.role == ew_viewmodel::navigators::NavRole::Device && n.label == "-201K1")
                    .map(|n| n.key.clone())
            })
            .expect("the -201K1 row");
        for (action, params) in [
            ("navigator.row", json!({"kind": "devices", "key": key})),
            ("navigator.select", json!({"kind": "devices", "keys": [key]})),
        ] {
            assert_eq!(shell.dispatch(action, &params), Outcome::Done, "{action}");
        }
        dismiss_toasts(&mut h);
        support::settle(&mut h);
        h.run_ok();
        assert!(!h.state().shell().chips().is_empty(), "chips for -201K1");
        let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
        let mut parts = vec![node_rect(&h, "Not on this page:").expect("the chip line's label")];
        parts.extend(h.get_all_by_role(egui::Role::Button).filter_map(|n| {
            use egui_kittest::kittest::NodeT as _;
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.starts_with("Go to page "))
                .then(|| n.rect())
        }));
        failures.extend(record(
            &format!("chip-line-{theme}-comfortable"),
            &crop(&image, around(parts, 4.0)),
            true,
        ));
        h.state_mut().shell_mut().shutdown();
        drop(h);
        drop(tmp);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Dispatches `action` with `params` on the window's shell; it must be done.
fn act(h: &mut Harness<'_, App>, action: &str, params: serde_json::Value) {
    let outcome = h.state_mut().shell_mut().dispatch(action, &params);
    assert_eq!(outcome, Outcome::Done, "{action} {params}");
}

/// The page point and the sheet point of grid index `k` on the focused page.
fn grid_points(h: &Harness<'_, App>, k: (i64, i64)) -> ((i64, i64), (i64, i64)) {
    let sn = &h.state().shell().canvas().unwrap().page().snapper;
    let p = (sn.page_of_index(k.0), sn.page_of_index(k.1));
    (p, sn.page_to_sheet(p))
}

/// A press and a release with Alt (no autoconnect wires) at grid index `k`.
fn place_at(h: &mut Harness<'_, App>, k: (i64, i64)) {
    let (_, s) = grid_points(h, k);
    let at = json!({"x_mm": s.0 as f64 / 1e6, "y_mm": s.1 as f64 / 1e6, "alt": true});
    act(h, "canvas.press", at.clone());
    act(h, "canvas.release", at);
}

/// The representation at grid index `k`: its ID and the tag it prints.
fn rep_at(h: &Harness<'_, App>, k: (i64, i64)) -> (String, String) {
    let (p, _) = grid_points(h, k);
    let t = std::sync::Arc::clone(&h.state().shell().canvas().unwrap().page().tables);
    let rep = t.reps.iter().find(|r| r.pos == p).expect("a representation");
    let label = &t.cps.iter().find(|c| c.rep == rep.id).unwrap().label;
    (rep.id.to_string(), label.rsplit_once(':').unwrap().0.to_owned())
}

/// Doc 16a §6.22, second use: the Place tool holding a NO contact on folio 101 with the Join chooser
/// open: "New device", a slot row ("slot 13-14", a relay whose contact was deleted) and the relays as "auxiliary"
/// rows, the slot row active; cropped to the popup with its shadow, light Comfortable, gated.
#[test]
fn the_join_chooser_in_light() {
    let dev = device();
    let mut failures = Vec::new();
    {
        let theme = "light";
        let (mut h, recorder, tmp) = main_window(theme, "comfortable");
        // Two relays on the empty right of the sample's folio 101; the second gets a slot (a contact placed, then deleted).
        for k in [(90, 30), (90, 40)] {
            act(
                &mut h,
                "place.pick",
                json!({"symbol": "ew.iec.coil@qet10", "letter": "K"}),
            );
            place_at(&mut h, k);
            act(&mut h, "ui.dismiss", json!({}));
        }
        let (_, k2) = rep_at(&h, (90, 40));
        act(
            &mut h,
            "place.pick",
            json!({"symbol": "ew.iec.contact-no@qet10", "device": k2}),
        );
        place_at(&mut h, (96, 40));
        act(&mut h, "ui.dismiss", json!({}));
        let (contact, _) = rep_at(&h, (96, 40));
        act(&mut h, "select.set", json!({"ids": [contact]}));
        act(&mut h, "edit.delete_selection", json!({}));
        act(&mut h, "ui.dismiss", json!({}));
        act(
            &mut h,
            "place.pick",
            json!({"symbol": "ew.iec.contact-no@qet10", "letter": "K"}),
        );
        act(&mut h, "place.join", json!({}));
        act(&mut h, "chooser.row", json!({"step": 1}));
        // The page image of the edited page behind the popup's shadow (the render worker is slower under load).
        support::wait_for_page(&mut h);
        let ch = h.state().shell().chooser().expect("the chooser").clone();
        assert_eq!(ch.rows[0].name, "New device");
        assert_eq!((ch.row, ch.rows[1].kind.as_str()), (1, "slot 13-14"));
        // A device's row says what the device is (its main symbol's name), never "auxiliary".
        assert!(
            ch.rows
                .iter()
                .any(|r| r.name == "-101Q1" && r.kind == "Switch, 3 poles, manual actuator"),
            "{:?}",
            ch.rows
        );
        assert!(ch.rows.iter().all(|r| r.kind != "auxiliary"), "{:?}", ch.rows);
        // The active row's object, -K2's coil, has the hover outline (doc 16a §6.22, §7.1).
        let (coil, _) = rep_at(&h, (90, 40));
        let shell = h.state().shell();
        let c = shell.canvas().unwrap();
        let outline = c
            .page()
            .entities
            .iter()
            .find(|(e, _)| e.0.to_string() == coil)
            .map(|(_, r)| *r);
        assert_eq!(ew_viewmodel::canvas::hover_rect(shell, 0, c), outline);
        assert!(outline.is_some());
        dismiss_toasts(&mut h);
        support::settle(&mut h);
        h.run_ok();
        let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
        let area = egui::Id::unique("join-chooser").with("area");
        let popup = h.ctx.memory(|m| m.area_rect(area)).expect("the chooser's popup");
        // The popup's shadow (elevation.1) spills a few points around its frame.
        failures.extend(record(
            &format!("join-chooser-{theme}-comfortable"),
            &crop(&image, popup.expand(16.0)),
            true,
        ));
        h.state_mut().shell_mut().shutdown();
        drop(h);
        drop(tmp);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Doc 16a §6.8: the Properties header of a changeover contact of a relay placed from
/// EW-GEN-RLY-1 on folio 101, whose open findings are more than two: one count chip per severity at the right, the title kept whole at the left,
/// the filter icon beside them and the fact line and the Key rows under them; cropped to the header and the first
/// rows, light Comfortable, gated.
#[test]
fn the_properties_header_with_many_findings_in_light() {
    let dev = device();
    let mut failures = Vec::new();
    {
        let theme = "light";
        let (mut h, recorder, tmp) = main_window(theme, "comfortable");
        act(&mut h, "place.pick", json!({"part": "EW-GEN-RLY-1"}));
        place_at(&mut h, (60, 30));
        act(&mut h, "ui.dismiss", json!({}));
        let (_, tag) = rep_at(&h, (60, 30));
        // A changeover contact of the relay, its three points open: three warnings beside the coil's two.
        act(
            &mut h,
            "place.pick",
            json!({"symbol": "ew.iec.contact-co@qet10", "device": tag}),
        );
        place_at(&mut h, (68, 30));
        act(&mut h, "ui.dismiss", json!({}));
        let (contact, _) = rep_at(&h, (68, 30));
        act(&mut h, "select.set", json!({"ids": [contact]}));
        act(&mut h, "props.show", json!({"on": true}));
        dismiss_toasts(&mut h);
        support::settle(&mut h);
        support::wait_for_page(&mut h);
        h.run_ok();
        let findings = {
            let shell = h.state().shell();
            let sheet = shell.properties().sheet().expect("a sheet");
            assert_eq!(sheet.header.title, tag);
            sheet.header.findings.clone()
        };
        assert!(findings.len() > 2, "{findings:?}");
        let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
        // One chip per severity, named "<n> <Words>: <rule>: <message>; …", and the title's own node.
        let chips: Vec<String> = {
            use egui_kittest::kittest::NodeT as _;
            h.root()
                .children_recursive()
                .filter_map(|n| {
                    let a = n.accesskit_node();
                    a.label().or_else(|| a.value())
                })
                // Findings pending on the editing page count as one chip of pending findings, as the Messages pane
                // counts them.
                .filter(|l| {
                    l.contains(" Warnings: ") || l.contains(" Errors: ") || l.contains(" pending finding")
                })
                .collect()
        };
        assert!(!chips.is_empty() && chips.len() <= 3, "{chips:?}");
        let title = node_rect(&h, &tag).expect("the header's title");
        let right = h
            .get_all_by_role(egui::Role::Splitter)
            .find(|n| {
                use egui_kittest::kittest::NodeT as _;
                n.accesskit_node()
                    .label()
                    .is_some_and(|l| l.ends_with(" and Page view"))
            })
            .map(|n| n.rect().left())
            .expect("the left column's splitter");
        assert!(
            title.right() <= right,
            "the title stays in the pane: {title:?}, {right}"
        );
        let region = egui::Rect::from_min_max(
            egui::pos2(title.left() - 24.0, title.top() - 40.0),
            egui::pos2(right, title.bottom() + 200.0),
        );
        failures.extend(record(
            &format!("props-header-findings-{theme}-comfortable"),
            &crop(&image, region),
            true,
        ));
        h.state_mut().shell_mut().shutdown();
        drop(h);
        drop(tmp);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Doc 16 §6.1, 16a §6.8: Project properties as the project's face lays them out: its Key rows, People and dates and
/// Drawing open, Standards, Supply and Workshop one line each with their values; cropped to the pane, light
/// Comfortable, gated.
#[test]
fn the_project_properties_in_light() {
    let dev = device();
    let (mut h, recorder, _tmp) = main_window("light", "comfortable");
    act(&mut h, "props.show", json!({"on": true}));
    act(&mut h, "props.project", json!({}));
    dismiss_toasts(&mut h);
    support::settle(&mut h);
    support::wait_for_page(&mut h);
    h.run_ok();
    let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
    let pane = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| {
            use egui_kittest::kittest::NodeT as _;
            n.accesskit_node().label().as_deref() == Some("Properties")
        })
        .map(|n| n.rect())
        .expect("the Properties pane");
    let failure = record("props-project-light-comfortable", &crop(&image, pane), true);
    h.state_mut().shell_mut().shutdown();
    assert_eq!(failure, None);
}

/// Doc 16a §6.18: the quick-access Save button's tooltip, cropped to the button and the tooltip under it,
/// light Comfortable, gated: the tooltip is drawn on `color.surface.inverse` with `color.text.on_inverse`.
#[test]
fn the_save_tooltip_in_light() {
    let dev = device();
    let mut failures = Vec::new();
    {
        let theme = "light";
        let (mut h, recorder, tmp) = main_window(theme, "comfortable");
        dismiss_toasts(&mut h);
        support::settle(&mut h);
        let save = h
            .get_all_by_role(egui::Role::Button)
            .find(|n| {
                use egui_kittest::kittest::NodeT as _;
                n.accesskit_node().label().as_deref() == Some("Save")
            })
            .map(|n| n.rect())
            .expect("the Save button");
        h.hover_at(save.center());
        for _ in 0..60 {
            h.step();
        }
        h.run_ok();
        let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
        // The tooltip's fill beside its text is the inverse surface: dark in light.
        // Its text ends with how to open the command's page.
        let label = node_rect(&h, "Save (Ctrl+S)\nF1: help").expect("the tooltip's text");
        let fill = luma(&image, (label.left() - 4.0) as u32, label.center().y as u32);
        assert!(fill < 80.0, "light: the tooltip's fill is dark ({fill})");
        let region =
            egui::Rect::from_min_size(save.left_top() - egui::vec2(8.0, 8.0), egui::vec2(360.0, 120.0));
        failures.extend(record(
            &format!("tooltip-save-{theme}"),
            &crop(&image, region),
            true,
        ));
        h.state_mut().shell_mut().shutdown();
        drop(h);
        drop(tmp);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Four window details, each in its own window on a fresh copy of the sample (their
/// edits would show in each other's crops), light Comfortable, gated. Four shards that run side by side, a detail each.
fn the_window_details(k: usize, of: usize) {
    type Detail = fn(&ew_render2d::gpu::HeadlessDevice, &mut Vec<String>);
    let details: [Detail; 4] = [
        the_place_ghost_wires_and_hud_hint,
        the_counted_toasts,
        the_wire_marker_row,
        the_potential_name_cell,
    ];
    let dev = device();
    let mut failures = Vec::new();
    for detail in support::shard(details, k, of) {
        detail(&dev, &mut failures);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

support::shard_tests!(
    the_window_details, 4:
    the_window_details_in_light_shard_1_of_4 = 0,
    the_window_details_in_light_shard_2_of_4 = 1,
    the_window_details_in_light_shard_3_of_4 = 2,
    the_window_details_in_light_shard_4_of_4 = 3,
);

/// The Place tool holding a NO contact between two contacts on folio 101, its ghost facing both
/// with the wires autoconnect will draw, and the HUD saying how many and how to place without them; cropped to the
/// page pane, light Comfortable.
fn the_place_ghost_wires_and_hud_hint(dev: &ew_render2d::gpu::HeadlessDevice, failures: &mut Vec<String>) {
    {
        let theme = "light";
        let (mut h, recorder, tmp) = main_window(theme, "comfortable");
        let pick = json!({"symbol": "ew.iec.contact-no@qet10", "letter": "K"});
        // Two contacts one above the other without wires (as `designations_and_ip_renames`'s test places them).
        // Right of the sample's supply drawing, where the page is empty.
        for k in [(90, 38), (90, 52)] {
            act(&mut h, "place.pick", pick.clone());
            place_at(&mut h, k);
            act(&mut h, "ui.dismiss", json!({}));
        }
        act(&mut h, "place.pick", pick);
        let (_, s) = grid_points(&h, (90, 43));
        act(
            &mut h,
            "cursor.set",
            json!({"x_mm": s.0 as f64 / 1e6, "y_mm": s.1 as f64 / 1e6}),
        );
        let hud = ew_viewmodel::command_bar::hud(h.state().shell());
        assert!(hud.prompt.contains("places without"), "{}", hud.prompt);
        support::wait_for_page(&mut h);
        dismiss_toasts(&mut h);
        support::settle(&mut h);
        h.run_ok();
        let image = offscreen::render(dev, &h.ctx, h.output(), &recorder);
        let (_, hud_rect, pane) = h.state().command_surface_rects();
        let (hud_rect, pane) = (hud_rect.expect("the HUD"), pane.expect("the page pane"));
        // The canvas with the HUD floating over its foot, where the prompt reads.
        assert!(pane.contains_rect(hud_rect), "the HUD over the canvas");
        failures.extend(record(
            &format!("place-wires-{theme}-comfortable"),
            &crop(&image, pane.union(hud_rect.expand(4.0))),
            true,
        ));
        h.state_mut().shell_mut().shutdown();
        drop(h);
        drop(tmp);
    }
}

/// The counted toasts one after the other, Run checks by severity (`check`) and the
/// marker-mode switch's count (`marker`), at the canvas's top right; cropped to the toast with its shadow, light
/// Comfortable.
fn the_counted_toasts(dev: &ew_render2d::gpu::HeadlessDevice, failures: &mut Vec<String>) {
    {
        let theme = "light";
        let (mut h, recorder, tmp) = main_window(theme, "comfortable");
        for (name, action, params, text) in [
            ("check", "messages.check", json!({}), "Check: "),
            // The count of the wires that carry an annotation in the explicit mode, as the sample's wires state it.
            (
                "marker",
                "project.marker_mode",
                json!({"mode": "explicit"}),
                " an annotation",
            ),
        ] {
            dismiss_toasts(&mut h);
            act(&mut h, action, params);
            let toast = h.state().shell().toast().expect("a toast").text.clone();
            assert!(toast.contains(text), "{toast}");
            h.run_ok();
            h.run_ok();
            let image = offscreen::render(dev, &h.ctx, h.output(), &recorder);
            // The toasts' area (`ew_ui`'s `notifications::TOASTS_AREA`, as `tests/it/dialogs_toasts_palette.rs` names it).
            let area = egui::Id::unique("ew-toasts");
            let toasts = h.ctx.memory(|m| m.area_rect(area)).expect("the toasts' area");
            failures.extend(record(
                &format!("toast-{name}-{theme}-comfortable"),
                &crop(&image, toasts.expand(16.0)),
                true,
            ));
        }
        h.state_mut().shell_mut().shutdown();
        drop(h);
        drop(tmp);
    }
}

/// Properties of the wire 102.1 on folio 102 (from the breaker -102F1 to the strip), the Main group with "Wire
/// marker" right after the cross-section and the colour; cropped to those rows in the Properties pane, light
/// Comfortable.
fn the_wire_marker_row(dev: &ew_render2d::gpu::HeadlessDevice, failures: &mut Vec<String>) {
    {
        let theme = "light";
        let (mut h, recorder, tmp) = main_window(theme, "comfortable");
        act(&mut h, "page.goto", json!({"folio": "102"}));
        support::wait_for_page(&mut h);
        let wire = support::wire_between(&h, "-102F1:2", "-X1021:1/a");
        act(&mut h, "select.set", json!({"ids": [wire]}));
        act(&mut h, "props.show", json!({"on": true}));
        dismiss_toasts(&mut h);
        support::settle(&mut h);
        support::wait_for_page(&mut h);
        h.run_ok();
        let image = offscreen::render(dev, &h.ctx, h.output(), &recorder);
        let row = node_rect(&h, "Wire annotation").expect("the Wire annotation row");
        let first = node_rect(&h, "Cross-section").expect("the cross-section row");
        // The left column's right edge: its splitter with the page view.
        let right = h
            .get_all_by_role(egui::Role::Splitter)
            .find(|n| {
                use egui_kittest::kittest::NodeT as _;
                n.accesskit_node()
                    .label()
                    .is_some_and(|l| l.ends_with(" and Page view"))
            })
            .map(|n| n.rect().left())
            .expect("the left column's splitter");
        let region = egui::Rect::from_min_max(
            egui::pos2(row.left() - 12.0, first.top() - 40.0),
            egui::pos2(right, row.bottom() + 40.0),
        );
        failures.extend(record(
            &format!("wire-marker-{theme}-comfortable"),
            &crop(&image, region),
            true,
        ));
        h.state_mut().shell_mut().shutdown();
        drop(h);
        drop(tmp);
    }
}

/// The Potentials table with a potential known only at its connection points (the sample defines only its supplies'),
/// its Name cell in the editor with a typed name; cropped to the grid, light Comfortable.
fn the_potential_name_cell(dev: &ew_render2d::gpu::HeadlessDevice, failures: &mut Vec<String>) {
    use ew_viewmodel::navigators::NavKind;
    {
        let theme = "light";
        let (mut h, recorder, tmp) = main_window(theme, "comfortable");
        // The editor's caret blinks on the wall clock: steady for a stable image.
        h.ctx.all_styles_mut(|s| s.visuals.text_cursor.blink = false);
        act(&mut h, "props.show", json!({"on": false}));
        act(&mut h, "navigator.show", json!({"kind": "potentials"}));
        act(&mut h, "navigator.table", json!({"kind": "potentials"}));
        let (key, label) = {
            let shell = h.state().shell();
            let t = shell.nav(NavKind::Potentials).and_then(|n| n.table()).unwrap();
            let n = t
                .nodes
                .iter()
                .find(|n| n.table_row && n.kinds == ["cp"])
                .expect("a potential known only at a CP");
            (n.key.clone(), n.label.clone())
        };
        act(
            &mut h,
            "navigator.filter",
            json!({"kind": "potentials", "text": label}),
        );
        act(
            &mut h,
            "ui.focus",
            json!({"area": "navigator", "kind": "potentials"}),
        );
        act(
            &mut h,
            "table.edit",
            json!({"kind": "potentials", "row": key, "column": "potential"}),
        );
        act(
            &mut h,
            "table.input",
            json!({"kind": "potentials", "text": "24VDC-9"}),
        );
        dismiss_toasts(&mut h);
        support::settle(&mut h);
        h.run_ok();
        let image = offscreen::render(dev, &h.ctx, h.output(), &recorder);
        let grid = node_rect(&h, "Potentials table").expect("the grid");
        let top = node_rect(&h, "Table").map_or(grid.top(), |r| r.top());
        // The tool line, the header and the two rows the filter leaves (the empty grid below them is cut).
        let pane = egui::Rect::from_min_max(
            egui::pos2(grid.left(), top - 4.0),
            egui::pos2(grid.right(), grid.bottom().min(top + 140.0)),
        );
        failures.extend(record(
            &format!("potential-name-{theme}-comfortable"),
            &crop(&image, pane),
            true,
        ));
        h.state_mut().shell_mut().shutdown();
        drop(h);
        drop(tmp);
    }
}

/// Folio 103 of the sample without its bond B1 (0 V and PE merge over the bond's wire and EW-POT-001 stands): the CPU
/// snapshot of the page pane (800 x 560 points at ppp 1, the page fitted) with the merged potential's wires drawn over in
/// `canvas.conflict`; the pixel on the middle of a conflict segment is that colour.
#[test]
fn the_conflict_overlay_in_light() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut shell = ShellModel::new(Mode::Headless, tmp.config());
    let run = |shell: &mut ShellModel, action: &str, params: serde_json::Value| {
        assert_eq!(
            shell.dispatch(action, &params),
            Outcome::Done,
            "{action} {params}"
        );
    };
    run(
        &mut shell,
        "file.open",
        json!({"dir": dir.to_string_lossy(), "read_only": false}),
    );
    run(&mut shell, "page.goto", json!({"folio": "103"}));
    run(&mut shell, "navigator.show", json!({"kind": "potentials"}));
    let bond = {
        let t = shell
            .nav(ew_viewmodel::navigators::NavKind::Potentials)
            .and_then(|n| n.table())
            .expect("the Potentials table");
        let rows: Vec<_> = t.nodes.iter().filter(|n| n.kinds == ["bond"]).collect();
        assert_eq!(rows.len(), 1, "the sample has the one bond B1");
        rows[0].records[0]
    };
    run(
        &mut shell,
        "command.run",
        json!({"cmd": "edit.delete", "params": {"targets": [{"kind": "bond", "id": bond.to_string()}]}}),
    );
    run(
        &mut shell,
        "navigator.show",
        json!({"kind": "potentials", "on": false}),
    );
    run(
        &mut shell,
        "view.canvas_resize",
        json!({"width": 800.0, "height": 560.0, "ppp": 1.0}),
    );
    run(&mut shell, "view.fit_page", json!({}));
    let lines = shell.conflict_overlay(0);
    assert!(!lines.is_empty(), "the merged potential's wires on 103");
    let (image, _) = ew_ui::canvas::snapshot_image(&shell, 0).expect("a snapshot");
    // The middle of the longest conflict segment is `canvas.conflict` (#C42B3C).
    let c = shell.canvas().expect("the canvas");
    let view = ew_render2d::view::View {
        centre: c.centre(),
        zoom: c.zoom(),
        pane: c.native_pane(),
        ppp: c.native_ppp(),
    };
    let t = view.settled_transform();
    let (a, b) = lines
        .iter()
        .flat_map(|l| l.windows(2).map(|s| (s[0], s[1])))
        .max_by_key(|(a, b)| (a.0 - b.0).abs() + (a.1 - b.1).abs())
        .expect("a segment");
    let mid = t.to_screen(((a.0 + b.0) as f64 / 2.0, (a.1 + b.1) as f64 / 2.0));
    let i = (mid.1 as usize * image.width as usize + mid.0 as usize) * 4;
    assert_eq!(
        &image.pixels[i..i + 3],
        &[0xC4, 0x2B, 0x3C],
        "the conflict colour at {mid:?}"
    );
    let failures: Vec<String> = record("conflict-overlay-103-light", &image, true)
        .into_iter()
        .collect();
    shell.shutdown();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A locked placement's lock icon on folio 902 (-102F1 locked, the view two steps in), cropped round
/// the icon, at 1920 × 1080 and at 2560 × 1440, light Comfortable at ppp 1 (gated).
#[test]
fn the_lock_icon_at_both_sizes() {
    let dev = device();
    let mut failures = Vec::new();
    for (name, size) in [("lock-icon-1920", WINDOW), ("lock-icon-2560", EXTENSION)] {
        let tmp = Tmp::new();
        let dir = tmp.sample("s.ew");
        let (mut h, recorder) = window_on(tmp.config(), dir, "light", "comfortable", 1.0, false, size);
        act(&mut h, "page.goto", json!({"folio": "902"}));
        support::wait_for_page(&mut h);
        let id = h
            .state()
            .shell()
            .panel_tables()
            .and_then(|p| p.placements.iter().find(|r| r.tag == "-102F1").map(|r| r.id))
            .expect("-102F1 on 902");
        act(&mut h, "select.set", json!({"ids": [id.to_string()]}));
        act(&mut h, "layout.lock_selection", json!({}));
        act(&mut h, "select.set", json!({"ids": []}));
        // Twice the zoom about -102F1's footprint, so the rail's devices read beside the icon.
        let (zoom, at) = {
            let shell = h.state().shell();
            let canvas = shell.canvas().expect("902's canvas");
            let page = canvas.page();
            let panel = page.panel.clone().expect("902's panel");
            let fp = panel.placement(id).expect("-102F1").footprint;
            let centre = (
                (i128::from(fp.min().x.0) + i128::from(fp.max().x.0)) / 2,
                (i128::from(fp.min().y.0) + i128::from(fp.max().y.0)) / 2,
            );
            (canvas.zoom(), page.snapper.page_to_sheet(panel.to_page(centre)))
        };
        act(
            &mut h,
            "view.zoom_to",
            json!({"percent": zoom * 200.0, "x_mm": at.0 as f64 / 1e6, "y_mm": at.1 as f64 / 1e6}),
        );
        dismiss_toasts(&mut h);
        support::wait_for_page(&mut h);
        h.run_ok();
        h.run_ok();
        let marks = h.state_mut().canvas_host().lock_marks(0).to_vec();
        assert_eq!(marks.len(), 1, "{name}: one lock");
        let image = offscreen::render(&dev, &h.ctx, h.output(), &recorder);
        failures.extend(record(name, &crop(&image, marks[0].expand(96.0)), true));
        h.state_mut().shell_mut().shutdown();
        drop(h);
        drop(tmp);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The start page's recent projects of the pictures, most recent first: each a name and the folder it lies in, both
/// invented, the first opened today (the frame clock's day, 2026-01-01) and the others on the days after `TODAY` minus
/// their offset.
const START_PROJECTS: [(&str, &str, u64); 8] = [
    ("Conveyor line 2", "Projects/2026", 0),
    ("Pump station north", "Projects/2026", 1),
    (
        "Dosing and filtration cabinet A3 with the second pump group",
        "Projects/2026/Water treatment east/Phase 2/Dosing and filtration",
        7,
    ),
    ("Packaging cell 4", "Projects/2026", 8),
    ("Boiler house", "Projects/2025", 13),
    (
        "Bottling hall 3 main distribution",
        "Archive/Food and beverage/Bottling/Hall 3/2025 autumn retrofit/Control cabinets",
        20,
    ),
    ("Cold store doors", "Projects/2025", 29),
    ("Mixer 7 retrofit", "Projects/2025", 35),
];

/// The start page in light Comfortable at `size`, on the frame clock (its day is 2026-01-01): with `projects` the
/// eight recent projects and a template in use, else a first start. The folders are made in the test's folder, which
/// is the process's working folder while the page shows, so the recent projects' folders read as relative paths that
/// are the same on every machine (nextest runs each test in a process of its own). Returns the picture.
// The working folder of the test's process: the relative folders of the picture, the same on every machine.
#[allow(clippy::disallowed_methods)]
fn start_page_picture(
    dev: &ew_render2d::gpu::HeadlessDevice,
    projects: bool,
    size: Vec2,
) -> ew_render_cpu::RgbaImage {
    const TODAY: u64 = 20_454;
    let tmp = Tmp::new();
    let config = tmp.0.join("config");
    std::fs::create_dir_all(&config).unwrap();
    let mut settings = String::from("theme = \"light\"\n");
    if projects {
        settings.push_str(
            "basic_project = \"Templates/Example Panel Works\"\n\n[[templates]]\ndir = \"Templates/Example Panel Works\"\nname = \"Example Panel Works\"\n\n",
        );
        std::fs::create_dir_all(tmp.0.join("Templates/Example Panel Works")).unwrap();
        for (name, folder, back) in START_PROJECTS {
            let path = format!("{folder}/{name}");
            std::fs::create_dir_all(tmp.0.join(&path)).unwrap();
            settings.push_str(&format!(
                "[[recent]]\npath = \"{path}\"\nopened_ms = {}\n\n",
                (TODAY - back) * 86_400_000
            ));
        }
    }
    std::fs::write(config.join("settings.toml"), settings).unwrap();
    let back = std::env::current_dir().unwrap();
    std::env::set_current_dir(&tmp.0).unwrap();
    let shell = ShellModel::new(Mode::Gui, tmp.config_with_resources());
    let recorder = offscreen::Recorder::default();
    let app = App::new(shell, Box::new(Scripted::default()), None, Clock::Frame);
    let mut h = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(1.0)
        .with_context_setup(setup)
        .renderer(recorder.clone())
        .build_ui_state(|ui, app: &mut App| app.ui(ui), app);
    for _ in 0..4 {
        h.run_ok();
    }
    h.state_mut().shell_mut().wait_jobs();
    h.run_ok();
    let image = offscreen::render(dev, &h.ctx, h.output(), &recorder);
    drop(h);
    std::env::set_current_dir(back).unwrap();
    drop(tmp);
    image
}

/// The start page with eight recent projects and a template in use, at 1920 × 1080: the list with its cursor on the
/// first row (Today, Yesterday, then days), the card with Example Panel Works and Edit, Learn and More, the foot.
#[test]
fn the_start_page_in_light() {
    let dev = device();
    let image = start_page_picture(&dev, true, WINDOW);
    assert_eq!(record("start-light-comfortable", &image, true), None);
}

/// The first start, no recent project and no template, at 1920 × 1080: "Start here" with its three first steps, the
/// card's "No template yet" with Make a template for your company….
#[test]
fn the_start_page_on_a_first_start_in_light() {
    let dev = device();
    let image = start_page_picture(&dev, false, WINDOW);
    assert_eq!(record("start-first-light-comfortable", &image, true), None);
}

/// The start page with eight recent projects at 2560 × 1440: the wider list column with whole folders, and the third
/// column with the tutorials by name and the Guides group.
#[test]
fn the_start_page_at_2560_in_light() {
    let dev = device();
    let image = start_page_picture(&dev, true, EXTENSION);
    assert_eq!(record("start-light-comfortable-2560", &image, true), None);
}
