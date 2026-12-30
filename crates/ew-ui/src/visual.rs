// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The visual play-test driver (visual spec §3 to §5): `elektrawatt --headless --visual` runs the
//! window's own [`App`] over a `ShellModel` in `Mode::Gui`, feeds its frames with egui input built from mouse and key
//! lines, and paints a frame with the offscreen renderer when the script asks for one. Never a real window, never the
//! desktop, never a screen capture.
//!
//! **Script.** The `ew.uiscript/1` header, then three kinds of line, two more that a session record writes (below) and
//! comment lines (`#`), which are read as blank lines:
//!
//! - an action line (`{"action":…,"params":…}`): dispatched on the shell as in the headless mode (the harness's
//!   prelude and epilogue; the agent never sends one), one transcript line as `run_step` writes it. `view.zoom_to`'s
//!   `x_mm` and `y_mm` are a fixed pivot, not the new view centre: the page point there stays where it is on screen
//!   while the zoom changes about it (absent: the view's centre); to centre a point, pan to it first;
//! - an input line (`{"input":"click","x":412,"y":96}`): the egui events of the input in one or more
//!   frames, then frames until the window settles; one transcript line `{"step","input","dispatched","state"}`, with
//!   `"closed":true` once the application has closed; `{"input":"answer_open","path":"plan.qet"}` runs no frame and
//!   makes the next open file dialog answer with that file, resolved against the script's folder (without
//!   it an open dialog answers Cancelled); `{"input":"pick","path":"plan.qet"}` answers the file dialog the line
//!   before asked for, of any kind, with that file (`{"input":"pick"}`: cancelled; several files in `"paths"`), and
//!   settles; a session record's
//!   pick names the action whose dialog it answers (`"for":"file.open"`) and its wait line the jobs and the print
//!   build whose ends it takes (`"jobs":["package","pdf"]`, `"print":2`), below;
//! - a frame line (`{"frame":"t0003.png"}`, optional `"settle":false` for a look, `"zoom":[x,y,w,h]`, and
//!   `"paint":false` for a replay that settles as the run did but paints nothing): the
//!   current frame painted to `<frames>/<file>`; one transcript line `{"frame","sha256"}` without a step number (a
//!   look is not a step). Without `--frames` or with `--no-frames` nothing is painted and `sha256` is null;
//! - an event line (`{"event":"form_field","field":"title","text":"Motor"}`): a setter's input of a session record
//!   (doc 16 §3.11, [`crate::session_record`]), applied as the window applies its frame's event and without a frame,
//!   as an action line runs; one transcript line `{"step","event","dispatched","state"}`;
//! - an ids line (`{"ids":["019b…",…]}`): the new record IDs the line before minted in the recorded session, in order
//!   (comment lines between are skipped). The runner gives them to the shell's sessions before it runs that line, so
//!   that the line mints the same IDs, and mints from the system once they run out. In a script read from a file that
//!   holds an ids line, the first line that minted more IDs than its ids lines hold, or fewer, gets one transcript
//!   line after its own: `{"ids":"ran out","line":12,"minted":1}` or `{"ids":"left over","line":12,"left":2}` (`line`
//!   is the line's number in the script). From stdin the runner never reads ahead: an ids line there is left over.
//!
//! **A turn's time.** A settled frame line is the picture of a turn, which a person looks at before the next input:
//! after it the clock moves on by [`LOOK_S`], the time a person takes to read the picture and act on it, so that what
//! goes after its time (a toast's 8 s, a hint's fade) goes for a play-tester as it goes for a person. An input adds
//! the time it asks for itself (a `wait`'s milliseconds, the pause before a double click, a frame for each event); a
//! click's or a drag's pointer arrives in a frame of its own and the window settles before the button goes down, as a
//! person's pointer travels and rests. A look or a zoom (`"settle":false`) adds none. A replay's frame lines (`"paint":false`) move the clock as the run's did.
//!
//! **Geometry.** By default the window is 1920 × 1080 points at 1 pixel per point, the main resolution (doc 16a §2);
//! above it a title strip of 28 points (28 pixels) shows the window title in the theme's chrome colours, so a frame is
//! 1920 × 1108 pixels. A run may choose another window and scale (`--window <W>x<H>` in points, `--ppp <n>`; see
//! [`Geometry`]): the strip is then `round(28 × ppp)` pixels high and the PNG's resolution `round(96 × ppp)` dpi, so
//! 2560 × 1440 points at 1 make a frame of 2560 × 1468 pixels. Input coordinates are frame pixels; a point in the
//! strip reaches nothing. At another geometry than the default the transcript's header names it
//! (`"window":[W,H],"ppp":n` after `"version"`).
//!
//! **Determinism.** The frame clock (`input.time` = frames / 60, [`crate::clock::Clock::Frame`]), theme light,
//! density comfortable, language `en`, the bundled fonts, `ui_scale` 1, the CPU canvas, the caret's blink off; the
//! canvas's tiles and the page view's image are waited for in the frame that asked for them, and a running job is
//! waited for by blocking on it, never on time. A session record's header says `"clock":"lines"` (doc 16 §3.11): its
//! replay runs on [`crate::clock::Clock::Lines`], whose time changes no state; a job ends at the wait line that names
//! it only, a file dialog stands open until its pick line, a toast closes at its line only, the canvas rests at its
//! lines only. A line acts only on the one thing it names, by what that is and never by a number the session counted
//! it with (a job by its kind, a dialog, a form and a question by their actions, a banner and a toast by their keys,
//! the job or the notification of an action's parameter by its kind or key); one the replay does not have is said
//! after the line's own transcript line (`{"lacks":{"jobs":["pdf"]},"line":9}`), and an event, a pick or an action
//! line that lacks its thing does nothing.
//! Its header's `"paths":"names"` says that each path of
//! its lines (an action's parameter its signature types `path`, a form's field its form's action types so) is a name,
//! which the runner finds in the script's folder as it finds a pick's.

use std::cell::RefCell;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::rc::Rc;

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2, ViewportId};
use ew_render_cpu::{RgbaImage, encode_png};
use ew_render2d::gpu::HeadlessDevice;
use ew_viewmodel::ew_api::IdTape;
use ew_viewmodel::key;
use ew_viewmodel::script::{self, ScriptError, ScriptParser};
use ew_viewmodel::shell::{Mode, Prompt, ShellConfig, ShellModel};
use ew_viewmodel::strings;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::app::{App, OpenFailure, Pick, PickReply, Platform};
use crate::headless::{HeadlessArgs, ScriptSource};
use crate::offscreen::Offscreen;

/// The frame's pixels per point at the default geometry.
pub const PPP: f32 = 1.0;
/// The title strip's height in frame pixels at the default geometry.
pub const STRIP_PX: u32 = 28;
/// The frame's width in pixels at the default geometry.
pub const FRAME_WIDTH: u32 = 1920;
/// The frame's height in pixels (window and title strip) at the default geometry.
pub const FRAME_HEIGHT: u32 = 1080 + STRIP_PX;
/// The title strip's height in points.
const STRIP_POINTS: u32 = 28;
/// The largest frame side in pixels (the 300 % snapshot's 3840 × 2400 renders on the hosts the project uses).
const MAX_FRAME_SIDE: (u32, u32) = (3840, 2400);
/// One frame of the frame clock, in seconds.
const FRAME_S: f64 = 1.0 / 60.0;
/// The time a person takes to look at a turn's picture and act on it, in seconds: the clock moves on by it after
/// each settled frame line (the module text's "A turn's time"). A toast's 8 s are two such turns.
pub const LOOK_S: f64 = 4.0;
/// The pause a double click waits after an earlier click, in seconds: the window's double-click interval and one
/// frame, so that the double click is not counted as a triple click with the click before it.
const CLICK_PAUSE_S: f64 = crate::canvas::DOUBLE_CLICK_S + FRAME_S;
/// At most this many frames settle one input (2 s of frame time).
const MAX_SETTLE_FRAMES: u32 = 120;
/// The steps of a drag between its press and its release.
const DRAG_STEPS: u32 = 8;
/// The largest zoom region in frame pixels.
pub const ZOOM_MAX: (u32, u32) = (768, 497);

/// The window size and scale of a visual run: the window in points and the pixels per point in hundredths (an `Eq`
/// form: 120 is 1.2). [`Geometry::DEFAULT`] is 1920 × 1080 points at 1, a frame of 1920 × 1108 pixels (a window of
/// 1280 × 800 points at 1.2 is asked for with `--window 1280x800 --ppp 1.2`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Geometry {
    /// The window's width in points.
    pub width: u32,
    /// The window's height in points.
    pub height: u32,
    /// The pixels per point in hundredths.
    pub ppp_hundredths: u32,
}

impl Default for Geometry {
    fn default() -> Geometry {
        Geometry::DEFAULT
    }
}

/// `round(n × hundredths / 100)`, halves up.
fn scaled(n: u32, hundredths: u32) -> u32 {
    (n * hundredths + 50) / 100
}

impl Geometry {
    /// 1920 × 1080 points at 1 pixel per point.
    pub const DEFAULT: Geometry = Geometry {
        width: 1920,
        height: 1080,
        ppp_hundredths: 100,
    };

    /// The geometry of `--window <W>x<H>` and `--ppp <n>` (each `None` when not given: the default's value).
    /// Accepted: W 1024 to 3840 and H 640 to 2160 points, ppp 1 to 3 with at most two decimals, and a frame of at
    /// most 3840 × 2400 pixels.
    ///
    /// # Errors
    ///
    /// The text naming the first problem.
    pub fn parse(window: Option<&str>, ppp: Option<&str>) -> Result<Geometry, String> {
        let mut g = Geometry::DEFAULT;
        if let Some(text) = window {
            let (w, h) = text
                .split_once(['x', 'X'])
                .and_then(|(w, h)| Some((digits(w)?, digits(h)?)))
                .ok_or_else(|| "--window needs <width>x<height> in points, e.g. 1920x1080".to_owned())?;
            if !(1024..=3840).contains(&w) || !(640..=2160).contains(&h) {
                return Err("--window must be from 1024x640 to 3840x2160 points".to_owned());
            }
            (g.width, g.height) = (w, h);
        }
        if let Some(text) = ppp {
            g.ppp_hundredths = hundredths(text)
                .filter(|n| (100..=300).contains(n))
                .ok_or_else(|| "--ppp needs a number from 1 to 3".to_owned())?;
        }
        if g.frame_width() > MAX_FRAME_SIDE.0 || g.frame_height() > MAX_FRAME_SIDE.1 {
            return Err("--window and --ppp make a frame larger than 3840 × 2400 pixels".to_owned());
        }
        Ok(g)
    }

    /// Whether this is [`Geometry::DEFAULT`].
    pub fn is_default(&self) -> bool {
        *self == Geometry::DEFAULT
    }

    /// The pixels per point.
    pub fn ppp(&self) -> f32 {
        self.ppp_hundredths as f32 / 100.0
    }

    /// The pixels per point as the transcript writes it (`1.2`, `1`, `1.25`).
    pub fn ppp_text(&self) -> String {
        let (int, frac) = (self.ppp_hundredths / 100, self.ppp_hundredths % 100);
        match frac {
            0 => format!("{int}"),
            f if f % 10 == 0 => format!("{int}.{}", f / 10),
            f => format!("{int}.{f:02}"),
        }
    }

    /// The window's size in points.
    pub fn window_points(&self) -> Vec2 {
        Vec2::new(self.width as f32, self.height as f32)
    }

    /// The window's size in pixels.
    pub fn window_pixels(&self) -> [u32; 2] {
        [
            scaled(self.width, self.ppp_hundredths),
            scaled(self.height, self.ppp_hundredths),
        ]
    }

    /// The title strip's height in pixels: `round(28 × ppp)`.
    pub fn strip_px(&self) -> u32 {
        scaled(STRIP_POINTS, self.ppp_hundredths)
    }

    /// The frame's width in pixels.
    pub fn frame_width(&self) -> u32 {
        self.window_pixels()[0]
    }

    /// The frame's height in pixels (window and title strip).
    pub fn frame_height(&self) -> u32 {
        self.window_pixels()[1] + self.strip_px()
    }

    /// The PNG's resolution: `round(96 × ppp)` dpi.
    pub fn dpi(&self) -> u32 {
        scaled(96, self.ppp_hundredths)
    }

    /// The window's point of frame pixel `(x, y)`, `None` in the title strip.
    pub fn to_points(&self, at: (i64, i64)) -> Option<Pos2> {
        let ppp = self.ppp();
        let y = at.1 - i64::from(self.strip_px());
        (y >= 0).then(|| Pos2::new((at.0 as f32 + 0.5) / ppp, (y as f32 + 0.5) / ppp))
    }
}

/// A whole number of 1 to 4 ASCII digits.
fn digits(text: &str) -> Option<u32> {
    if text.is_empty() || text.len() > 4 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// A decimal number with at most two decimals in hundredths (`1.25` is 125).
fn hundredths(text: &str) -> Option<u32> {
    let (int, frac) = text.split_once('.').unwrap_or((text, ""));
    if text.ends_with('.') || frac.len() > 2 || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let int = digits(int)?;
    let frac = match frac.len() {
        0 => 0,
        1 => frac.parse::<u32>().ok()? * 10,
        _ => frac.parse::<u32>().ok()?,
    };
    Some(int * 100 + frac)
}

/// The file dialogs answered without a dialog: bare names in the working directory (the run's `work/`;
/// a test names its own folder): a save the name its dialog proposes, as a person who takes the proposal (a list's
/// "SAMPLE-E Parts list.xlsx"); else a project `project`, a PDF `project.pdf`, a DXF set `dxf`; an import or an image is
/// cancelled, unless
/// an `answer_open` input named the file the next open dialog answers with, and the system browser opens
/// nothing (the trait's default). An import from PLC software takes the file the run itself exported there
/// (`plc.aml`, else `plc.xlsx`), so that a run can read the import's preview; without one it is cancelled.
struct VisualPlatform {
    base: PathBuf,
    /// The file the next open dialog answers with, once ([`Input::AnswerOpen`]).
    answer: Rc<RefCell<Option<PathBuf>>>,
    /// The answer of the dialog a pick input stands for ([`Input::Pick`]), whatever its kind.
    picked: Rc<RefCell<Option<Pick>>>,
    /// The open dialog of a session record's replay, which stands open until its pick line answers it
    /// ([`Driver::hold_dialogs`]); `None` while none is open or the dialogs answer at once.
    open: Rc<RefCell<Option<std::sync::mpsc::Sender<Pick>>>>,
    /// Whether the dialogs stand open until their pick lines.
    holds: Rc<std::cell::Cell<bool>>,
}

impl Platform for VisualPlatform {
    fn start_pick(&mut self, prompt: Prompt, file_name: Option<String>, _: &egui::Context) -> PickReply {
        if !self.holds.get() {
            return PickReply::Now(self.pick(prompt, file_name));
        }
        let (answer, reply) = std::sync::mpsc::channel();
        *self.open.borrow_mut() = Some(answer);
        PickReply::Later(reply)
    }

    fn pick(&mut self, prompt: Prompt, file_name: Option<String>) -> Pick {
        if let Some(pick) = self.picked.take() {
            return pick;
        }
        if let Some(name) = file_name {
            return Pick::Path(self.base.join(name));
        }
        match prompt {
            Prompt::OpenFolder | Prompt::NewFolder => Pick::Path(self.base.join("project")),
            Prompt::SavePdf => Pick::Path(self.base.join("project.pdf")),
            Prompt::SaveDxf => Pick::Path(self.base.join("dxf")),
            Prompt::SaveKeymap => Pick::Path(self.base.join("keymap.toml")),
            Prompt::SaveTable => Pick::Path(self.base.join("table.xlsx")),
            Prompt::SaveEwz => Pick::Path(self.base.join("project.ewz")),
            Prompt::SaveRework => Pick::Path(self.base.join("rework.xlsx")),
            Prompt::LabelFolder => Pick::Path(self.base.join("labels")),
            Prompt::SavePackage => Pick::Path(self.base.join("package.zip")),
            Prompt::SaveSymbol => Pick::Path(self.base.join("symbol.json")),
            Prompt::Folder => Pick::Path(self.base.clone()),
            Prompt::SavePlcExchange(extension) => Pick::Path(self.base.join(format!("plc.{extension}"))),
            Prompt::OpenQet
            | Prompt::OpenPartsFile
            | Prompt::OpenImage
            | Prompt::OpenDocument
            | Prompt::OpenFont
            | Prompt::OpenOutline
            | Prompt::OpenKeymap
            | Prompt::OpenTable
            | Prompt::OpenEwz
            | Prompt::OpenImport
            | Prompt::OpenConverter
            | Prompt::OpenSymbol
            | Prompt::OpenPlcExchange
            | Prompt::OpenArchive
                if self.answer.borrow().is_some() =>
            {
                self.answer.take().map_or(Pick::Cancelled, Pick::Path)
            }
            Prompt::OpenQet
            | Prompt::OpenPartsFile
            | Prompt::OpenImage
            | Prompt::OpenDocument
            | Prompt::OpenFont
            | Prompt::OpenOutline
            | Prompt::OpenKeymap
            | Prompt::OpenTable
            | Prompt::OpenEwz
            | Prompt::OpenImport
            | Prompt::OpenConverter
            | Prompt::OpenSymbol
            | Prompt::OpenArchive => Pick::Cancelled,
            Prompt::OpenPlcExchange => ["plc.aml", "plc.xlsx"]
                .iter()
                .map(|name| self.base.join(name))
                .find(|file| file.is_file())
                .map_or(Pick::Cancelled, Pick::Path),
        }
    }

    /// A guide page is named by its file under the run's `book/` folder with its section (`#route-by-hand`): the run's reader reads
    /// it there, at the section F1 chose (without it every F1 read as the whole page).
    fn guide_file(&self, target: &str) -> Option<String> {
        Some(format!("book/{target}"))
    }

    /// A second window is answered as started: a visual run starts no second process.
    fn open_window(&mut self, _project: &std::path::Path) -> bool {
        true
    }

    /// A written file is answered as opened in a record's replay (its dialogs held), as the window's system opened it:
    /// nothing opens, and no banner shows that the window never showed (doc 16 §3.11). Another run opens none.
    fn open_file(&mut self, _file: &std::path::Path) -> Result<(), OpenFailure> {
        if self.holds.get() {
            Ok(())
        } else {
            Err(OpenFailure::Other)
        }
    }
}

/// One input of the vocabulary, coordinates in frame pixels.
#[derive(Clone, PartialEq, Debug)]
pub enum Input {
    /// A click (press, then release in the next frame).
    Click {
        /// Where.
        at: (i64, i64),
        /// Which button.
        button: PointerButton,
        /// The modifiers held.
        mods: Modifiers,
    },
    /// Two clicks in consecutive frames.
    DoubleClick {
        /// Where.
        at: (i64, i64),
        /// The modifiers held.
        mods: Modifiers,
    },
    /// A press, eight moves on the straight line and a release.
    Drag {
        /// Where the press is.
        from: (i64, i64),
        /// Where the release is.
        to: (i64, i64),
        /// Which button.
        button: PointerButton,
        /// The modifiers held.
        mods: Modifiers,
    },
    /// The wheel, in lines (positive `dy` scrolls down, positive `dx` right).
    Scroll {
        /// Where the pointer is.
        at: (i64, i64),
        /// Lines to the right.
        dx: i64,
        /// Lines down.
        dy: i64,
        /// The modifiers held.
        mods: Modifiers,
    },
    /// Text, one character per frame.
    Type {
        /// The text.
        text: String,
    },
    /// A key with its modifiers, pressed and released `repeat` times.
    Key {
        /// The key; `None` for a chord of modifiers alone (`alt`).
        key: Option<Key>,
        /// The modifiers held.
        mods: Modifiers,
        /// How many times.
        repeat: u32,
    },
    /// The pointer moves there and stays.
    Hover {
        /// Where.
        at: (i64, i64),
    },
    /// Frames of the frame clock until the time has passed.
    Wait {
        /// Milliseconds.
        ms: u32,
    },
    /// A session record's wait line (doc 16 §3.11): the ends of the jobs and the print build the window took before
    /// its next input, taken here in that order, then the frames of a wait.
    Ends {
        /// Milliseconds.
        ms: u32,
        /// The jobs by the words of their kinds, in the order the window took their ends.
        jobs: Vec<String>,
        /// The print pre-dialog's build by its generation.
        print: Option<u64>,
    },
    /// The next open file dialog answers with this file, resolved against the script's folder; without
    /// one an open dialog answers Cancelled. No frame runs.
    AnswerOpen {
        /// The file, as the script names it.
        path: String,
    },
    /// The file dialog the line before asked for, of any kind, answers with these files, resolved against the script's
    /// folder, or is cancelled (none); frames then run until the window settles. A session record's answer of a
    /// dialog (doc 16 §3.11).
    Pick {
        /// The files, as the script names them: one, or the several of a dialog that takes several.
        paths: Vec<String>,
        /// The action whose dialog it answers (`for`), which a record's replay must have open.
        asked_by: Option<String>,
    },
}

/// Reads the modifiers of `mods` (`ctrl`, `shift`, `alt` joined by `+`).
fn parse_mods(text: &str) -> Result<Modifiers, String> {
    let mut mods = Modifiers::NONE;
    for part in text.split('+') {
        match part.trim().to_ascii_lowercase().as_str() {
            "ctrl" => {
                mods.ctrl = true;
                mods.command = true;
            }
            "shift" => mods.shift = true,
            "alt" => mods.alt = true,
            other => return Err(format!("unknown modifier `{other}`")),
        }
    }
    Ok(mods)
}

/// The key named `name`: egui's names and aliases, any case.
fn key_of(name: &str) -> Option<Key> {
    Key::from_name(name).or_else(|| {
        Key::ALL
            .iter()
            .copied()
            .find(|k| k.name().eq_ignore_ascii_case(name) || k.symbol_or_name().eq_ignore_ascii_case(name))
            .or(match name.to_ascii_lowercase().as_str() {
                "esc" => Some(Key::Escape),
                "return" => Some(Key::Enter),
                "del" => Some(Key::Delete),
                "up" | "arrowup" => Some(Key::ArrowUp),
                "down" | "arrowdown" => Some(Key::ArrowDown),
                "left" | "arrowleft" => Some(Key::ArrowLeft),
                "right" | "arrowright" => Some(Key::ArrowRight),
                "pgup" => Some(Key::PageUp),
                "pgdn" => Some(Key::PageDown),
                _ => None,
            })
    })
}

/// Reads a chord: modifiers and at most one key, joined by `+` (`ctrl+s`, `shift+tab`, `ctrl++`, `alt`).
pub fn parse_chord(chord: &str) -> Result<(Option<Key>, Modifiers), String> {
    if chord.is_empty() || chord.len() > 40 {
        return Err("`chord` is 1 to 40 characters".to_owned());
    }
    // `ctrl++` and `+`: the last `+` is the key.
    let (head, last) = match chord.strip_suffix("++") {
        Some(head) => (head, "+"),
        None if chord == "+" => ("", "+"),
        None => match chord.rsplit_once('+') {
            Some((head, last)) => (head, last),
            None => ("", chord),
        },
    };
    let mut mods = if head.is_empty() {
        Modifiers::NONE
    } else {
        parse_mods(head)?
    };
    match last.to_ascii_lowercase().as_str() {
        "ctrl" | "shift" | "alt" => {
            let more = parse_mods(last)?;
            mods |= more;
            if more.ctrl {
                mods.command = true;
            }
            Ok((None, mods))
        }
        _ => match key_of(last) {
            Some(key) => Ok((Some(key), mods)),
            None => Err(format!("unknown key `{last}`")),
        },
    }
}

fn coordinate(o: &Map<String, Value>, name: &str, limit: u32) -> Result<i64, String> {
    match o.get(name).and_then(Value::as_i64) {
        Some(v) if (0..i64::from(limit)).contains(&v) => Ok(v),
        Some(_) => Err(format!("`{name}` is outside the frame (0 to {})", limit - 1)),
        None => Err(format!("`{name}` is an integer frame pixel")),
    }
}

fn point(o: &Map<String, Value>, x: &str, y: &str, g: Geometry) -> Result<(i64, i64), String> {
    Ok((
        coordinate(o, x, g.frame_width())?,
        coordinate(o, y, g.frame_height())?,
    ))
}

fn mods_member(o: &Map<String, Value>) -> Result<Modifiers, String> {
    match o.get("mods") {
        None => Ok(Modifiers::NONE),
        Some(Value::String(s)) => parse_mods(s),
        Some(_) => Err("`mods` is text like \"ctrl+shift\"".to_owned()),
    }
}

fn button_member(o: &Map<String, Value>) -> Result<PointerButton, String> {
    match o.get("button").map(Value::as_str) {
        None | Some(Some("left")) => Ok(PointerButton::Primary),
        Some(Some("right")) => Ok(PointerButton::Secondary),
        Some(Some("middle")) => Ok(PointerButton::Middle),
        Some(_) => Err("`button` is left, right or middle".to_owned()),
    }
}

fn lines_member(o: &Map<String, Value>, name: &str) -> Result<i64, String> {
    match o.get(name) {
        None => Ok(0),
        Some(v) => match v.as_i64() {
            Some(n) if (-20..=20).contains(&n) => Ok(n),
            _ => Err(format!("`{name}` is a whole number of lines from -20 to 20")),
        },
    }
}

/// Reads an input line's object; the error names what is wrong.
///
/// # Errors
///
/// A text naming the first problem: an unknown input or member, a value out of range.
pub fn parse_input(o: &Map<String, Value>) -> Result<Input, String> {
    parse_input_in(o, Geometry::DEFAULT)
}

/// [`parse_input`] with coordinates checked against the frame of `g`.
///
/// # Errors
///
/// As [`parse_input`].
pub fn parse_input_in(o: &Map<String, Value>, g: Geometry) -> Result<Input, String> {
    let kind = o
        .get("input")
        .and_then(Value::as_str)
        .ok_or_else(|| "`input` names the input".to_owned())?;
    let members: &[&str] = match kind {
        "click" => &["x", "y", "button", "mods"],
        "double_click" | "right_click" => &["x", "y", "mods"],
        "drag" => &["x", "y", "to_x", "to_y", "button", "mods"],
        "scroll" => &["x", "y", "dx", "dy", "mods"],
        "type" => &["text"],
        "key" => &["chord", "repeat"],
        "hover" => &["x", "y"],
        "wait" => &["ms", "jobs", "print"],
        "answer_open" => &["path"],
        "pick" => &["path", "paths", "for"],
        other => return Err(format!("unknown input `{other}`")),
    };
    // A file the script names: 1 to 260 characters without control characters.
    let file_of = |named: Option<&Value>| {
        named
            .and_then(Value::as_str)
            .filter(|p| !p.is_empty() && p.chars().count() <= 260 && !p.chars().any(char::is_control))
            .map(str::to_owned)
            .ok_or_else(|| "`path` names the file, 1 to 260 characters without control characters".to_owned())
    };
    let file = || file_of(o.get("path"));
    if let Some(extra) = o.keys().find(|k| *k != "input" && !members.contains(&k.as_str())) {
        return Err(format!("unknown member `{extra}` of `{kind}`"));
    }
    Ok(match kind {
        "click" => Input::Click {
            at: point(o, "x", "y", g)?,
            button: button_member(o)?,
            mods: mods_member(o)?,
        },
        "right_click" => Input::Click {
            at: point(o, "x", "y", g)?,
            button: PointerButton::Secondary,
            mods: mods_member(o)?,
        },
        "double_click" => Input::DoubleClick {
            at: point(o, "x", "y", g)?,
            mods: mods_member(o)?,
        },
        "drag" => Input::Drag {
            from: point(o, "x", "y", g)?,
            to: point(o, "to_x", "to_y", g)?,
            button: button_member(o)?,
            mods: mods_member(o)?,
        },
        "scroll" => {
            let (dx, dy) = (lines_member(o, "dx")?, lines_member(o, "dy")?);
            if dx == 0 && dy == 0 {
                return Err("a scroll needs `dx` or `dy`".to_owned());
            }
            Input::Scroll {
                at: point(o, "x", "y", g)?,
                dx,
                dy,
                mods: mods_member(o)?,
            }
        }
        "type" => {
            let text = o
                .get("text")
                .and_then(Value::as_str)
                .ok_or_else(|| "`text` is the text to type".to_owned())?;
            let n = text.chars().count();
            if !(1..=200).contains(&n) || text.chars().any(char::is_control) {
                return Err("`text` is 1 to 200 characters without control characters".to_owned());
            }
            Input::Type {
                text: text.to_owned(),
            }
        }
        "key" => {
            let chord = o
                .get("chord")
                .and_then(Value::as_str)
                .ok_or_else(|| "`chord` names the key, like \"ctrl+s\"".to_owned())?;
            let (key, mods) = parse_chord(chord)?;
            let repeat = match o.get("repeat") {
                None => 1,
                Some(v) => match v.as_u64() {
                    Some(n @ 1..=20) => n as u32,
                    _ => return Err("`repeat` is 1 to 20".to_owned()),
                },
            };
            Input::Key { key, mods, repeat }
        }
        "hover" => Input::Hover {
            at: point(o, "x", "y", g)?,
        },
        "answer_open" => Input::AnswerOpen { path: file()? },
        "pick" => Input::Pick {
            paths: match (o.get("path"), o.get("paths")) {
                (None, None) => Vec::new(),
                (Some(_), None) => vec![file()?],
                (None, Some(Value::Array(named))) if named.len() > 1 => (named.iter())
                    .map(|name| file_of(Some(name)))
                    .collect::<Result<_, _>>()?,
                _ => return Err("a pick names its file in `path`, or two or more in `paths`".to_owned()),
            },
            asked_by: match o.get("for") {
                None => None,
                Some(Value::String(action)) => Some(action.clone()),
                Some(_) => return Err("`for` names the action that asked for the dialog".to_owned()),
            },
        },
        _ => {
            let ms = match o.get("ms").and_then(Value::as_u64) {
                Some(ms @ 100..=5000) => ms as u32,
                _ => return Err("`ms` is 100 to 5000".to_owned()),
            };
            let jobs = match o.get("jobs") {
                None => Vec::new(),
                Some(Value::Array(items)) if !items.is_empty() => items
                    .iter()
                    .map(|kind| kind.as_str().map(str::to_owned))
                    .collect::<Option<_>>()
                    .ok_or_else(|| "`jobs` is a list of the jobs' kinds".to_owned())?,
                Some(_) => return Err("`jobs` is a list of the jobs' kinds".to_owned()),
            };
            let print = match o.get("print") {
                None => None,
                Some(n) => Some(n.as_u64().ok_or_else(|| "`print` is a whole number".to_owned())?),
            };
            if jobs.is_empty() && print.is_none() {
                Input::Wait { ms }
            } else {
                Input::Ends { ms, jobs, print }
            }
        }
    })
}

/// A frame line's request.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FrameRequest {
    /// The file name in the frames folder.
    pub file: String,
    /// Whether the window settles first (a look does not run a frame).
    pub settle: bool,
    /// A region of the frame to enlarge twice, in frame pixels.
    pub zoom: Option<[u32; 4]>,
    /// Whether the frame is painted (`"paint":false`: a replay settles as the run did and paints nothing, the
    /// harness's replay of a frame it already has).
    pub paint: bool,
}

/// Reads a frame line's object.
///
/// # Errors
///
/// A text naming the first problem.
pub fn parse_frame(o: &Map<String, Value>) -> Result<FrameRequest, String> {
    parse_frame_in(o, Geometry::DEFAULT)
}

/// [`parse_frame`] with a zoom checked against the frame of `g`.
///
/// # Errors
///
/// As [`parse_frame`].
pub fn parse_frame_in(o: &Map<String, Value>, g: Geometry) -> Result<FrameRequest, String> {
    if let Some(extra) = o
        .keys()
        .find(|k| !["frame", "settle", "zoom", "paint"].contains(&k.as_str()))
    {
        return Err(format!("unknown member `{extra}` of a frame line"));
    }
    let file = o
        .get("frame")
        .and_then(Value::as_str)
        .filter(|f| {
            f.ends_with(".png")
                && f.len() <= 40
                && f.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
                && !f.starts_with('.')
        })
        .ok_or_else(|| "`frame` is a plain file name ending in .png".to_owned())?;
    let settle = match o.get("settle") {
        None => true,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("`settle` is true or false".to_owned()),
    };
    let paint = match o.get("paint") {
        None => true,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("`paint` is true or false".to_owned()),
    };
    let zoom = match o.get("zoom") {
        None => None,
        Some(Value::Array(a)) if a.len() == 4 => {
            let v: Vec<u32> = a
                .iter()
                .filter_map(|n| n.as_u64().and_then(|n| u32::try_from(n).ok()))
                .collect();
            let [x, y, w, h] = v[..] else {
                return Err("`zoom` is [x, y, w, h] in frame pixels".to_owned());
            };
            if w == 0
                || h == 0
                || w > ZOOM_MAX.0
                || h > ZOOM_MAX.1
                || x.checked_add(w).is_none_or(|end| end > g.frame_width())
                || y.checked_add(h).is_none_or(|end| end > g.frame_height())
            {
                return Err(format!(
                    "`zoom` is at most {} × {} pixels inside the frame",
                    ZOOM_MAX.0, ZOOM_MAX.1
                ));
            }
            Some([x, y, w, h])
        }
        Some(_) => return Err("`zoom` is [x, y, w, h] in frame pixels".to_owned()),
    };
    Ok(FrameRequest {
        file: file.to_owned(),
        settle,
        zoom,
        paint,
    })
}

/// The window's point of frame pixel `(x, y)` at the default geometry, `None` in the title strip.
pub fn to_points(at: (i64, i64)) -> Option<Pos2> {
    Geometry::DEFAULT.to_points(at)
}

/// The offscreen painters of a run that paints frames.
struct Painter {
    dev: HeadlessDevice,
    window: Offscreen,
    strip: Offscreen,
    strip_ctx: egui::Context,
    /// The frees of the last frame: applied before the next frame's sets (its shapes may still use them).
    frees: Vec<egui::TextureId>,
}

/// The driver: the window's frame, its input state and the painters.
pub struct Driver {
    app: Option<App>,
    /// The shell action lines go to once the application has closed (the epilogue; a fresh headless shell).
    after: Option<ShellModel>,
    config: ShellConfig,
    ctx: egui::Context,
    frames: u64,
    /// Time without frames the clock has skipped, in seconds: the pauses before double clicks.
    paused_s: f64,
    /// The clock time of the last click's release.
    last_click_s: Option<f64>,
    pointer: Option<Pos2>,
    clipboard: String,
    paste_next: bool,
    last_delay: Option<std::time::Duration>,
    shapes: Vec<egui::epaint::ClippedShape>,
    painter: Option<Painter>,
    frames_dir: Option<PathBuf>,
    record: Option<String>,
    /// The dispatch log of the input that closed the application.
    closing_log: Option<Value>,
    closed: bool,
    /// The accessibility tree of the frame, when a test asked for it ([`Driver::enable_accesskit`]).
    access: Option<Access>,
    /// The window size and scale.
    geometry: Geometry,
    /// The folder an `answer_open` path is resolved against: the script's ([`Driver::set_script_dir`]).
    script_dir: PathBuf,
    /// The platform's answer to the next open dialog.
    answer: Rc<RefCell<Option<PathBuf>>>,
    /// The platform's answer to the dialog a pick input stands for.
    picked: Rc<RefCell<Option<Pick>>>,
    /// The file dialog that stands open until its pick line, in a record's replay ([`Driver::hold_dialogs`]).
    open: Rc<RefCell<Option<std::sync::mpsc::Sender<Pick>>>>,
    /// Whether the file dialogs stand open until their pick lines.
    holds: Rc<std::cell::Cell<bool>>,
    /// What the last line named that the replay does not have ([`crate::session_record::lacks`]).
    lacking: Option<Value>,
    /// The new IDs of the sessions the shell makes: a record's ids lines are given to it (doc 16 §3.11).
    ids: IdTape,
}

/// The accessibility tree as the frames reported it: its root and every node by ID.
#[derive(Default)]
struct Access {
    root: Option<egui::accesskit::NodeId>,
    nodes: std::collections::BTreeMap<egui::accesskit::NodeId, egui::accesskit::Node>,
}

impl Driver {
    /// A driver over a new shell with `config`; `frames_dir` is where frames go, `None` to paint none. Its file dialogs
    /// answer with names in `base` (tests; the product's is the working directory).
    ///
    /// # Errors
    ///
    /// A text when frames are wanted and the machine has no offscreen adapter.
    pub fn in_folder(
        config: ShellConfig,
        frames_dir: Option<PathBuf>,
        base: PathBuf,
    ) -> Result<Driver, String> {
        Driver::with_geometry(config, frames_dir, base, Geometry::DEFAULT)
    }

    /// [`Driver::in_folder`] with the window size and scale of `geometry`.
    ///
    /// # Errors
    ///
    /// A text when frames are wanted and the machine has no offscreen adapter.
    pub fn with_geometry(
        config: ShellConfig,
        frames_dir: Option<PathBuf>,
        base: PathBuf,
        geometry: Geometry,
    ) -> Result<Driver, String> {
        let painter = match &frames_dir {
            None => None,
            Some(_) => {
                // The default adapter, the GPU where there is one: no gate compares these frames, and a 1920 × 1080
                // frame took about 1.9 s on WARP and 40 ms on a GPU. The pixel gate stays on `offscreen::device`.
                let dev = HeadlessDevice::new()
                    .ok_or_else(|| "no offscreen adapter for a visual run".to_owned())?;
                let strip_ctx = egui::Context::default();
                crate::app::setup(&strip_ctx);
                Some(Painter {
                    window: Offscreen::new(&dev),
                    strip: Offscreen::new(&dev),
                    dev,
                    strip_ctx,
                    frees: Vec::new(),
                })
            }
        };
        // The visual driver lays out and frames the window, but a script drives it, never a person:
        // its shell submits from the script's origin, so every `HumanOnly` confirm (a release, an approval, a purge)
        // is refused while the dialogs still open, fill and frame.
        let mut shell = ShellModel::new_scripted(config.clone());
        let ids = IdTape::new();
        shell.set_id_tape(Some(ids.clone()));
        // The fixed rendering inputs, before the log is on: they are the driver's, not an input's.
        for (key, value) in [
            ("language", "en"),
            ("theme", "light"),
            ("density", "comfortable"),
            ("canvas_backend", "cpu"),
        ] {
            let _ = shell.dispatch("settings.set", &json!({ "key": key, "value": value }));
        }
        let _ = shell.dispatch("view.ui_scale", &json!({ "scale": 1.0 }));
        // No minimum text size and reduced motion, whatever the settings folder holds.
        let _ = shell.dispatch("view.min_font", &json!({ "pt": 0 }));
        let _ = shell.dispatch("view.reduce_motion", &json!({ "on": true }));
        // The start-up offer, as the window's start shows it.
        shell.start_up();
        shell.set_dispatch_log(true);
        let ctx = egui::Context::default();
        crate::app::setup(&ctx);
        let answer = Rc::new(RefCell::new(None));
        let picked = Rc::new(RefCell::new(None));
        let open = Rc::new(RefCell::new(None));
        let holds = Rc::new(std::cell::Cell::new(false));
        let platform = VisualPlatform {
            base: base.clone(),
            answer: answer.clone(),
            picked: picked.clone(),
            open: open.clone(),
            holds: holds.clone(),
        };
        Ok(Driver {
            app: Some(App::new(
                shell,
                Box::new(platform),
                None,
                crate::clock::Clock::Frame,
            )),
            after: None,
            config,
            ctx,
            frames: 0,
            paused_s: 0.0,
            last_click_s: None,
            pointer: None,
            clipboard: String::new(),
            paste_next: false,
            last_delay: None,
            shapes: Vec::new(),
            painter,
            frames_dir,
            record: None,
            closing_log: None,
            closed: false,
            access: None,
            geometry,
            script_dir: base,
            answer,
            picked,
            open,
            holds,
            lacking: None,
            ids,
        })
    }

    /// Runs a session record's replay from now on (doc 16 §3.11): by its lines ([`App::replay_by_lines`]), and each
    /// file dialog stands open, as the window's stood, until its pick line answers it.
    fn hold_dialogs(&mut self) {
        if let Some(app) = self.app.as_mut() {
            app.replay_by_lines();
            self.holds.set(true);
        }
    }

    /// Resolves the paths of `answer_open` inputs against `dir` (the script's folder; by default the folder the file
    /// dialogs answer in).
    pub fn set_script_dir(&mut self, dir: PathBuf) {
        self.script_dir = dir;
    }

    /// The shell action lines go to.
    pub fn shell_mut(&mut self) -> &mut ShellModel {
        match self.app {
            Some(ref mut app) => app.shell_mut(),
            None => {
                let config = &self.config;
                self.after
                    .get_or_insert_with(|| ShellModel::new(Mode::Headless, config.clone()))
            }
        }
    }

    /// Whether the application has closed.
    pub fn closed(&self) -> bool {
        self.closed
    }

    /// The window size and scale.
    pub fn geometry(&self) -> Geometry {
        self.geometry
    }

    /// The frames run so far.
    pub fn frame_count(&self) -> u64 {
        self.frames
    }

    /// The window's frame (tests).
    pub fn app(&self) -> Option<&App> {
        self.app.as_ref()
    }

    /// Keeps the accessibility tree of every frame from now on, for [`Driver::find`] (tests).
    pub fn enable_accesskit(&mut self) {
        self.ctx.enable_accesskit();
        self.access = Some(Access::default());
    }

    /// The centre, in frame pixels, of the first widget in the window whose accessible name is `label` (depth first,
    /// in the tree's order); `None` without one or without [`Driver::enable_accesskit`].
    pub fn find(&self, label: &str) -> Option<(i64, i64)> {
        let access = self.access.as_ref()?;
        let mut stack = vec![access.root?];
        while let Some(id) = stack.pop() {
            let Some(node) = access.nodes.get(&id) else {
                continue;
            };
            if node.label() == Some(label)
                && let Some(b) = node.bounds()
            {
                let ppp = f64::from(self.geometry.ppp());
                let x = (b.x0 + b.x1) / 2.0 * ppp;
                let y = (b.y0 + b.y1) / 2.0 * ppp + f64::from(self.geometry.strip_px());
                return Some((x.floor() as i64, y.floor() as i64));
            }
            stack.extend(node.children().iter().rev().copied());
        }
        None
    }

    /// The value of the first widget whose accessible name is `label` (a text field's text), depth first in the tree's
    /// order; `None` without one or without [`Driver::enable_accesskit`] (tests).
    pub fn value(&self, label: &str) -> Option<String> {
        let access = self.access.as_ref()?;
        let mut stack: Vec<_> = access.root.into_iter().collect();
        while let Some(id) = stack.pop() {
            let Some(node) = access.nodes.get(&id) else {
                continue;
            };
            if node.label() == Some(label) {
                return node.value().map(str::to_owned);
            }
            stack.extend(node.children().iter().rev().copied());
        }
        None
    }

    /// Every labelled widget of the window with its centre in frame pixels, in the tree's order (tests).
    pub fn labels(&self) -> Vec<(String, (i64, i64))> {
        let mut out = Vec::new();
        let Some(access) = self.access.as_ref() else {
            return out;
        };
        let mut stack: Vec<_> = access.root.into_iter().collect();
        while let Some(id) = stack.pop() {
            let Some(node) = access.nodes.get(&id) else {
                continue;
            };
            if let (Some(label), Some(b)) = (node.label(), node.bounds()) {
                let ppp = f64::from(self.geometry.ppp());
                let x = (b.x0 + b.x1) / 2.0 * ppp;
                let y = (b.y0 + b.y1) / 2.0 * ppp + f64::from(self.geometry.strip_px());
                out.push((label.to_owned(), (x.floor() as i64, y.floor() as i64)));
            }
            stack.extend(node.children().iter().rev().copied());
        }
        out
    }

    /// Every text the window shows as a widget's name or a label's value (a line of prose, a tooltip), in the tree's
    /// order (tests).
    pub fn texts(&self) -> Vec<String> {
        let mut out = Vec::new();
        let Some(access) = self.access.as_ref() else {
            return out;
        };
        let mut stack: Vec<_> = access.root.into_iter().collect();
        while let Some(id) = stack.pop() {
            let Some(node) = access.nodes.get(&id) else {
                continue;
            };
            out.extend(node.label().or(node.value()).map(str::to_owned));
            stack.extend(node.children().iter().rev().copied());
        }
        out
    }

    /// Runs one frame with `events`.
    fn frame(&mut self, mut events: Vec<Event>) {
        let Some(app) = self.app.as_mut() else { return };
        if std::mem::take(&mut self.paste_next) && !self.clipboard.is_empty() {
            events.insert(0, Event::Paste(self.clipboard.clone()));
        }
        let rect = Rect::from_min_size(Pos2::ZERO, self.geometry.window_points());
        let mut raw = egui::RawInput {
            screen_rect: Some(rect),
            time: Some(self.frames as f64 * FRAME_S + self.paused_s),
            predicted_dt: FRAME_S as f32,
            events,
            focused: true,
            system_theme: Some(egui::Theme::Light),
            ..Default::default()
        };
        if let Some(viewport) = raw.viewports.get_mut(&ViewportId::ROOT) {
            viewport.native_pixels_per_point = Some(self.geometry.ppp());
            viewport.focused = Some(true);
            viewport.inner_rect = Some(rect);
        }
        let mut output = self.ctx.run_ui(raw, |ui| app.ui(ui));
        self.frames += 1;
        if let (Some(access), Some(update)) =
            (&mut self.access, output.platform_output.accesskit_update.take())
        {
            if let Some(tree) = update.tree {
                access.root = Some(tree.root);
            }
            access.nodes.extend(update.nodes);
        }
        for command in &output.platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = command {
                self.clipboard.clone_from(text);
            }
        }
        let viewport = output.viewport_output.remove(&ViewportId::ROOT);
        self.last_delay = viewport.as_ref().map(|v| v.repaint_delay);
        if viewport
            .iter()
            .flat_map(|v| &v.commands)
            .any(|c| matches!(c, egui::ViewportCommand::RequestPaste))
        {
            self.paste_next = true;
        }
        if let Some(p) = &mut self.painter {
            let frees = std::mem::take(&mut p.frees);
            for id in frees {
                p.window.free(id);
            }
            p.window.set_textures(&p.dev, &output.textures_delta);
            p.frees = output.textures_delta.free.iter().copied().collect();
            // A stable order for the frees (a hash set).
            p.frees.sort_by_key(|id| format!("{id:?}"));
        }
        // Handled (or, without painters, not needed): egui checks that a frame's texture changes were taken.
        output.textures_delta.clear();
        self.shapes = output.shapes;
        // A running job is waited for by blocking on it, and the frame after it shows its end; a record's replay takes
        // the ends at its wait lines only.
        if !app.by_lines() && app.shell().jobs().entries().any(|e| e.is_running()) {
            let _ = app.shell_mut().wait_jobs();
            self.last_delay = Some(std::time::Duration::ZERO);
        }
        // So is the print pre-dialog's build, unless a test gate holds it.
        if !app.by_lines() && app.shell().print_waits() {
            app.shell_mut().wait_print();
            self.last_delay = Some(std::time::Duration::ZERO);
        }
        if app.shell().should_quit() {
            self.close();
        }
    }

    /// The application has closed: its shell is shut down, its command log kept for `--record`.
    fn close(&mut self) {
        if let Some(mut app) = self.app.take() {
            self.record = Some(script::record_log(app.shell()));
            self.closing_log = Some(dispatched_json(app.shell_mut()));
            app.shell_mut().shutdown();
        }
        self.closed = true;
    }

    /// Runs frames until the window settles: no repaint wanted within a frame and no job running, at most 120.
    pub fn settle(&mut self) {
        for _ in 0..MAX_SETTLE_FRAMES {
            if self.app.is_none() {
                return;
            }
            let wants = self.last_delay.is_none_or(|d| d.as_secs_f64() <= FRAME_S);
            if !wants {
                return;
            }
            self.frame(Vec::new());
        }
    }

    fn mods_event(mods: Modifiers) -> Event {
        Event::ModifiersChanged(mods)
    }

    /// The pointer at `at`: moved there, or gone when `at` is in the title strip.
    fn pointer_event(&mut self, at: (i64, i64)) -> Event {
        self.pointer = self.geometry.to_points(at);
        match self.pointer {
            Some(pos) => Event::PointerMoved(pos),
            None => Event::PointerGone,
        }
    }

    /// The pointer arrives at `at` with `mods` held, in a frame of its own, and the window settles before the button
    /// goes down, as a person's pointer travels and rests: what the window does when the pointer arrives is done
    /// before the press (a tool's name field gives up the focus when the pointer reaches the sheet, and hands the
    /// typed name to the tool in the frame after). Returns where the pointer is, `None` in the title strip (where it
    /// presses nothing, so no modifier is held).
    fn arrive(&mut self, at: (i64, i64), mods: Modifiers) -> Option<Pos2> {
        let moved = self.pointer_event(at);
        match self.pointer {
            Some(_) => self.frame(vec![Self::mods_event(mods), moved]),
            None => self.frame(vec![moved]),
        }
        self.settle();
        self.pointer
    }

    /// `times` clicks at `at` (a double click is two): the pointer arrives once, then each press and release.
    fn click_frames(&mut self, at: (i64, i64), button: PointerButton, mods: Modifiers, times: usize) {
        let Some(pos) = self.arrive(at, mods) else {
            return;
        };
        for _ in 0..times {
            let press = Event::PointerButton {
                pos,
                button,
                pressed: true,
                modifiers: mods,
            };
            self.frame(vec![Self::mods_event(mods), press]);
            let release = self.clock_s();
            self.release_frames(pos, button, mods);
            self.last_click_s = Some(release);
        }
    }

    /// The button let go at `pos`, of a click or a drag. Held modifiers are let go in a frame after the release, as
    /// a hand lets go of Shift after the click: released in the release's frame, a widget that reads the click or
    /// the drop (on release) read no modifier, so a Shift+click or Ctrl+click in a table marked nothing and a
    /// modified drag was seen unmodified.
    fn release_frames(&mut self, pos: Pos2, button: PointerButton, mods: Modifiers) {
        let mut up = vec![Event::PointerButton {
            pos,
            button,
            pressed: false,
            modifiers: mods,
        }];
        if mods == Modifiers::NONE {
            up.push(Self::mods_event(Modifiers::NONE));
        }
        self.frame(up);
        if mods != Modifiers::NONE {
            self.frame(vec![Self::mods_event(Modifiers::NONE)]);
        }
    }

    /// The frame clock: one [`FRAME_S`] per frame, plus the pauses.
    fn clock_s(&self) -> f64 {
        self.frames as f64 * FRAME_S + self.paused_s
    }

    /// Before a double click, the clock skips to [`CLICK_PAUSE_S`] after the last click, as a person pauses
    /// between two steps. Without it a script's steps run a few frames apart, and a double click right after another
    /// one counted as a triple click (egui's count), so the second row of two double-clicked rows never opened.
    fn pause_after_click(&mut self) {
        if let Some(last) = self.last_click_s {
            let since = self.clock_s() - last;
            if since < CLICK_PAUSE_S {
                self.paused_s += CLICK_PAUSE_S - since;
            }
        }
    }

    /// Sends one input and settles.
    pub fn input(&mut self, input: &Input) {
        if self.app.is_none() {
            return;
        }
        if let Input::AnswerOpen { path } = input {
            *self.answer.borrow_mut() = Some(self.script_dir.join(path));
            return;
        }
        // A pick's answer is there before any frame of the input runs (the first input's settle answers it too); in a
        // record's replay the dialog stands open until its line answers it below.
        if let Input::Pick { paths, .. } = input
            && !self.holds.get()
        {
            *self.picked.borrow_mut() = Some(self.pick_of(paths));
        }
        // An input acts on what the last frame laid out: before the first input the window has been on screen.
        if self.frames == 0 {
            self.settle();
        }
        match input {
            Input::Click { at, button, mods } => self.click_frames(*at, *button, *mods, 1),
            Input::DoubleClick { at, mods } => {
                self.pause_after_click();
                self.click_frames(*at, PointerButton::Primary, *mods, 2);
            }
            Input::Drag {
                from,
                to,
                button,
                mods,
            } => {
                if let Some(start) = self.arrive(*from, *mods) {
                    self.frame(vec![Event::PointerButton {
                        pos: start,
                        button: *button,
                        pressed: true,
                        modifiers: *mods,
                    }]);
                    let (fx, fy) = (from.0 as f64, from.1 as f64);
                    let (tx, ty) = (to.0 as f64, to.1 as f64);
                    for k in 1..=DRAG_STEPS {
                        let t = f64::from(k) / f64::from(DRAG_STEPS);
                        let at = (
                            (fx + (tx - fx) * t).round() as i64,
                            (fy + (ty - fy) * t).round() as i64,
                        );
                        // The pointer stays in the window while the button is down (the strip clamps to its edge).
                        let at = (at.0, at.1.max(i64::from(self.geometry.strip_px())));
                        let ev = self.pointer_event(at);
                        self.frame(vec![ev]);
                    }
                    let end = self.pointer.unwrap_or(start);
                    self.release_frames(end, *button, *mods);
                }
            }
            Input::Scroll { at, dx, dy, mods } => {
                let moved = self.pointer_event(*at);
                let mut events = vec![Self::mods_event(*mods), moved];
                if self.pointer.is_some() {
                    events.push(Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Line,
                        delta: Vec2::new(-(*dx as f32), -(*dy as f32)),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Unknown,
                        modifiers: *mods,
                    });
                }
                self.frame(events);
                self.frame(vec![Self::mods_event(Modifiers::NONE)]);
            }
            Input::Type { text } => {
                for c in text.chars() {
                    self.frame(vec![Event::Text(c.to_string())]);
                }
            }
            Input::Key { key, mods, repeat } => {
                for _ in 0..*repeat {
                    self.key_frames(*key, *mods);
                }
            }
            Input::Hover { at } => {
                let ev = self.pointer_event(*at);
                self.frame(vec![ev]);
            }
            Input::Wait { ms } => self.wait_frames(*ms),
            // A record's wait line: the ends it names, in its order, and no other; what the replay does not run is
            // said in its transcript.
            Input::Ends { ms, jobs, print } => {
                if let Some(app) = self.app.as_mut() {
                    let shell = app.shell_mut();
                    let absent = shell.take_job_ends(jobs);
                    let mut lacking = Map::new();
                    if !absent.is_empty() {
                        lacking.insert("jobs".to_owned(), Value::from(absent));
                    }
                    if let Some(generation) = print.filter(|g| !shell.take_print_end(*g)) {
                        lacking.insert("print".to_owned(), Value::from(generation));
                    }
                    self.lacking = (!lacking.is_empty()).then_some(Value::Object(lacking));
                }
                self.wait_frames(*ms);
            }
            // In a record's replay the dialog its line names stands open: its answer goes to it, and the next frame
            // takes it. A dialog of another action stays open, and the line says what it lacks.
            Input::Pick { paths, asked_by } if self.holds.get() => {
                self.frame(Vec::new());
                let open = self.open.borrow_mut().take();
                let asking = self.app.as_ref().and_then(App::asking);
                match open {
                    Some(dialog) if asked_by.is_none() || asking == asked_by.as_deref() => {
                        let _ = dialog.send(self.pick_of(paths));
                        self.frame(Vec::new());
                    }
                    other => {
                        *self.open.borrow_mut() = other;
                        self.lacking = Some(json!({ "for": asked_by }));
                    }
                }
            }
            // The next frame's start answers the dialog the line before asked for; the answer answers no later one.
            Input::Pick { .. } => {
                self.frame(Vec::new());
                self.settle();
                *self.picked.borrow_mut() = None;
            }
            Input::AnswerOpen { .. } => {}
        }
        self.settle();
    }

    /// Frames of the frame clock until `ms` milliseconds have passed.
    fn wait_frames(&mut self, ms: u32) {
        let n = (f64::from(ms) / 1000.0 / FRAME_S).ceil() as u32;
        for _ in 0..n {
            self.frame(Vec::new());
        }
    }

    /// The answer of a pick input: its files in the script's folder, or cancelled.
    fn pick_of(&self, paths: &[String]) -> Pick {
        let found = |p: &String| self.script_dir.join(p);
        match paths {
            [] => Pick::Cancelled,
            [path] => Pick::Path(found(path)),
            paths => Pick::Paths(paths.iter().map(found).collect()),
        }
    }

    /// One key press and release, as `egui-winit` reports it: Ctrl+C, Ctrl+X and Ctrl+V become the clipboard's
    /// events, a printable key without Ctrl or Alt also types its character.
    fn key_frames(&mut self, key: Option<Key>, mods: Modifiers) {
        let Some(key) = key else {
            self.frame(vec![Self::mods_event(mods)]);
            self.frame(vec![Self::mods_event(Modifiers::NONE)]);
            return;
        };
        let command = mods.command_only();
        let mut down = vec![Self::mods_event(mods)];
        match key {
            Key::C if command => down.push(Event::Copy),
            Key::X if command => down.push(Event::Cut),
            Key::V if command => {
                if !self.clipboard.is_empty() {
                    down.push(Event::Paste(self.clipboard.clone()));
                }
            }
            _ => {
                down.push(Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: true,
                    repeat: false,
                    modifiers: mods,
                });
                if !mods.ctrl
                    && !mods.alt
                    && let Some(text) = key_text(key, mods.shift)
                {
                    down.push(Event::Text(text));
                }
            }
        }
        self.frame(down);
        self.frame(vec![
            Event::Key {
                key,
                physical_key: Some(key),
                pressed: false,
                repeat: false,
                modifiers: mods,
            },
            Self::mods_event(Modifiers::NONE),
        ]);
    }

    /// Paints the current frame: the title strip over the window (1536 × 994 pixels at the default geometry). `None`
    /// without painters.
    pub fn paint(&mut self) -> Option<RgbaImage> {
        let title = match &self.app {
            Some(app) => app.shell().title(),
            None => String::new(),
        };
        let tokens = crate::theme::current(&self.ctx);
        let p = self.painter.as_mut()?;
        let window = p.window.paint(
            &p.dev,
            &self.ctx,
            self.shapes.clone(),
            self.geometry.window_pixels(),
            self.geometry.ppp(),
        );
        let strip = paint_strip(p, &tokens, &title, self.frames, self.geometry);
        let mut pixels = strip.pixels;
        pixels.extend_from_slice(&window.pixels);
        Some(RgbaImage {
            width: window.width,
            height: strip.height + window.height,
            pixels,
        })
    }

    /// Answers a frame line: settles unless it is a look, paints, writes the PNG and returns its SHA-256.
    ///
    /// # Errors
    ///
    /// A text when the PNG could not be written.
    pub fn frame_line(&mut self, request: &FrameRequest) -> Result<Option<String>, String> {
        if request.settle || self.frames == 0 {
            self.settle();
        }
        let painted = if request.paint {
            self.paint_to(request)
        } else {
            Ok(None)
        };
        // The person looks at a turn's picture before the next input.
        if request.settle {
            self.paused_s += LOOK_S;
        }
        painted
    }

    /// Paints the frame of `request` to its file and returns the PNG's SHA-256; `None` without a frames folder or
    /// painters.
    fn paint_to(&mut self, request: &FrameRequest) -> Result<Option<String>, String> {
        let Some(dir) = self.frames_dir.clone() else {
            return Ok(None);
        };
        if self.app.is_none() {
            return Ok(None);
        }
        let Some(mut image) = self.paint() else {
            return Ok(None);
        };
        if let Some([x, y, w, h]) = request.zoom {
            image = enlarge(&image, x, y, w, h);
        }
        let bytes = encode_png(&image, Some(self.geometry.dpi()));
        let path = dir.join(&request.file);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        std::fs::write(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Some(format!("{:x}", Sha256::digest(&bytes))))
    }
}

/// The character a key types (letters, digits, space and ASCII punctuation), `None` for the others.
fn key_text(key: Key, shift: bool) -> Option<String> {
    if key == Key::Space {
        return Some(" ".to_owned());
    }
    let symbol = key.symbol_or_name();
    let mut chars = symbol.chars();
    let c = chars.next()?;
    if chars.next().is_some() || !c.is_ascii_graphic() {
        return None;
    }
    Some(if c.is_ascii_alphabetic() && !shift {
        c.to_ascii_lowercase().to_string()
    } else {
        c.to_string()
    })
}

/// The title strip: the theme's chrome surface, the title at the left, a subtle line below.
fn paint_strip(
    p: &mut Painter,
    tokens: &crate::theme::Tokens,
    title: &str,
    frames: u64,
    g: Geometry,
) -> RgbaImage {
    let ppp = g.ppp();
    let height = g.strip_px() as f32 / ppp;
    let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(g.window_points().x, height));
    let mut raw = egui::RawInput {
        screen_rect: Some(rect),
        time: Some(frames as f64 * FRAME_S),
        predicted_dt: FRAME_S as f32,
        ..Default::default()
    };
    if let Some(viewport) = raw.viewports.get_mut(&ViewportId::ROOT) {
        viewport.native_pixels_per_point = Some(ppp);
    }
    let fill = tokens.surface_chrome.color32();
    let line = crate::theme::stroke(1.0 / ppp, tokens.border_subtle);
    let inset = tokens.space_2 * 2.0;
    let text = tokens.text_primary.color32();
    let size = tokens.type_label.size;
    let mut output = p.strip_ctx.run_ui(raw, |ui| {
        let painter = ui.painter();
        painter.rect_filled(rect, crate::theme::SQUARE, fill);
        painter.hline(rect.x_range(), rect.bottom() - 0.5 / ppp, line);
        painter.text(
            Pos2::new(inset, rect.center().y),
            egui::Align2::LEFT_CENTER,
            title,
            egui::FontId::proportional(size),
            text,
        );
    });
    p.strip.set_textures(&p.dev, &output.textures_delta);
    let image = p.strip.paint(
        &p.dev,
        &p.strip_ctx,
        std::mem::take(&mut output.shapes),
        [g.frame_width(), g.strip_px()],
        ppp,
    );
    p.strip.free_textures(&output.textures_delta);
    output.textures_delta.clear();
    image
}

/// The region `x, y, w, h` of `image`, each pixel twice as wide and high (a zoom: a picture only).
fn enlarge(image: &RgbaImage, x: u32, y: u32, w: u32, h: u32) -> RgbaImage {
    let mut pixels = Vec::with_capacity((w * h * 16) as usize);
    for row in y..y + h {
        let start = ((row * image.width + x) * 4) as usize;
        let line = &image.pixels[start..start + (w * 4) as usize];
        let mut wide = Vec::with_capacity(line.len() * 2);
        for px in line.as_chunks::<4>().0 {
            wide.extend_from_slice(px);
            wide.extend_from_slice(px);
        }
        pixels.extend_from_slice(&wide);
        pixels.extend_from_slice(&wide);
    }
    RgbaImage {
        width: w * 2,
        height: h * 2,
        pixels,
    }
}

/// The `dispatched` member: the dispatch log of an input as `[{action, outcome, reason}]`.
fn dispatched_json(shell: &mut ShellModel) -> Value {
    Value::Array(
        shell
            .take_dispatch_log()
            .into_iter()
            .map(|e| json!({"action": e.action, "outcome": e.outcome, "reason": e.reason}))
            .collect(),
    )
}

/// What one script line is.
enum Line {
    Blank,
    Action(script::Step),
    Input(Value, Input),
    Frame(FrameRequest),
    Event(Value, crate::app::Event),
    Ids(Vec<ew_viewmodel::ew_api::output::Uuid>),
}

/// Whether `raw` is an ids line of a session record (doc 16 §3.11).
fn is_ids_line(raw: &str) -> bool {
    serde_json::from_str::<Map<String, Value>>(raw).is_ok_and(|o| o.contains_key("ids"))
}

/// Reads one line: input, frame, event and ids lines here, the header, action lines and comments by the script parser
/// (whose line count covers every line).
fn read_line(parser: &mut ScriptParser, raw: &str, number: usize, g: Geometry) -> Result<Line, ScriptError> {
    let malformed = |message: String| ScriptError::Malformed {
        line: number,
        message,
    };
    if parser.header_seen() && !raw.trim().is_empty() && !script::is_comment(raw) {
        let value: Value = serde_json::from_str(raw).map_err(|e| malformed(format!("not JSON: {e}")))?;
        if let Value::Object(o) = &value {
            if o.contains_key("input") {
                parser.feed("")?;
                let input = parse_input_in(o, g).map_err(malformed)?;
                return Ok(Line::Input(value, input));
            }
            if o.contains_key("frame") {
                parser.feed("")?;
                return parse_frame_in(o, g).map(Line::Frame).map_err(malformed);
            }
            if o.contains_key("event") {
                parser.feed("")?;
                let event = crate::session_record::event_of_line(o).map_err(malformed)?;
                return Ok(Line::Event(value, event));
            }
            if o.contains_key("ids") {
                parser.feed("")?;
                return crate::session_record::ids_of_line(o)
                    .map(Line::Ids)
                    .map_err(malformed);
            }
        }
    }
    Ok(match parser.feed(raw)? {
        None => Line::Blank,
        Some(step) => Line::Action(step),
    })
}

/// Runs the visual mode (`--headless --visual`) and returns the process exit code; the transcript goes to `out`. The
/// file dialogs answer with names in the working directory (the run's `work/`).
pub fn run(
    config: ShellConfig,
    args: &HeadlessArgs,
    stdin: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    run_in_folder(config, args, PathBuf::new(), stdin, out, err)
}

/// [`run`] whose file dialogs answer with names in `base` (tests: never the crate's own folder).
pub fn run_in_folder(
    mut config: ShellConfig,
    args: &HeadlessArgs,
    base: PathBuf,
    stdin: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    if let Some(dir) = &args.config_dir {
        // The library tiers stay (`EW_DATA_DIR` names them for a script), and so do the resources the
        // program found.
        config = ShellConfig::in_dir(dir, &config.app_version)
            .with_libraries(config.libraries)
            .with_resources(config.resources);
    }
    let frames_dir = if args.no_frames { None } else { args.frames.clone() };
    let mut driver = match Driver::with_geometry(config, frames_dir, base, args.geometry) {
        Ok(d) => d,
        Err(message) => {
            let _ = writeln!(err, "error: {message}");
            return 2;
        }
    };
    let code = run_driver(&mut driver, args, stdin, out, err);
    driver.shell_mut().shutdown();
    code
}

/// [`run_in_folder`] on a driver the caller made, which it shuts down itself (a test gives its shell a source of new
/// IDs first and reads its state after the run).
pub fn run_driver(
    driver: &mut Driver,
    args: &HeadlessArgs,
    stdin: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let mut sink = |line: &str| -> io::Result<()> {
        out.write_all(line.as_bytes())?;
        out.write_all(b"\n")?;
        out.flush()
    };
    // A file is read ahead for the IDs of a line (the ids lines after it), stdin never: its writer may wait for the
    // line's transcript before it writes the next.
    let mut ids = IdsWatch {
        tape: driver.ids.clone(),
        ahead: false,
        holds: false,
        told: false,
    };
    let lines: Box<dyn Iterator<Item = io::Result<String>>> = match &args.script {
        ScriptSource::File(path) => match std::fs::read_to_string(path) {
            Ok(text) => {
                if let Some(name) = path.file_name() {
                    driver.shell_mut().set_origin_file(&name.to_string_lossy());
                }
                // An `answer_open` path is the script's folder's.
                if let Some(dir) = path.parent() {
                    driver.set_script_dir(dir.to_path_buf());
                }
                ids.ahead = true;
                ids.holds = text.lines().any(is_ids_line);
                Box::new(
                    text.lines()
                        .map(|l| Ok(l.to_owned()))
                        .collect::<Vec<_>>()
                        .into_iter(),
                )
            }
            Err(e) => {
                let _ = writeln!(err, "error: {}: {e}", path.display());
                return 2;
            }
        },
        ScriptSource::Stdin => {
            driver.shell_mut().set_origin_file("stdin");
            Box::new(stdin.lines())
        }
    };
    let ended = drive(driver, lines, args.keep_going, &mut ids, &mut sink);
    let code = match ended {
        Err(e) => {
            let _ = writeln!(err, "error: {e}");
            2
        }
        Ok(Err(e)) => {
            let _ = writeln!(err, "error: {e}");
            2
        }
        Ok(Ok(code)) => code,
    };
    // A record cut short while an export ran (the window closed before it took the export's end) ends with its replay
    // holding the export: it goes on to its end below, as a run's end lets every job go, and the transcript says so.
    if driver.holds.get() {
        let held: Vec<&str> = driver
            .shell_mut()
            .jobs()
            .entries()
            .filter(|e| e.is_running() && e.kind.writes_file())
            .map(|e| e.kind.word())
            .collect();
        if !held.is_empty() {
            let _ = sink(&format!("{{\"held\":{{\"jobs\":{}}}}}", Value::from(held)));
        }
    }
    let shell = driver.shell_mut();
    let unseen = shell.wait_jobs();
    for text in &unseen {
        let _ = writeln!(err, "error: {text}");
    }
    let mut code = code;
    if code == 0 && !driver.closed() && driver.shell_mut().is_dirty() {
        let _ = writeln!(err, "error: {}", strings::text(key!("error-unsaved-at-end")));
        code = 1;
    }
    if !unseen.is_empty() && code == 0 {
        code = 1;
    }
    if let Some(path) = &args.record {
        let text = match driver.record.clone() {
            Some(t) => t,
            None => script::record_log(driver.shell_mut()),
        };
        if let Err(e) = std::fs::write(path, text) {
            let _ = writeln!(err, "error: {}: {e}", path.display());
            return 2;
        }
    }
    code
}

/// The transcript's header: the shell's, and at a geometry other than the default its window and scale after the
/// version (`{"$schema":…,"version":…,"window":[1920,1080],"ppp":1}`).
pub fn transcript_header(version: &str, g: Geometry) -> String {
    let header = script::transcript_header(version);
    if g.is_default() {
        return header;
    }
    let open = header.strip_suffix('}').unwrap_or(&header);
    format!(
        "{open},\"window\":[{},{}],\"ppp\":{}}}",
        g.width,
        g.height,
        g.ppp_text()
    )
}

/// The action lines' extension: the headless mode's snapshots, and `ui.dismiss` while the app menu is open, which
/// closes only the menu as in the window's event loop.
struct Steps {
    ctx: egui::Context,
}

impl script::StepExtension for Steps {
    fn handle(
        &mut self,
        shell: &mut ShellModel,
        action: &str,
        params: &Value,
    ) -> Option<ew_viewmodel::shell::Outcome> {
        if action == "ui.dismiss" && crate::app::menu_takes_dismiss(&self.ctx) {
            return Some(ew_viewmodel::shell::Outcome::Done);
        }
        crate::headless::Snapshot.handle(shell, action, params)
    }
}

/// The transcript line of an input or event line (`member`, its `value`) that ran as step `number`: what it
/// dispatched and the state, or `"closed":true` with what it dispatched when it closed the application.
fn step_line(driver: &mut Driver, number: usize, member: &str, value: &Value) -> String {
    match driver.app.as_mut() {
        Some(app) => {
            let shell = app.shell_mut();
            let dispatched = dispatched_json(shell);
            let state = script::state_json(shell);
            shell.alias_text(&format!(
                "{{\"step\":{number},\"{member}\":{value},\"dispatched\":{dispatched},\"state\":{state}}}"
            ))
        }
        None => {
            // The line closed the application: what it dispatched is in the closed shell's log, which `close` kept.
            let dispatched = driver.closing_log.take().unwrap_or(Value::Array(Vec::new()));
            format!("{{\"step\":{number},\"{member}\":{value},\"dispatched\":{dispatched},\"closed\":true}}")
        }
    }
}

/// What a run tells of the new IDs a session record holds (doc 16 §3.11): once, at the first line that minted more
/// than its ids lines hold or fewer.
struct IdsWatch {
    tape: IdTape,
    /// Whether the script is read ahead for a line's ids lines (a file, not stdin).
    ahead: bool,
    /// Whether the script holds an ids line (a record): a script without one mints from the system and says nothing.
    holds: bool,
    /// Whether the run has told it.
    told: bool,
}

impl IdsWatch {
    /// After the line at `line` of the script ran: its IDs settled, and told when they ran out or were left over.
    fn settle(&mut self, line: usize, sink: &mut dyn FnMut(&str) -> io::Result<()>) -> io::Result<()> {
        let (left, minted) = self.tape.settle();
        if !self.holds || (left == 0 && minted == 0) {
            return Ok(());
        }
        if minted > 0 {
            self.tell(
                &format!("{{\"ids\":\"ran out\",\"line\":{line},\"minted\":{minted}}}"),
                sink,
            )
        } else {
            self.tell(
                &format!("{{\"ids\":\"left over\",\"line\":{line},\"left\":{left}}}"),
                sink,
            )
        }
    }

    fn tell(&mut self, note: &str, sink: &mut dyn FnMut(&str) -> io::Result<()>) -> io::Result<()> {
        if std::mem::replace(&mut self.told, true) {
            return Ok(());
        }
        sink(note)
    }
}

/// The script loop: the transcript's lines to `sink`; the exit code, or the usage error that ended the run.
fn drive(
    driver: &mut Driver,
    lines: Box<dyn Iterator<Item = io::Result<String>> + '_>,
    keep_going: bool,
    ids: &mut IdsWatch,
    sink: &mut dyn FnMut(&str) -> io::Result<()>,
) -> io::Result<Result<i32, ScriptError>> {
    let version = driver.config.app_version.clone();
    driver.shell_mut().reset_aliases();
    sink(&transcript_header(&version, driver.geometry))?;
    let mut parser = ScriptParser::new();
    let mut ext = Steps {
        ctx: driver.ctx.clone(),
    };
    let mut number = 0usize;
    let mut not_done = 0usize;
    // Whether the script's paths are names in its folder (a session record's).
    let mut named_paths = false;
    // What was minted before the script is none of its lines'.
    let _ = ids.tape.settle();
    let mut lines = lines.enumerate().peekable();
    while let Some((i, raw)) = lines.next() {
        let raw = raw?;
        let header = !parser.header_seen();
        let line = match read_line(&mut parser, &raw, i + 1, driver.geometry) {
            Ok(l) => l,
            Err(e) => return Ok(Err(e)),
        };
        // A session record says so in its header: nothing of its replay happens by the runner's own time, and its
        // paths are names in its folder.
        if header && parser.header_seen() {
            use crate::session_record::{BY_LINES, NAMED_PATHS, says};
            if says(&raw, BY_LINES) {
                driver.hold_dialogs();
            }
            named_paths = says(&raw, NAMED_PATHS);
        }
        // A line's IDs: the ids lines after it, comment and blank lines between them read here.
        if ids.ahead && matches!(line, Line::Action(_) | Line::Input(..) | Line::Event(..)) {
            while let Some((j, Ok(next))) = lines.peek() {
                let j = *j;
                if !(next.trim().is_empty() || script::is_comment(next) || is_ids_line(next)) {
                    break;
                }
                let Some((_, Ok(next))) = lines.next() else { break };
                match read_line(&mut parser, &next, j + 1, driver.geometry) {
                    Ok(Line::Ids(given)) => ids.tape.give(given),
                    Ok(_) => {}
                    Err(e) => return Ok(Err(e)),
                }
            }
        }
        match line {
            Line::Blank => {}
            Line::Ids(left) => {
                // Read in the main loop, an ids line follows no line it can be given to.
                ids.holds = true;
                let (line, left) = (i + 1, left.len());
                ids.tell(
                    &format!("{{\"ids\":\"left over\",\"line\":{line},\"left\":{left}}}"),
                    sink,
                )?;
            }
            Line::Action(mut step) => {
                number += 1;
                if named_paths {
                    step.params = crate::session_record::params_found_in(
                        &step.action,
                        &step.params,
                        &driver.script_dir,
                    );
                }
                // A job or a notification the line names by what it is, is the one the replay has of that name; a
                // line that names one the replay does not have does nothing, as an event line.
                let shell = driver.shell_mut();
                match crate::session_record::params_here(&step.action, &step.params, shell) {
                    Err(lacks) => {
                        driver.lacking = Some(lacks);
                        let action = Value::from(step.action.as_str());
                        sink(&step_line(driver, number, "action", &action))?;
                        ids.settle(i + 1, sink)?;
                    }
                    Ok(params) => {
                        step.params = params;
                        let result = script::run_step(shell, &mut ext, number, &step);
                        // An action line's own dispatches are its outcome, not an input's.
                        let _ = shell.take_dispatch_log();
                        // The model changed under the window: the next frame line settles it (the last frame's
                        // repaint delay was the window's answer to its own input, not to this line).
                        driver.last_delay = None;
                        sink(&result.line)?;
                        ids.settle(i + 1, sink)?;
                        if !result.ok {
                            if !keep_going {
                                return Ok(Ok(1));
                            }
                            not_done += 1;
                        }
                        if driver.shell_mut().should_quit() {
                            driver.close();
                            return Ok(Ok(i32::from(not_done > 0)));
                        }
                    }
                }
            }
            Line::Input(value, input) => {
                number += 1;
                if driver.closed() {
                    sink(&format!(
                        "{{\"step\":{number},\"input\":{value},\"dispatched\":[],\"closed\":true}}"
                    ))?;
                } else {
                    driver.input(&input);
                    sink(&step_line(driver, number, "input", &value))?;
                }
                ids.settle(i + 1, sink)?;
            }
            Line::Event(value, event) => {
                number += 1;
                if let Some(app) = driver.app.as_mut() {
                    // A record's line acts only on what it names: the form, the question, the banner, the toast.
                    let there = crate::session_record::There::of(app.shell());
                    let event = match value.as_object() {
                        Some(o) => crate::session_record::event_here(event, o, &there),
                        None => event,
                    };
                    let line = value.as_object().filter(|_| app.by_lines());
                    driver.lacking = line.and_then(|o| crate::session_record::lacks(&event, o, &there));
                    let event = if named_paths {
                        crate::session_record::event_found_in(&event, there.form, &driver.script_dir)
                    } else {
                        event
                    };
                    if driver.lacking.is_none() {
                        app.apply(event);
                    }
                    // The model changed under the window, as after an action line.
                    driver.last_delay = None;
                    if driver.shell_mut().should_quit() {
                        driver.close();
                    }
                    sink(&step_line(driver, number, "event", &value))?;
                } else {
                    sink(&format!(
                        "{{\"step\":{number},\"event\":{value},\"dispatched\":[],\"closed\":true}}"
                    ))?;
                }
                ids.settle(i + 1, sink)?;
            }
            Line::Frame(request) => {
                let sha = match driver.frame_line(&request) {
                    Ok(sha) => sha,
                    Err(message) => {
                        return Ok(Err(ScriptError::Malformed { line: i + 1, message }));
                    }
                };
                let sha = sha.map_or(Value::Null, Value::from);
                // What settling before the frame dispatched (the start frame's layout) is the frame line's.
                let tail = match driver.app.as_mut() {
                    Some(app) => format!(",\"dispatched\":{}", dispatched_json(app.shell_mut())),
                    None => ",\"closed\":true".to_owned(),
                };
                sink(&format!(
                    "{{\"frame\":{},\"sha256\":{sha}{tail}}}",
                    Value::from(request.file.as_str())
                ))?;
            }
        }
        // What a record's line named that the replay does not have, said after its line
        // (`{"lacks":{"jobs":["pdf"]},"line":9}`): the replay did not reproduce the session there, and ends with exit
        // code 1 after its last line.
        if let Some(lacks) = driver.lacking.take() {
            sink(&format!("{{\"lacks\":{lacks},\"line\":{}}}", i + 1))?;
            not_done += 1;
        }
    }
    Ok(match parser.finish() {
        Ok(()) => Ok(i32::from(not_done > 0)),
        Err(e) => Err(e),
    })
}
