// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The visual run's side of the protocol (visual spec §3 and §4): `do` sends mouse and key inputs and
//! answers with one frame, `look` paints the current frame again (or a zoom of it), and nothing textual reaches the
//! agent. The inputs are checked here with the texts of the visual driver (`elektrawatt --headless --visual`), so that
//! a line the driver would refuse never reaches it: the harness has no edge to the product crates, so the checks
//! are mirrored, and the product's own tests hold the same names.

use std::fmt::Write as _;

use anyhow::Result;
use serde_json::{Map, Value, json};

use super::protocol::{apply_caps, derive_state, ended, lost_message, mark_lost};
use super::run::{FRAME_LINE, INPUT_LINE, Run, RunJson, Turn, VISUAL_WINDOW, append, step_line};
use super::session::{Backend, Lost};

/// The largest zoom region in frame pixels.
pub const ZOOM_MAX: (i64, i64) = (768, 497);
/// The most inputs of one `do`.
pub const MAX_INPUTS: usize = 12;
/// The most milliseconds the `wait` inputs of one `do` may add up to.
pub const MAX_WAIT_MS: u64 = 10_000;

/// The window size and scale of a visual run: the window in points and the pixels per point in hundredths.
/// It mirrors the driver's `Geometry` (the harness has no edge to the product crates), with its texts; the product's
/// tests hold the same frame sizes. A `run.json` without `window` or `ppp` reads as [`Geometry::DEFAULT`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Geometry {
    /// The window in points.
    pub window: [u32; 2],
    /// The pixels per point in hundredths (120 is 1.2).
    pub ppp_hundredths: u32,
}

/// `round(n × hundredths / 100)`, halves up.
fn scaled(n: u32, hundredths: u32) -> u32 {
    (n * hundredths + 50) / 100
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

impl Geometry {
    /// 1920 × 1080 points at 1 pixel per point: frames of 1920 × 1108 pixels.
    pub const DEFAULT: Geometry = Geometry {
        window: VISUAL_WINDOW,
        ppp_hundredths: 100,
    };

    /// The geometry of `--window <W>x<H>` and `--ppp <n>` (each `None` when not given), checked as the driver checks
    /// it: W 1024 to 3840, H 640 to 2160 points, ppp 1 to 3, a frame of at most 3840 × 2400 pixels.
    ///
    /// # Errors
    ///
    /// The driver's text for the first problem.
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
            g.window = [w, h];
        }
        if let Some(text) = ppp {
            g.ppp_hundredths = hundredths(text)
                .filter(|n| (100..=300).contains(n))
                .ok_or_else(|| "--ppp needs a number from 1 to 3".to_owned())?;
        }
        if g.frame_width() > 3840 || g.frame_height() > 2400 {
            return Err("--window and --ppp make a frame larger than 3840 × 2400 pixels".to_owned());
        }
        Ok(g)
    }

    /// The geometry a run recorded; the default where `run.json` has none.
    pub fn of(rj: &RunJson) -> Geometry {
        Geometry {
            window: rj.window.unwrap_or(VISUAL_WINDOW),
            ppp_hundredths: rj
                .ppp
                .map_or(Geometry::DEFAULT.ppp_hundredths, |p| (p * 100.0).round() as u32),
        }
    }

    /// The pixels per point as `run.json` records it.
    pub fn ppp(&self) -> f64 {
        f64::from(self.ppp_hundredths) / 100.0
    }

    /// The pixels per point as a flag value (`1.2`, `1`, `1.25`).
    pub fn ppp_text(&self) -> String {
        let (int, frac) = (self.ppp_hundredths / 100, self.ppp_hundredths % 100);
        match frac {
            0 => format!("{int}"),
            f if f % 10 == 0 => format!("{int}.{}", f / 10),
            f => format!("{int}.{f:02}"),
        }
    }

    /// The title strip's height in pixels: `round(28 × ppp)`.
    pub fn strip_px(&self) -> i64 {
        i64::from(scaled(28, self.ppp_hundredths))
    }

    /// The frame's width in pixels.
    pub fn frame_width(&self) -> i64 {
        i64::from(scaled(self.window[0], self.ppp_hundredths))
    }

    /// The frame's height in pixels (window and title strip).
    pub fn frame_height(&self) -> i64 {
        i64::from(scaled(self.window[1], self.ppp_hundredths)) + self.strip_px()
    }

    /// The flags that give the product this geometry: none at the default (every earlier run's command line).
    pub fn app_args(&self) -> Vec<String> {
        if *self == Geometry::DEFAULT {
            return Vec::new();
        }
        vec![
            "--window".to_owned(),
            format!("{}x{}", self.window[0], self.window[1]),
            "--ppp".to_owned(),
            self.ppp_text(),
        ]
    }

    /// The composed prompt's line on the picture's size (after the help).
    pub fn prompt_line(&self) -> String {
        let (w, h) = (self.frame_width(), self.frame_height());
        format!(
            "This run's picture is {w} × {h} pixels: `x` from 0 to {}, `y` from 0 to {}; the title bar is the top {} \
             pixels.",
            w - 1,
            h - 1,
            self.strip_px()
        )
    }
}

/// A text look, a page look, a diff or the menus in a visual run.
pub const NO_TEXT_VIEW: &str = "harness: a visual run has no text view";
/// An action line from the agent of a visual run.
pub const NO_ACTIONS: &str = "harness: in a visual run you act with the mouse and the keys";
/// What `do` prints when the application closed.
pub const APP_CLOSED: &str = "harness: the application has closed";
/// What `start` prints on a host without an offscreen adapter.
pub const NO_ADAPTER: &str = "harness: no offscreen adapter for a visual run";

/// The input names of the vocabulary.
pub const INPUTS: [&str; 10] = [
    "click",
    "double_click",
    "right_click",
    "drag",
    "scroll",
    "type",
    "key",
    "hover",
    "wait",
    "answer_open",
];

/// The key names the harness accepts in a chord (any case): a subset of what the driver accepts (egui's key names and
/// its aliases), held equal by the driver's test `the_harness_key_names_are_keys`.
pub const KEY_NAMES: &[&str] = &[
    "a",
    "b",
    "c",
    "d",
    "e",
    "f",
    "g",
    "h",
    "i",
    "j",
    "k",
    "l",
    "m",
    "n",
    "o",
    "p",
    "q",
    "r",
    "s",
    "t",
    "u",
    "v",
    "w",
    "x",
    "y",
    "z",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "f1",
    "f2",
    "f3",
    "f4",
    "f5",
    "f6",
    "f7",
    "f8",
    "f9",
    "f10",
    "f11",
    "f12",
    "enter",
    "return",
    "escape",
    "esc",
    "tab",
    "backspace",
    "delete",
    "del",
    "insert",
    "home",
    "end",
    "pageup",
    "pagedown",
    "pgup",
    "pgdn",
    "space",
    "arrowup",
    "arrowdown",
    "arrowleft",
    "arrowright",
    "up",
    "down",
    "left",
    "right",
    "minus",
    "plus",
    "equals",
    "comma",
    "period",
    "slash",
    "backslash",
    "semicolon",
    "-",
    "+",
    "=",
    ",",
    ".",
    "/",
    ";",
];

/// The integer members of the inputs (the `key=value` form types them as numbers).
const INTEGER_MEMBERS: [&str; 8] = ["x", "y", "to_x", "to_y", "dx", "dy", "repeat", "ms"];

fn check_mods(text: &str) -> Result<(), String> {
    for part in text.split('+') {
        let p = part.trim().to_ascii_lowercase();
        if !matches!(p.as_str(), "ctrl" | "shift" | "alt") {
            return Err(format!("unknown modifier `{p}`"));
        }
    }
    Ok(())
}

/// Checks a chord as the driver reads it: modifiers and at most one key joined by `+` (`ctrl+s`, `ctrl++`, `alt`).
///
/// # Errors
///
/// The driver's text.
pub fn check_chord(chord: &str) -> Result<(), String> {
    if chord.is_empty() || chord.len() > 40 {
        return Err("`chord` is 1 to 40 characters".to_owned());
    }
    let (head, last) = match chord.strip_suffix("++") {
        Some(head) => (head, "+"),
        None if chord == "+" => ("", "+"),
        None => chord.rsplit_once('+').unwrap_or(("", chord)),
    };
    if !head.is_empty() {
        check_mods(head)?;
    }
    let lower = last.to_ascii_lowercase();
    if matches!(lower.as_str(), "ctrl" | "shift" | "alt") || KEY_NAMES.contains(&lower.as_str()) {
        Ok(())
    } else {
        Err(format!("unknown key `{last}`"))
    }
}

fn coordinate(o: &Map<String, Value>, name: &str, limit: i64) -> Result<(), String> {
    match o.get(name).and_then(Value::as_i64) {
        Some(v) if (0..limit).contains(&v) => Ok(()),
        Some(_) => Err(format!("`{name}` is outside the frame (0 to {})", limit - 1)),
        None => Err(format!("`{name}` is an integer frame pixel")),
    }
}

fn point(o: &Map<String, Value>, x: &str, y: &str, g: Geometry) -> Result<(), String> {
    coordinate(o, x, g.frame_width())?;
    coordinate(o, y, g.frame_height())
}

fn mods_member(o: &Map<String, Value>) -> Result<(), String> {
    match o.get("mods") {
        None => Ok(()),
        Some(Value::String(s)) => check_mods(s),
        Some(_) => Err("`mods` is text like \"ctrl+shift\"".to_owned()),
    }
}

fn button_member(o: &Map<String, Value>) -> Result<(), String> {
    match o.get("button").map(Value::as_str) {
        None | Some(Some("left" | "right" | "middle")) => Ok(()),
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

/// Checks one input object (visual spec §4.1) as the driver does, in its order, and returns the milliseconds it waits.
///
/// # Errors
///
/// The driver's text for the first problem.
pub fn check_input_in(o: &Map<String, Value>, g: Geometry) -> Result<u64, String> {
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
        "wait" => &["ms"],
        "answer_open" => &["path"],
        other => return Err(format!("unknown input `{other}`")),
    };
    if let Some(extra) = o.keys().find(|k| *k != "input" && !members.contains(&k.as_str())) {
        return Err(format!("unknown member `{extra}` of `{kind}`"));
    }
    match kind {
        // The file the next open dialog answers with: a file of the work folder, which the driver joins to it.
        "answer_open" => {
            let path = o.get("path").and_then(Value::as_str).unwrap_or_default();
            let inside = std::path::Path::new(path)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)));
            if path.is_empty() || path.chars().count() > 260 || path.chars().any(char::is_control) || !inside
            {
                return Err("`path` names a file of your work folder, such as plan.xlsx".to_owned());
            }
        }
        "click" => {
            point(o, "x", "y", g)?;
            button_member(o)?;
            mods_member(o)?;
        }
        "right_click" | "double_click" => {
            point(o, "x", "y", g)?;
            mods_member(o)?;
        }
        "drag" => {
            point(o, "x", "y", g)?;
            point(o, "to_x", "to_y", g)?;
            button_member(o)?;
            mods_member(o)?;
        }
        "scroll" => {
            let (dx, dy) = (lines_member(o, "dx")?, lines_member(o, "dy")?);
            if dx == 0 && dy == 0 {
                return Err("a scroll needs `dx` or `dy`".to_owned());
            }
            point(o, "x", "y", g)?;
            mods_member(o)?;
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
        }
        "key" => {
            let chord = o
                .get("chord")
                .and_then(Value::as_str)
                .ok_or_else(|| "`chord` names the key, like \"ctrl+s\"".to_owned())?;
            check_chord(chord)?;
            if let Some(v) = o.get("repeat")
                && !matches!(v.as_u64(), Some(1..=20))
            {
                return Err("`repeat` is 1 to 20".to_owned());
            }
        }
        "hover" => point(o, "x", "y", g)?,
        _ => match o.get("ms").and_then(Value::as_u64) {
            Some(ms @ 100..=5000) => return Ok(ms),
            _ => return Err("`ms` is 100 to 5000".to_owned()),
        },
    }
    Ok(0)
}

/// Reads a batch of inputs: 1 to 12 JSON lines, each an input object; an action line is refused.
///
/// # Errors
///
/// The refusal text (`harness: …`).
pub fn parse_inputs_in(text: &str, g: Geometry) -> Result<Vec<Map<String, Value>>, String> {
    let mut inputs = Vec::new();
    let mut waited = 0u64;
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let at = i + 1;
        let v: Value = serde_json::from_str(line).map_err(|_| format!("harness: line {at} is not JSON"))?;
        let Value::Object(o) = v else {
            return Err(format!("harness: line {at} is not an object"));
        };
        if o.contains_key("action") || !o.contains_key("input") {
            return Err(NO_ACTIONS.to_owned());
        }
        waited += check_input_in(&o, g).map_err(|e| format!("harness: line {at}: {e}"))?;
        inputs.push(o);
    }
    if inputs.is_empty() || inputs.len() > MAX_INPUTS {
        return Err(format!("harness: a batch has 1 to {MAX_INPUTS} inputs"));
    }
    if waited > MAX_WAIT_MS {
        return Err(format!("harness: a batch waits at most {MAX_WAIT_MS} ms"));
    }
    Ok(inputs)
}

/// Reads the `key=value` form of one input: `do <run> click x=412 y=96`; the integer members are numbers.
///
/// # Errors
///
/// The refusal text (`harness: …`).
pub fn parse_input_args_in(name: &str, args: &[String], g: Geometry) -> Result<Map<String, Value>, String> {
    if !INPUTS.contains(&name) {
        return Err(NO_ACTIONS.to_owned());
    }
    let mut o = Map::new();
    o.insert("input".to_owned(), Value::from(name));
    for arg in args {
        let Some((key, text)) = arg.split_once('=') else {
            return Err(format!("harness: `{arg}` is not key=value"));
        };
        let value = match text.parse::<i64>() {
            Ok(n) if INTEGER_MEMBERS.contains(&key) => Value::from(n),
            _ => Value::from(text),
        };
        o.insert(key.to_owned(), value);
    }
    let waited = check_input_in(&o, g).map_err(|e| format!("harness: {e}"))?;
    if waited > MAX_WAIT_MS {
        return Err(format!("harness: a batch waits at most {MAX_WAIT_MS} ms"));
    }
    Ok(o)
}

/// Reads `look --zoom <x> <y> <w> <h>`: a region in frame pixels, at most 768 × 497, inside the frame.
///
/// # Errors
///
/// The refusal text (`harness: …`).
pub fn parse_zoom_in(args: &[String], g: Geometry) -> Result<[i64; 4], String> {
    let bad = || {
        format!(
            "harness: look --zoom <x> <y> <w> <h>: a region of at most {} × {} frame pixels inside the frame",
            ZOOM_MAX.0, ZOOM_MAX.1
        )
    };
    let v: Vec<i64> = args.iter().filter_map(|a| a.parse().ok()).collect();
    let [x, y, w, h] = v[..] else { return Err(bad()) };
    if args.len() != 4
        || x < 0
        || y < 0
        || w < 1
        || h < 1
        || w > ZOOM_MAX.0
        || h > ZOOM_MAX.1
        || x + w > g.frame_width()
        || y + h > g.frame_height()
    {
        return Err(bad());
    }
    Ok([x, y, w, h])
}

/// Records a harness refusal of a visual run that sent nothing (a refused batch, a text look): a turn line of kind
/// `refusal`, which needs no note, and one more refusal against the cap.
///
/// # Errors
///
/// A failure of the run folder.
pub fn refuse(run: &Run, text: &str) -> Result<String> {
    let rj = run.load()?;
    if let Some(end) = &rj.end {
        return Ok(ended(end));
    }
    run.push_turn(Turn {
        kind: "refusal".to_owned(),
        refusal: Some(text.to_owned()),
        ..Turn::default()
    })?;
    run.update(|j| {
        j.counts.refusals += 1;
        apply_caps(j, false);
    })?;
    Ok(format!("{text}\n"))
}

/// The file name of a turn's frame: `t0003.png`, a look's `t0003-l1.png`, a zoom's `t0003-z1.png`.
pub fn frame_name(turn: u32, look: Option<(char, u32)>) -> String {
    match look {
        None => format!("t{turn:04}.png"),
        Some((c, k)) => format!("t{turn:04}-{c}{k}.png"),
    }
}

/// The start frame's line, the first line of a visual run's `steps.uiscript`.
pub fn start_frame_line() -> String {
    step_line(FRAME_LINE, &json!({ "frame": frame_name(0, None) }))
}

/// `do` in a visual run: every input of the batch is sent in order (no stop at a dead input, no broken rule), then the
/// batch's frame is painted. Prints exactly `frame frames/t<turn>.png`, or that the application has closed.
///
/// # Errors
///
/// A failure of the run folder or of the product that is not a lost session.
pub fn do_inputs(run: &Run, backend: &mut dyn Backend, inputs: &[Map<String, Value>]) -> Result<String> {
    let rj = run.load()?;
    if let Some(end) = &rj.end {
        return Ok(ended(end));
    }
    let st = derive_state(&run.turns()?);
    if let Some(n) = st.pending_note {
        return Ok(format!("harness: note required for turn {n}\n"));
    }
    let turn_no = st.turns + 1;
    let before = run.steps()?.len();
    let mut lines = 0u32;
    let mut sent_inputs = 0u32;
    let mut refused = 0u32;
    let mut failed = 0u32;
    let mut closed = false;
    let mut lost = false;
    let mut cap_hit = false;
    let mut send = |action: &str, params: Value| -> Result<Option<Value>> {
        let line = step_line(action, &params);
        match backend.execute(&super::session::Step {
            action: action.to_owned(),
            params,
        }) {
            Ok(sent) => {
                append(&run.path("steps.uiscript"), &format!("{line}\n"))?;
                append(&run.path("transcript.jsonl"), &format!("{}\n", sent.raw))?;
                lines += 1;
                Ok(Some(sent.value))
            }
            Err(e) if e.downcast_ref::<Lost>().is_some() => Ok(None),
            Err(e) => Err(e),
        }
    };
    for o in inputs {
        if rj.counts.steps + sent_inputs >= rj.caps.steps {
            cap_hit = true;
            break;
        }
        let Some(v) = send(INPUT_LINE, Value::Object(o.clone()))? else {
            lost = true;
            break;
        };
        sent_inputs += 1;
        for d in v["dispatched"].as_array().into_iter().flatten() {
            match d["outcome"].as_str() {
                Some("refused") => refused += 1,
                Some("failed") => failed += 1,
                _ => {}
            }
        }
        if v["closed"].as_bool() == Some(true) {
            closed = true;
            break;
        }
    }
    let file = frame_name(turn_no, None);
    if !closed && !lost {
        match send(FRAME_LINE, json!({ "frame": file }))? {
            Some(v) => closed = v["closed"].as_bool() == Some(true),
            None => lost = true,
        }
    }
    let ended_call = backend.end_call();
    if lost && lines == 0 {
        mark_lost(run);
        return Ok(lost_message(run));
    }
    ended_call?;
    let range = (lines > 0).then(|| {
        let first = u32::try_from(before + 1).unwrap_or(u32::MAX);
        [first, first + lines - 1]
    });
    run.push_turn(Turn {
        kind: "do".to_owned(),
        turn: Some(turn_no),
        steps: range,
        frame: (!closed && !lost).then(|| file.clone()),
        ..Turn::default()
    })?;
    run.update(|j| {
        j.counts.turns += 1;
        j.counts.steps += sent_inputs;
        j.counts.refused += refused;
        j.counts.failed += failed;
        if closed && j.end.is_none() {
            j.end = Some("app-closed".to_owned());
        }
        apply_caps(j, cap_hit);
    })?;
    let mut out = String::new();
    if lost {
        mark_lost(run);
        out.push_str(&lost_message(run));
    } else if closed {
        let _ = writeln!(out, "{APP_CLOSED}");
    } else {
        let _ = writeln!(out, "frame frames/{file}");
    }
    Ok(out)
}

/// `look` in a visual run: the current state painted again without input (`frames/t<turn>-l<k>.png`), or a region of
/// it enlarged twice (`--zoom`, `frames/t<turn>-z<k>.png`). At most three looks between two `do`.
///
/// # Errors
///
/// A failure of the run folder or of the product that is not a lost session.
pub fn look(run: &Run, backend: &mut dyn Backend, zoom: Option<[i64; 4]>) -> Result<String> {
    let rj = run.load()?;
    if let Some(end) = &rj.end {
        return Ok(ended(end));
    }
    let st = derive_state(&run.turns()?);
    if st.looks_since_do >= super::protocol::LOOKS_PER_TURN {
        return refuse(run, "harness: look cap per turn");
    }
    let k = st.looks_since_do + 1;
    let file = frame_name(st.turns, Some((if zoom.is_some() { 'z' } else { 'l' }, k)));
    let mut params = json!({ "frame": file, "settle": false });
    if let Some(z) = zoom {
        params["zoom"] = json!(z);
    }
    let sent = match backend.execute(&super::session::Step {
        action: FRAME_LINE.to_owned(),
        params: params.clone(),
    }) {
        Ok(s) => s,
        Err(e) if e.downcast_ref::<Lost>().is_some() => {
            mark_lost(run);
            return Ok(lost_message(run));
        }
        Err(e) => return Err(e),
    };
    let before = run.steps()?.len();
    append(
        &run.path("steps.uiscript"),
        &format!("{}\n", step_line(FRAME_LINE, &params)),
    )?;
    append(&run.path("transcript.jsonl"), &format!("{}\n", sent.raw))?;
    backend.end_call()?;
    let n = u32::try_from(before + 1).unwrap_or(u32::MAX);
    run.push_turn(Turn {
        kind: "look".to_owned(),
        steps: Some([n, n]),
        frame: Some(file.clone()),
        ..Turn::default()
    })?;
    run.update(|j| {
        j.counts.looks += 1;
        apply_caps(j, false);
    })?;
    Ok(format!("frames/{file}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blind::protocol::note;
    use crate::blind::protocol::tests::visual_fixture;

    fn inputs(lines: &[Value]) -> Vec<Map<String, Value>> {
        lines.iter().map(|v| v.as_object().cloned().unwrap()).collect()
    }

    /// Every input of a batch is sent (a refused one too: a visual run marks nothing broken), the frame follows, and
    /// `do` prints only the frame's path; a note is owed before the next `do`; looks and zooms are frames, three per turn.
    /// The cap of the inputs cuts a batch and ends the run, and so does the application closing.
    #[test]
    fn a_visual_do_sends_every_input_and_prints_only_the_frame() {
        let mut f = visual_fixture();
        let batch = inputs(&[
            json!({"input": "click", "y": 50, "x": 5}),
            json!({"input": "click", "x": 100, "y": 50}),
            json!({"input": "key", "chord": "ctrl+z"}),
        ]);
        assert_eq!(
            do_inputs(&f.run, &mut f.backend, &batch).unwrap(),
            "frame frames/t0001.png\n"
        );
        assert!(
            do_inputs(&f.run, &mut f.backend, &batch)
                .unwrap()
                .starts_with("harness: note required")
        );
        note(&f.run, "patience 5 flow 5 fine").unwrap();
        assert_eq!(
            do_inputs(&f.run, &mut f.backend, &batch).unwrap(),
            "frame frames/t0002.png\n"
        );
        let turn = f.run.turns().unwrap().remove(0);
        assert_eq!(
            (turn.frame.as_deref(), turn.steps),
            (Some("t0001.png"), Some([1, 4]))
        );
        assert!(turn.first_not_done.is_none());
        let counts = f.run.load().unwrap().counts;
        assert_eq!(
            (counts.turns, counts.steps, counts.refused, counts.broken),
            (2, 6, 2, 0)
        );
        assert_eq!(
            look(&f.run, &mut f.backend, None).unwrap(),
            "frames/t0002-l1.png\n"
        );
        let zoom = look(&f.run, &mut f.backend, Some([0, 0, 100, 100])).unwrap();
        assert_eq!(zoom, "frames/t0002-z2.png\n");
        let transcript = f.run.transcript().unwrap();
        let painted: Vec<Value> = transcript
            .iter()
            .map(|line| serde_json::from_str::<Value>(line).unwrap()["frame"].clone())
            .filter(|frame| !frame.is_null())
            .collect();
        let named = ["t0001.png", "t0002.png", "t0002-l1.png", "t0002-z2.png"];
        assert_eq!(painted, named, "the transcript holds every frame's answer");
        // The script holds the lines as sent, their members in order.
        let script = std::fs::read_to_string(f.run.path("steps.uiscript")).unwrap();
        for line in [
            "{\"input\":\"click\",\"x\":5,\"y\":50}",
            "{\"frame\":\"t0002.png\"}",
            "{\"frame\":\"t0002-z2.png\",\"settle\":false,\"zoom\":[0,0,100,100]}",
        ] {
            assert!(script.lines().any(|l| l == line), "{line}\n{script}");
        }
        look(&f.run, &mut f.backend, None).unwrap();
        assert!(
            look(&f.run, &mut f.backend, None)
                .unwrap()
                .starts_with("harness: look cap")
        );
        // A text view is refused and counted; it opens no turn that wants a note.
        assert_eq!(refuse(&f.run, NO_TEXT_VIEW).unwrap(), format!("{NO_TEXT_VIEW}\n"));
        assert_eq!(f.run.load().unwrap().counts.refusals, 2);
        assert_eq!(derive_state(&f.run.turns().unwrap()).pending_note, Some(2));

        let mut capped = visual_fixture();
        capped.run.update(|j| j.caps.steps = 2).unwrap();
        do_inputs(&capped.run, &mut capped.backend, &batch).unwrap();
        let rj = capped.run.load().unwrap();
        assert_eq!((rj.counts.steps, rj.end.as_deref()), (2, Some("cap")));

        let mut closed = visual_fixture();
        let quit = inputs(&[
            json!({"input": "key", "chord": "alt+f4"}),
            json!({"input": "wait", "ms": 100}),
        ]);
        assert_eq!(
            do_inputs(&closed.run, &mut closed.backend, &quit).unwrap(),
            format!("{APP_CLOSED}\n")
        );
        let rj = closed.run.load().unwrap();
        assert_eq!((rj.counts.steps, rj.end.as_deref()), (1, Some("app-closed")));
        assert_eq!(closed.run.turns().unwrap()[0].frame, None);
        assert_eq!(
            do_inputs(&closed.run, &mut closed.backend, &quit).unwrap(),
            "harness: the run has ended (app-closed)\n"
        );
    }

    /// A batch is 1 to 12 inputs that wait at most ten seconds together and lie in the run's own frame; an action is no
    /// input. A row is a batch, whether it is let through at 1920 × 1080 points, whether at 2560 × 1440, and what the
    /// refusal says.
    #[test]
    fn a_visual_batch_is_checked_against_the_runs_frame() {
        let large = Geometry::parse(Some("2560x1440"), Some("1")).unwrap();
        let click = |x: i64, y: i64| format!("{{\"input\":\"click\",\"x\":{x},\"y\":{y}}}\n");
        let keys = |chords: &[&str]| {
            let line = |c: &&str| format!("{{\"input\":\"key\",\"chord\":\"{c}\"}}\n");
            chords.iter().map(line).collect::<String>()
        };
        let wait = "{\"input\":\"wait\",\"ms\":5000}\n";
        #[rustfmt::skip]
        let rows = [
            ("twelve inputs", click(10, 10).repeat(12), true, true, ""),
            ("thirteen", click(10, 10).repeat(13), false, false, "a batch has 1 to 12 inputs"),
            ("none", String::new(), false, false, "a batch has 1 to 12 inputs"),
            ("ten seconds", wait.repeat(2), true, true, ""),
            ("more", wait.repeat(3), false, false, "a batch waits at most 10000 ms"),
            ("keys", keys(&["ctrl++", "shift+tab", "alt", "F2", "arrowdown", "ctrl+shift+e"]), true, true, ""),
            ("no such key", keys(&["ctrl+nokey"]), false, false, "line 1: unknown key `nokey`"),
            ("no such modifier", keys(&["ctrl+s", "hyper+s"]), false, false, "line 2: unknown modifier `hyper`"),
            ("no such input", "{\"input\":\"fly\"}".to_owned(), false, false, "unknown input `fly`"),
            ("an action", "{\"action\":\"file.save\",\"params\":{}}".to_owned(), false, false, NO_ACTIONS),
            ("the last pixel", click(1919, 1107), true, true, ""),
            ("a column further", click(1920, 0), false, true, "`x` is outside the frame (0 to 1919)"),
            ("a row further", click(0, 1108), false, true, "`y` is outside the frame (0 to 1107)"),
            ("outside both", click(2560, 0), false, false, "`x` is outside the frame"),
        ];
        for (case, batch, fits, fits_large, refusal) in rows {
            for (g, fits) in [(Geometry::DEFAULT, fits), (large, fits_large)] {
                let read = parse_inputs_in(&batch, g);
                assert_eq!(read.is_ok(), fits, "{case} at {:?}: {read:?}", g.window);
                if let Err(said) = read {
                    assert!(said.contains(refusal), "{case} at {:?}: {said}", g.window);
                }
            }
        }
        // The members of each input: in their bounds, just outside, and what the refusal says.
        #[rustfmt::skip]
        let rows = [
            (json!({"input": "click", "x": 1, "y": 1, "button": "middle"}), json!({"input": "click", "x": 1, "y": 1, "button": "fourth"}), "`button` is left, right or middle"),
            (json!({"input": "right_click", "x": 1, "y": 1, "mods": "ctrl+shift"}), json!({"input": "right_click", "x": 1, "y": 1, "mods": "hyper"}), "unknown modifier `hyper`"),
            (json!({"input": "hover", "x": 1, "y": 1}), json!({"input": "hover", "x": 1.5, "y": 1}), "`x` is an integer frame pixel"),
            (json!({"input": "drag", "x": 1, "y": 1, "to_x": 2, "to_y": 2}), json!({"input": "drag", "x": 1, "y": 1}), "`to_x`"),
            (json!({"input": "scroll", "x": 1, "y": 1, "dy": -20}), json!({"input": "scroll", "x": 1, "y": 1, "dy": 21}), "`dy` is a whole number of lines from -20 to 20"),
            (json!({"input": "scroll", "x": 1, "y": 1, "dx": 1}), json!({"input": "scroll", "x": 1, "y": 1}), "a scroll needs `dx` or `dy`"),
            (json!({"input": "type", "text": "a".repeat(200)}), json!({"input": "type", "text": "a".repeat(201)}), "`text` is 1 to 200 characters"),
            (json!({"input": "type", "text": "é"}), json!({"input": "type", "text": "a\tb"}), "without control characters"),
            (json!({"input": "key", "chord": "ctrl+s", "repeat": 20}), json!({"input": "key", "chord": "ctrl+s", "repeat": 21}), "`repeat` is 1 to 20"),
            (json!({"input": "wait", "ms": 100}), json!({"input": "wait", "ms": 99}), "`ms` is 100 to 5000"),
            (json!({"input": "wait", "ms": 5000}), json!({"input": "wait", "ms": 5001}), "`ms` is 100 to 5000"),
            (json!({"input": "wait", "ms": 200}), json!({"input": "wait", "ms": 200, "x": 1}), "unknown member `x` of `wait`"),

        ];
        for (good, bad, refusal) in rows {
            assert!(parse_inputs_in(&good.to_string(), large).is_ok(), "{good}");
            let said = parse_inputs_in(&bad.to_string(), large).unwrap_err();
            assert!(said.contains(refusal), "{bad}: {said}");
            let mut foreign = good.clone();
            foreign["z"] = json!(2);
            let said = parse_inputs_in(&foreign.to_string(), large).unwrap_err();
            assert!(said.contains("unknown member `z`"), "{foreign}: {said}");
        }
        let words = |line: &str| line.split(' ').map(str::to_owned).collect::<Vec<_>>();
        let zoom = |line: &str, g| parse_zoom_in(&words(line), g).is_ok();
        assert!(zoom("1152 0 768 497", Geometry::DEFAULT) && !zoom("0 0 769 10", large));
        assert!(zoom("0 0 768 497", Geometry::DEFAULT) && !zoom("1153 0 768 497", Geometry::DEFAULT));
        assert!(!zoom("1600 900 768 497", Geometry::DEFAULT) && zoom("1600 900 768 497", large));
        assert!(!zoom("1 2 3", large), "a zoom has four numbers");
        // The `key=value` form types the integer members and leaves a text a text.
        let read = |name: &str, line: &str| parse_input_args_in(name, &words(line), large).map(Value::Object);
        assert_eq!(
            read("click", "x=2500 y=96"),
            Ok(json!({"input": "click", "x": 2500, "y": 96}))
        );
        assert_eq!(
            read("type", "text=12"),
            Ok(json!({"input": "type", "text": "12"}))
        );
        assert!(read("click", "x=2560 y=0").is_err_and(|e| e.contains("outside the frame")));
        assert_eq!(read("file.save", "x=1"), Err(NO_ACTIONS.to_owned()));
        // The window and the scale of `start`.
        for (window, ppp, refusal) in [
            (Some("1920"), None, "--window needs <width>x<height>"),
            (Some("800x600"), None, "--window must be from 1024x640"),
            (None, Some("0.5"), "--ppp needs a number from 1 to 3"),
            (Some("3840x2160"), Some("2"), "a frame larger than 3840 × 2400"),
        ] {
            let said = Geometry::parse(window, ppp).unwrap_err();
            assert!(said.contains(refusal), "{window:?} at {ppp:?}: {said}");
        }
        assert_eq!(Geometry::parse(None, None), Ok(Geometry::DEFAULT));
        for (ppp, frame) in [("1.5", (2880, 1662)), ("2", (3840, 2216))] {
            let sharp = Geometry::parse(None, Some(ppp)).unwrap();
            assert_eq!((sharp.frame_width(), sharp.frame_height()), frame, "{ppp}");
        }
    }
}
