// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The shell-areas rule of `cargo xtask rules` (ADR-0035 amendment 5, decision 9): an area of the shell reaches the
//! shell through its lens alone, nothing else reaches the area past its face, and only `shell.rs` holds the methods
//! of `ShellModel`. Driven by the `[shell_areas]` section of `ci/dep-rules.toml`, which names the crate and the
//! whole's files.
//!
//! An area is a folder `shell/<area>/` of the crate that holds `state.rs`, with its module file `shell/<area>.rs`.
//! The whole's files are the section's `whole`; the frame's are the crate's other files. The rule reads names as they
//! are written, outside comments, strings and test code (`#[cfg(test)]` items and the files a `#[cfg(test)] mod`
//! declares). It fails when:
//!
//! 1. a file of an area names `ShellModel`, or holds an `impl` of `Frame`, of `Whole` or of every lens
//!    (`impl<S> Area<S>`);
//! 2. a file of an area names another area's module or item by a path from `crate`, `super` or `self`;
//! 3. a file that is neither the area's nor the whole's names it so, or a file but the area's and `shell/whole.rs`
//!    reads its field of `areas` (`.areas.<area>`, or `<area>` in an `Areas { … }`);
//! 4. a function of an area's face carries `#[cfg(debug_assertions)]` and the area's function of its name does not, or
//!    the other way round: without the mark the forward of a test hook calls itself in a release build, which no check
//!    compiles;
//! 7. one method name is defined on two of `Frame`, `Whole`, `ShellModel` and `Area<…>`, by an inherent `impl` at any
//!    depth or by an `impl` of a trait of the crate, whose every method counts, but where one is a forward of the
//!    other in `shell/whole.rs` or a face: through `Deref` the nearer would hide the other with no error;
//! 8. a file names `run_handler` after `.` or `::` (a call of, or a path to, `Whole::run_handler`) outside the
//!    definition of the `run_handler!` macro, a `use` of it and the macro called by its path;
//! 9. a file but `shell.rs` and `shell/whole.rs` (which holds its `Deref`) holds an `impl` of `ShellModel`, inherent
//!    or of a trait, at any depth.
//!
//! The numbers are the decision's. **Not seen, and a reviewer's:** a name that a `use … as …`, a `type`, a glob or a
//! re-export gives an item, a blanket `impl`, and what a macro builds.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::raw_read::{Parsed, exempt_mask, skip_angle, test_modules};

/// What each finding cites.
const REFERENCE: &str = "ADR-0035 amendment 5, decision 9";

/// The `[shell_areas]` section of `ci/dep-rules.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    /// The source tree of the crate that holds the shell (workspace-relative, without a trailing slash).
    pub src: String,
    /// The whole's files below `src`; a name that ends in `/` is a folder.
    pub whole: Vec<String>,
}

/// One non-test file of the crate.
struct Source {
    /// The repository path.
    path: String,
    /// The path below the crate's `src/`.
    rel: String,
    /// The module the file is, below `crate`.
    module: Vec<String>,
    p: Parsed,
    test: Vec<bool>,
}

/// An `impl` block.
struct Impl {
    /// The path of its self type, without generics.
    ty: Vec<String>,
    /// The name of the trait of a trait `impl`.
    of_trait: Option<String>,
    /// Whether it has generics of its own (`impl<S> …`).
    generic: bool,
    open: usize,
    close: usize,
}

/// The crate as the rule reads it.
struct Crate {
    files: Vec<Source>,
    areas: BTreeSet<String>,
    whole: Vec<String>,
    /// The traits the crate defines, each with its functions.
    traits: BTreeMap<String, BTreeSet<String>>,
}

fn is_path_sep(p: &Parsed, i: usize) -> bool {
    p.is_p(i, ':') && p.is_p(i + 1, ':')
}

fn module_of(rel: &str) -> Vec<String> {
    let stem = rel.strip_suffix(".rs").unwrap_or(rel);
    let mut segs: Vec<String> = stem.split('/').map(str::to_owned).collect();
    if matches!(segs.last().map(String::as_str), Some("lib" | "main" | "mod")) {
        segs.pop();
    }
    segs
}

/// Whether token `k` stands where an item may start: an `impl` there is an item, not `-> impl Trait`.
fn item_position(p: &Parsed, k: usize) -> bool {
    k == 0
        || p.is_p(k - 1, '{')
        || p.is_p(k - 1, '}')
        || p.is_p(k - 1, ';')
        || p.is_p(k - 1, ']')
        || p.is_ident(k - 1, "unsafe")
}

/// The path at token `k`, and the token after it.
fn path_at(p: &Parsed, mut k: usize) -> (Vec<String>, usize) {
    let mut path = Vec::new();
    while let Some(seg) = p.ident(k) {
        path.push(seg.to_owned());
        k += 1;
        if !(is_path_sep(p, k) && p.ident(k + 2).is_some()) {
            break;
        }
        k += 2;
    }
    (path, k)
}

/// The paths a `use` tree in tokens `i..hi` names below `prefix`, each with its token; a glob gives its module.
fn tree(p: &Parsed, i: usize, hi: usize, prefix: &[String], out: &mut Vec<(usize, Vec<String>)>) {
    let (path, end) = path_at(p, i);
    let path = [prefix, &path].concat();
    let open = if is_path_sep(p, end) { end + 2 } else { end };
    let Some(close) = p.pair.get(open).copied().flatten().filter(|_| p.is_p(open, '{')) else {
        out.push((i, path));
        return;
    };
    let mut from = open + 1;
    while from < close.min(hi) {
        let mut to = from;
        while to < close && !p.is_p(to, ',') {
            to = p.pair[to].filter(|_| p.is_p(to, '{')).unwrap_or(to) + 1;
        }
        if to > from {
            tree(p, from, to, &path, out);
        }
        from = to + 1;
    }
}

/// The absolute path (below `crate`) that `segs` writes in `module`: `crate::`, `super::` and `self::` alone.
fn absolute(module: &[String], segs: &[String]) -> Option<Vec<String>> {
    let supers = segs
        .iter()
        .skip(usize::from(segs.first()? == "self"))
        .take_while(|s| *s == "super")
        .count();
    let (mut base, rest) = match segs[0].as_str() {
        "crate" => (Vec::new(), &segs[1..]),
        "self" => (module.to_vec(), &segs[1 + supers..]),
        "super" => (module.to_vec(), &segs[supers..]),
        _ => return None,
    };
    base.truncate(base.len().checked_sub(supers)?);
    base.extend_from_slice(rest);
    Some(base)
}

/// The `impl` blocks of a file at any depth, test code left out, each with its keyword's token.
fn impls(f: &Source) -> Vec<(usize, Impl)> {
    let p = &f.p;
    let n = p.toks.len();
    let mut out = Vec::new();
    for k in (0..n).filter(|&k| !f.test[k] && p.is_ident(k, "impl") && item_position(p, k)) {
        let generic = p.is_p(k + 1, '<');
        let lo = if generic { skip_angle(p, k + 1) } else { k + 1 };
        let Some(open) = (lo..n).find(|&m| p.is_p(m, '{') || p.is_p(m, ';')) else {
            continue;
        };
        let Some(close) = p.pair[open].filter(|_| p.is_p(open, '{')) else {
            continue;
        };
        // The `for` of a trait's `impl` and the last name before it, outside every `<…>`.
        let (mut depth, mut name, mut of_trait, mut ty) = (0usize, None, None, lo);
        for m in lo..open {
            if p.is_p(m, '<') {
                depth += 1;
            } else if p.is_p(m, '>') && !p.is_p(m - 1, '-') {
                depth = depth.saturating_sub(1);
            } else if depth == 0 && p.is_ident(m, "for") {
                (of_trait, ty) = (name.take(), m + 1);
                break;
            } else if depth == 0 && p.is_ident(m, "where") {
                break;
            } else if depth == 0
                && let Some(s) = p.ident(m)
            {
                name = Some(s.to_owned());
            }
        }
        out.push((
            k,
            Impl {
                ty: path_at(p, ty).0,
                of_trait,
                generic,
                open,
                close,
            },
        ));
    }
    out
}

/// The functions declared directly in the body `open..close`, each as (its `fn` token, its name).
fn functions_in(f: &Source, open: usize, close: usize) -> Vec<(usize, String)> {
    let p = &f.p;
    let mut out = Vec::new();
    let mut k = open + 1;
    while k < close {
        if p.is_ident(k, "fn")
            && !f.test[k]
            && let Some(name) = p.ident(k + 1)
        {
            out.push((k, name.to_owned()));
        }
        k = p.pair[k].filter(|_| p.is_p(k, '{')).unwrap_or(k) + 1;
    }
    out
}

/// Whether the function whose `fn` is token `fk` carries `#[cfg(debug_assertions)]`: a debug build's alone.
fn debug_only(p: &Parsed, fk: usize) -> bool {
    let start = (0..fk)
        .rev()
        .find(|&m| p.is_p(m, '{') || p.is_p(m, '}') || p.is_p(m, ';'))
        .map_or(0, |m| m + 1);
    (start..fk).any(|m| p.is_ident(m, "cfg") && p.is_p(m + 1, '(') && p.is_ident(m + 2, "debug_assertions"))
}

/// Whether the body of the function `name` whose `fn` is token `fk` is one call of the same name on `ShellModel` or
/// through a lens: a forward.
fn is_forward(p: &Parsed, fk: usize, name: &str) -> bool {
    let Some(open) = (fk..p.toks.len()).find(|&m| p.is_p(m, '{')) else {
        return false;
    };
    let Some(close) = p.pair[open] else {
        return false;
    };
    let Some(call) = (open + 1..close)
        .find(|&m| p.is_ident(m, name) && p.is_p(m + 1, '(') && p.pair[m + 1] == Some(close - 1))
    else {
        return false;
    };
    let before = open + 1..call;
    !before.clone().any(|m| p.is_p(m, ';'))
        && before
            .filter_map(|m| p.ident(m))
            .any(|s| matches!(s, "ShellModel" | "shell" | "lens" | "lens_mut"))
}

impl Crate {
    fn new(files: &[(String, Vec<u8>)], policy: &Policy) -> Self {
        let rs: Vec<(String, String)> = files
            .iter()
            .filter(|(path, _)| path.ends_with(".rs"))
            .map(|(path, bytes)| (path.clone(), String::from_utf8_lossy(bytes).into_owned()))
            .collect();
        let modules = test_modules(&rs);
        let prefix = format!("{}/", policy.src);
        let mut krate = Self {
            files: Vec::new(),
            areas: BTreeSet::new(),
            whole: policy.whole.clone(),
            traits: BTreeMap::new(),
        };
        for (path, body) in &rs {
            let Some(rel) = path.strip_prefix(&prefix) else {
                continue;
            };
            if let Some(area) = rel
                .strip_prefix("shell/")
                .and_then(|r| r.strip_suffix("/state.rs"))
                && !area.contains('/')
            {
                krate.areas.insert(area.to_owned());
            }
            if modules.contains(path) {
                continue;
            }
            let p = Parsed::new(body);
            let test = exempt_mask(&p);
            let f = Source {
                path: path.clone(),
                rel: rel.to_owned(),
                module: module_of(rel),
                p,
                test,
            };
            let p = &f.p;
            for k in 0..p.toks.len() {
                if !f.test[k]
                    && p.is_ident(k, "trait")
                    && let Some(name) = p.ident(k + 1)
                    && let Some(open) = (k..p.toks.len()).find(|&m| p.is_p(m, '{') || p.is_p(m, ';'))
                    && p.is_p(open, '{')
                    && let Some(close) = p.pair[open]
                {
                    let fns = functions_in(&f, open, close).into_iter().map(|(_, name)| name);
                    krate.traits.entry(name.to_owned()).or_default().extend(fns);
                }
            }
            krate.files.push(f);
        }
        krate
    }

    fn is_whole(&self, rel: &str) -> bool {
        self.whole.iter().any(|w| {
            if w.ends_with('/') {
                rel.starts_with(w.as_str())
            } else {
                rel == w
            }
        })
    }

    /// The area a file belongs to.
    fn owner(&self, rel: &str) -> Option<&str> {
        let first = rel.strip_prefix("shell/")?.split('/').next()?;
        let area = first.strip_suffix(".rs").unwrap_or(first);
        let own = rel == format!("shell/{area}.rs") || rel.starts_with(&format!("shell/{area}/"));
        self.areas.get(area).filter(|_| own).map(String::as_str)
    }

    /// The places where file `f` writes a path to an area's module or item, each with the area and the path.
    fn named_areas(&self, f: &Source) -> Vec<(usize, String, String)> {
        let p = &f.p;
        let mut paths = Vec::new();
        let mut k = 0;
        while k < p.toks.len() {
            if !f.test[k]
                && p.is_ident(k, "use")
                && let Some(end) = (k..p.toks.len()).find(|&m| p.is_p(m, ';'))
            {
                tree(p, k + 1, end, &[], &mut paths);
                k = end;
            } else if !f.test[k] && matches!(p.ident(k), Some("crate" | "super" | "self")) {
                let (path, end) = path_at(p, k);
                paths.push((k, path));
                k = end;
            } else {
                k += 1;
            }
        }
        paths
            .into_iter()
            .filter_map(|(tok, path)| {
                let abs = absolute(&f.module, &path)?;
                let area = self.areas.get(abs.get(1)?).filter(|_| abs[0] == "shell")?;
                Some((tok, area.clone(), path.join("::")))
            })
            .collect()
    }

    /// The places where file `f` reads an area's field of `areas`: `areas.<area>`, or `<area>` in `Areas { … }`.
    fn area_fields(&self, f: &Source) -> Vec<(usize, String)> {
        let p = &f.p;
        let mut out = Vec::new();
        for k in 0..p.toks.len() {
            if f.test[k] {
                continue;
            }
            if p.is_ident(k, "areas")
                && p.is_p(k + 1, '.')
                && let Some(a) = p.ident(k + 2)
                && self.areas.contains(a)
            {
                out.push((k, a.to_owned()));
            }
            if p.is_ident(k, "Areas")
                && p.is_p(k + 1, '{')
                && let Some(close) = p.pair[k + 1]
            {
                for m in k + 2..close {
                    if let Some(a) = p.ident(m)
                        && self.areas.contains(a)
                        && (p.is_p(m - 1, '{') || p.is_p(m - 1, ','))
                    {
                        out.push((m, a.to_owned()));
                    }
                }
            }
        }
        out
    }
}

/// The level an `impl`'s self type is, if it is one of the four: named alone (`Whole`) or by a path into the shell
/// (`super::ShellModel`, `crate::shell::whole::Whole`). `Area<…>` is a lens, `impl<S> Area<S>` every area's.
fn level(f: &Source, imp: &Impl) -> Option<&'static str> {
    let into_shell =
        || absolute(&f.module, &imp.ty).is_some_and(|abs| abs.first().is_some_and(|s| s == "shell"));
    let name = match imp.ty.as_slice() {
        [name] => name,
        [.., name] if into_shell() => name,
        _ => return None,
    };
    match name.as_str() {
        "Frame" => Some("Frame"),
        "Whole" => Some("Whole"),
        "ShellModel" => Some("ShellModel"),
        "Area" => Some("an area's lens"),
        _ => None,
    }
}

/// A finding.
fn finding(f: &Source, tok: usize, item: u8, what: &str) -> String {
    format!("{}:{}: {what} ({REFERENCE}, item {item})", f.path, f.p.line(tok))
}

/// The violations of the rule: `files` are every file of the repository (path and bytes), `policy` the
/// `[shell_areas]` section.
pub(crate) fn check(files: &[(String, Vec<u8>)], policy: &Policy) -> Vec<String> {
    let krate = Crate::new(files, policy);
    let mut out = Vec::new();
    let mut kinds: BTreeMap<String, Vec<(&Source, usize, &'static str, bool)>> = BTreeMap::new();
    // Each function of an area's lens and of a face, by area and name, and whether it is a debug build's alone.
    let mut lens: BTreeMap<(String, String), bool> = BTreeMap::new();
    let mut faces: Vec<(&Source, usize, (String, String), bool)> = Vec::new();
    for f in &krate.files {
        let p = &f.p;
        let owner = krate.owner(&f.rel);
        let face = f
            .rel
            .strip_prefix("shell/whole/")
            .and_then(|r| r.strip_suffix(".rs"));
        // Item 1: an area's file names no shell.
        if let Some(area) = owner {
            for k in (0..p.toks.len()).filter(|&k| !f.test[k] && p.is_ident(k, "ShellModel")) {
                out.push(finding(
                    f,
                    k,
                    1,
                    &format!("{area}'s file names `ShellModel`: reach the shell through the lens (`self`, a `Whole`)"),
                ));
            }
        }
        // Items 2 and 3: another area's file, or a frame file, names an area or reads its field of `areas`.
        for (tok, a, path) in krate.named_areas(f) {
            match owner {
                Some(area) if area != a => out.push(finding(
                    f,
                    tok,
                    2,
                    &format!(
                        "{area}'s file names {a}'s module or item (`{path}`): reach {a} through its face on `Whole`, or \
                         take a model-free item down into the frame (decision 6, test 5)"
                    ),
                )),
                None if !krate.is_whole(&f.rel) => out.push(finding(
                    f,
                    tok,
                    3,
                    &format!(
                        "a file that is neither {a}'s nor the whole's names {a}'s module or item (`{path}`): call it \
                         through {a}'s face on `Whole` (shell/whole/{a}.rs), or take a model-free item down into the \
                         frame (decision 6, test 5)"
                    ),
                )),
                _ => {}
            }
        }
        if f.rel != "shell/whole.rs" {
            for (tok, a) in krate.area_fields(f) {
                if owner != Some(a.as_str()) {
                    out.push(finding(
                        f,
                        tok,
                        3,
                        &format!(
                            "reads {a}'s field of `areas`, which {a} alone reads: call {a}'s face on `Whole`"
                        ),
                    ));
                }
            }
        }
        for (k, imp) in impls(f) {
            let Some(level) = level(f, &imp) else { continue };
            // Item 1: an area's `impl` is on its own lens.
            if let Some(area) = owner
                && (matches!(level, "Frame" | "Whole") || imp.generic)
            {
                out.push(finding(
                    f,
                    k,
                    1,
                    &format!(
                        "`impl {}` in {area}'s file: put the function on the lens (`impl Area<State>`), or the `impl` \
                         in the frame or the whole",
                        imp.ty.join("::")
                    ),
                ));
            }
            // Item 9: no file but `shell.rs` and `shell/whole.rs` (its `Deref`) holds an `impl ShellModel`.
            if level == "ShellModel" && f.rel != "shell.rs" && f.rel != "shell/whole.rs" {
                out.push(finding(
                    f,
                    k,
                    9,
                    "`impl ShellModel` outside shell.rs: make its methods the whole's (`impl Whole`) or the frame's \
                     (`impl Frame`) where they stand; what needs the shell itself stands in shell.rs",
                ));
            }
            // Item 7: the methods of the four levels.
            if let Some(name) = &imp.of_trait {
                for name in krate.traits.get(name).into_iter().flatten() {
                    kinds.entry(name.clone()).or_default().push((f, k, level, false));
                }
                continue;
            }
            let forwards_here =
                level == "Whole" && (f.rel == "shell/whole.rs" || f.rel.starts_with("shell/whole/"));
            for (fk, name) in functions_in(f, imp.open, imp.close) {
                if let Some(area) = owner {
                    let marked = lens.entry((area.to_owned(), name.clone())).or_insert(true);
                    *marked &= debug_only(p, fk);
                } else if let Some(area) = face {
                    faces.push((f, fk, (area.to_owned(), name.clone()), debug_only(p, fk)));
                }
                let forward = forwards_here && is_forward(p, fk, &name);
                kinds.entry(name).or_default().push((f, fk, level, forward));
            }
        }
        // Item 8: `run_handler` after `.` or `::` outside the `run_handler!` macro's definition.
        let mut in_macro = vec![false; p.toks.len()];
        let mut in_use = in_macro.clone();
        for k in 0..p.toks.len() {
            if p.is_ident(k, "use")
                && let Some(end) = (k..p.toks.len()).find(|&m| p.is_p(m, ';'))
            {
                in_use[k..=end].fill(true);
            }
            if p.is_ident(k, "macro_rules")
                && p.is_p(k + 1, '!')
                && p.is_ident(k + 2, "run_handler")
                && let Some(close) = p.pair.get(k + 3).copied().flatten()
            {
                in_macro[k..=close].fill(true);
            }
        }
        for (k, inside) in in_macro.iter().enumerate().skip(1) {
            // A `use` of the macro names its path, as does the macro called by it; a method cannot be either.
            if !f.test[k]
                && !inside
                && !in_use[k]
                && !p.is_p(k + 1, '!')
                && p.is_ident(k, "run_handler")
                && (p.is_p(k - 1, '.') || (k >= 2 && is_path_sep(p, k - 2)))
            {
                out.push(finding(
                    f,
                    k,
                    8,
                    "reaches `Whole::run_handler` itself: write `run_handler!(self, \"<action id>\", &params)`, which \
                     checks the id against the table",
                ));
            }
        }
    }
    // Item 4: a face's forward is a debug build's exactly when its function is.
    for (f, fk, key, marked) in faces {
        if lens.get(&key).is_some_and(|own| *own != marked) {
            let (area, name) = key;
            let (with, without) = if marked {
                ("face", "lens")
            } else {
                ("lens", "face")
            };
            out.push(finding(
                f,
                fk,
                4,
                &format!(
                    "`{name}` carries `#[cfg(debug_assertions)]` on {area}'s {with} and not on its {without}: a forward \
                     carries the mark exactly when its function does, or it calls itself in a release build"
                ),
            ));
        }
    }
    for (name, defs) in &kinds {
        let levels: BTreeSet<&str> = defs.iter().filter(|d| !d.3).map(|d| d.2).collect();
        if levels.len() >= 2 {
            let (f, fk, _, _) = defs.iter().find(|d| !d.3).copied().unwrap_or(defs[0]);
            let on: Vec<&str> = levels.into_iter().collect();
            out.push(finding(
                f,
                fk,
                7,
                &format!(
                    "`{name}` is defined on {}: through `Deref` the nearer hides the other with no error; rename one, \
                     or make one a forward in shell/whole.rs or a face",
                    on.join(" and ")
                ),
            ));
        }
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small crate: the shell, the frame, two areas and plc's face.
    fn base() -> Vec<(&'static str, &'static str)> {
        vec![
            (
                "shell.rs",
                "mod frame; mod whole; mod getters; mod plc; mod outputs; pub struct ShellModel; pub struct Outcome;
                 use frame::Frame; use whole::Whole;
                 pub use outputs::print::PrintJob;
                 impl ShellModel { pub fn dispatch(&mut self) {} }",
            ),
            (
                "shell/frame.rs",
                "pub struct Frame; impl Frame { pub fn mode(&self) -> u8 { 0 } pub fn is_writable(&self) -> bool { true } }",
            ),
            (
                "shell/whole.rs",
                "use std::ops::Deref; pub struct Whole { shell: ShellModel } pub(crate) struct Area<S>(S);
                 impl Whole { pub fn dispatch(&mut self) { self.shell.dispatch() } }
                 impl<S> Area<S> { pub fn state(&self) -> &S { &self.0 } }
                 impl Deref for Whole { type Target = Frame; fn deref(&self) -> &Frame { todo!() } }
                 fn reset(s: &mut ShellModel) { s.areas.plc = Default::default(); }
                 macro_rules! run_handler { ($w:expr) => { $w.run_handler() } }",
            ),
            (
                "shell/whole/plc.rs",
                "use super::Whole; use crate::shell::plc;
                 impl Whole {
                     pub fn station_tab(&self, at: u8) -> u8 { self.lens::<plc::State>().station_tab(at) }
                     pub(in crate::shell) fn drop_gone(&mut self) { self.lens_mut::<plc::State>().drop_gone() }
                 }",
            ),
            (
                "shell/getters.rs",
                "use super::*; impl Frame { pub fn page(&self) -> u8 { 1 } } fn x(w: &Whole) -> Outcome { todo!() }",
            ),
            ("shell/plc.rs", "pub mod station; mod state; pub(crate) use state::State;"),
            ("shell/plc/state.rs", "#[derive(Default)] pub(crate) struct State { cache: u8 }"),
            (
                "shell/plc/station.rs",
                "use super::State; use crate::shell::whole::Area; use crate::shell::Outcome;
                 pub struct StationPart; impl StationPart { pub fn words(&self) -> u8 { 2 } }
                 impl std::fmt::Debug for StationPart { fn fmt(&self) {} }
                 impl Area<State> {
                     pub fn station_tab(&self, at: u8) -> u8 { at }
                     pub(in crate::shell) fn drop_gone(&mut self) {}
                 }
                 pub fn rack_text() -> u8 { 3 }
                 #[cfg(test)] mod tests { use crate::shell::outputs::State; impl crate::shell::ShellModel {} }",
            ),
            ("shell/outputs.rs", "pub mod print; mod state; pub(crate) use state::State;"),
            ("shell/outputs/state.rs", "pub(crate) struct State;"),
            ("shell/outputs/print.rs", "pub struct PrintJob; pub fn draw_valves_params() {}"),
        ]
    }

    fn run_with(changes: &[(&str, &str)]) -> Vec<String> {
        let mut files: BTreeMap<String, String> = base()
            .into_iter()
            .map(|(rel, text)| (rel.to_owned(), text.to_owned()))
            .collect();
        for (rel, text) in changes {
            files.insert((*rel).to_owned(), (*text).to_owned());
        }
        let files: Vec<(String, Vec<u8>)> = files
            .into_iter()
            .map(|(rel, text)| (format!("crates/vm/src/{rel}"), text.into_bytes()))
            .collect();
        let policy = Policy {
            src: "crates/vm/src".to_owned(),
            whole: vec![
                "shell.rs".to_owned(),
                "shell/whole.rs".to_owned(),
                "shell/whole/".to_owned(),
                "command_bar.rs".to_owned(),
                "describe/".to_owned(),
            ],
        };
        check(&files, &policy)
    }

    /// The small crate as built passes: its areas, plc's face, the frame and the whole.
    #[test]
    fn the_small_crate_as_built_passes() {
        assert_eq!(run_with(&[]), Vec::<String>::new());
    }

    /// A forward of a debug build's function carries the same mark, and passes with it. Without the mark a release
    /// build has no `drop_gone` in the area and the forward calls itself; with a mark its function does not have, a
    /// release build loses a function the area offers.
    #[test]
    fn a_forward_of_a_debug_builds_function_carries_its_mark() {
        let station = "use super::State; use crate::shell::whole::Area;
             impl Area<State> {
                 pub fn station_tab(&self, at: u8) -> u8 { at }
                 #[cfg(debug_assertions)] pub(in crate::shell) fn drop_gone(&mut self) {}
             }";
        let face = "use super::Whole; use crate::shell::plc;
             impl Whole {
                 pub fn station_tab(&self, at: u8) -> u8 { self.lens::<plc::State>().station_tab(at) }
                 #[cfg(debug_assertions)]
                 pub(in crate::shell) fn drop_gone(&mut self) { self.lens_mut::<plc::State>().drop_gone() }
             }";
        let (station, face) = (("shell/plc/station.rs", station), ("shell/whole/plc.rs", face));
        assert_eq!(run_with(&[station, face]), Vec::<String>::new());
        for (what, change) in [("a mark its function lacks", face), ("no mark", station)] {
            let found = run_with(&[change]);
            assert!(
                found.len() == 1 && found[0].contains("`drop_gone`") && found[0].ends_with("item 4)"),
                "{what}: {found:#?}"
            );
        }
    }

    /// What a plain break of each item looks like, and the item it fails.
    #[test]
    fn each_plain_break_fails_for_its_own_item() {
        let cases: [(&str, &str, &str, u8); 18] = [
            (
                "an area's file names the shell model",
                "shell/plc/station/hub.rs",
                "fn x(s: &crate::shell::ShellModel) {}",
                1,
            ),
            (
                "an impl inside a const in plc",
                "shell/plc/station/hub.rs",
                "const _: () = { impl crate::shell::whole::Whole { fn reach(&self) {} } };",
                1,
            ),
            (
                "an impl of every lens in plc",
                "shell/plc/station/hub.rs",
                "use crate::shell::whole::Area; impl<S> Area<S> { fn reach(&self) {} }",
                1,
            ),
            (
                "a type alias of another area's state in plc",
                "shell/plc/station/hub.rs",
                "type O = crate::shell::outputs::State;",
                2,
            ),
            (
                "another area in a group of a `use` of plc",
                "shell/plc/station.rs",
                "use super::super::{whole::Area, outputs::{print::PrintJob}};",
                2,
            ),
            (
                "another area's items by a glob",
                "shell/plc/station.rs",
                "use crate::shell::outputs::print::*;",
                2,
            ),
            (
                "a frame file names plc's state",
                "shell/getters.rs",
                "fn x() -> super::plc::State { todo!() }",
                3,
            ),
            (
                "a frame file re-exports an area's item",
                "shell/getters.rs",
                "pub(crate) use crate::shell::outputs::print::PrintJob as Job;",
                3,
            ),
            (
                "a frame file reads plc's field",
                "shell/getters.rs",
                "impl ShellModel { fn reset(&mut self) { self.areas.plc = Default::default(); } }",
                3,
            ),
            (
                "a method of the frame on the shell model",
                "shell/navigation.rs",
                "impl ShellModel { pub fn mode(&self) -> u8 { 0 } }",
                7,
            ),
            (
                "an impl inside a const of a frame file hides the frame's method",
                "shell/getters.rs",
                "const _: () = { impl Whole { pub fn is_writable(&self) -> bool { false } } };",
                7,
            ),
            (
                "a trait of the crate gives the whole a method of the frame's name",
                "shell/getters.rs",
                "trait Ask { fn is_writable(&self) -> bool { false } } impl Ask for Whole {}",
                7,
            ),
            (
                "the whole named by its path hides the frame's method",
                "shell/getters.rs",
                "impl crate::shell::whole::Whole { pub fn is_writable(&self) -> bool { false } }",
                7,
            ),
            (
                "a method of every lens hides the frame's",
                "shell/getters.rs",
                "impl<S> crate::shell::whole::Area<S> { pub fn mode(&self) -> u8 { 1 } }",
                7,
            ),
            (
                "a face's function that does more than forward hides the frame's",
                "shell/whole/plc.rs",
                "use super::Whole; impl Whole { pub fn mode(&self) -> u8 { self.lens::<State>().mode() + 1 } }",
                7,
            ),
            (
                "a call of the handler",
                "shell/navigation.rs",
                "fn x(w: &mut Whole) { w.run_handler(); }",
                8,
            ),
            (
                "a path call of `Whole::run_handler`",
                "shell/getters.rs",
                "fn x(w: &mut Whole) { Whole::run_handler(w); }",
                8,
            ),
            (
                "an impl of the shell model in an area",
                "shell/plc/station/hub.rs",
                "impl crate::shell::ShellModel { fn go(&self) {} }",
                9,
            ),
        ];
        for (what, rel, text, item) in cases {
            let found = run_with(&[(rel, text)]);
            let tag = format!("item {item})");
            assert!(
                found.iter().any(|v| v.ends_with(&tag)),
                "{what}: no finding of item {item} in {found:#?}"
            );
        }
        // A forward of the frame's method on the whole stands beside it.
        let forward = run_with(&[(
            "shell/whole.rs",
            "pub struct Whole { shell: ShellModel } pub(crate) struct Area<S>(S);
             impl Whole { pub fn dispatch(&mut self) { self.shell.dispatch() } pub fn mode(&self) -> u8 { ShellModel::mode(&self.shell) } }",
        )]);
        assert!(!forward.iter().any(|v| v.ends_with("item 7)")), "{forward:#?}");
        // The macro called by its path is the macro, not the method.
        let by_path = run_with(&[(
            "shell/navigation.rs",
            "fn x(w: &mut Whole) { crate::shell::whole::run_handler!(w); }",
        )]);
        assert!(!by_path.iter().any(|v| v.ends_with("item 8)")), "{by_path:#?}");
    }

    /// Item 9: no file but `shell.rs` and `shell/whole.rs` holds an `impl ShellModel`, at any depth: a frame file, a file
    /// outside the shell, a root module of the whole, a file of a root folder of the whole and a face fail;
    /// `shell/whole.rs`'s `Deref` and test code stand.
    #[test]
    fn only_the_shell_module_holds_an_impl_of_the_shell_model() {
        let cases = [
            ("shell/navigation.rs", "impl ShellModel { fn go(&self) {} }"),
            (
                "shell/navigation.rs",
                "impl super::ShellModel { fn go(&self) {} }",
            ),
            (
                "shell/navigation/deep.rs",
                "impl crate::shell::ShellModel { fn go(&self) {} }",
            ),
            (
                "shell/navigation.rs",
                "impl std::fmt::Debug for ShellModel { fn fmt(&self) {} }",
            ),
            (
                "shell/navigation.rs",
                "fn x() { const _: () = { impl ShellModel { fn go(&self) {} } }; }",
            ),
            ("tools.rs", "impl crate::shell::ShellModel { fn go(&self) {} }"),
            // The whole's files but the shell's module and `shell/whole.rs`.
            (
                "command_bar.rs",
                "impl crate::shell::ShellModel { fn go(&self) {} }",
            ),
            (
                "describe/lines.rs",
                "use crate::shell::ShellModel; impl ShellModel { fn go(&self) {} }",
            ),
            (
                "shell/whole/plc.rs",
                "use super::Whole; impl crate::shell::ShellModel { fn go(&self) {} }",
            ),
        ];
        for (rel, text) in cases {
            let found = run_with(&[(rel, text)]);
            assert!(
                found.iter().any(|v| v.ends_with("item 9)")),
                "{rel}: {text}: no finding of item 9 in {found:#?}"
            );
        }
        let allowed = run_with(&[
            (
                "shell/whole.rs",
                "use std::ops::Deref; pub struct Whole { shell: ShellModel } pub(crate) struct Area<S>(S);
                 impl Whole { pub fn dispatch(&mut self) { self.shell.dispatch() } }
                 impl<S> Area<S> { pub fn state(&self) -> &S { &self.0 } }
                 impl Deref for ShellModel { type Target = Whole; fn deref(&self) -> &Whole { todo!() } }
                 impl Deref for Whole { type Target = Frame; fn deref(&self) -> &Frame { todo!() } }
                 macro_rules! run_handler { ($w:expr) => { $w.run_handler() } }",
            ),
            (
                "shell/navigation.rs",
                "#[cfg(test)] mod tests { impl super::ShellModel { fn go(&self) {} } }",
            ),
        ]);
        assert_eq!(allowed, Vec::<String>::new());
    }
}
