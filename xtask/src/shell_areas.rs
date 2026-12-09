// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The areas rule of `cargo xtask rules` (ADR-0035 amendment 5, decision 9): a finished area of the shell reaches
//! the shell through its lens alone, and nothing else reaches the area past its face. Driven by the `[shell_areas]`
//! section of `ci/dep-rules.toml`, which names the crate and the finished areas.
//!
//! An area is a folder `shell/<area>/` of the crate that holds `state.rs`, with its module file `shell/<area>.rs`.
//! The whole's files are those of [`WHOLE`]; the frame's are the crate's other files. The rule reads paths, `use`
//! trees and `impl` headers outside comments, strings and test code (`#[cfg(test)]` items and the files a
//! `#[cfg(test)] mod` declares); the test programs may name any area. A path is followed through the file's `use`
//! bindings, its globs of the shell's module, `super::` and `self::`, and a name that any file of the crate
//! re-exports from an area counts as the area's. For each finished area it fails when:
//!
//! 1. a file of the area names `ShellModel`, or holds anything but `use` and `mod` lines, `impl Area<State>`
//!    blocks, the area's own types, constants, statics, traits and functions, and `impl` blocks on a struct, enum
//!    or union the area's folder defines (a type alias is none: `impl` on an alias of `Whole` fails, as do a
//!    blanket `impl<T …>`, an `impl<S> Area<S>` and a macro at item level);
//! 2. a file of the area names another area's module (a path, a group, a chain of `super::`, a name re-exported
//!    from it), globs the shell's module or another area's, or names either through `{self as …}`;
//! 3. a file that is neither the area's nor the whole's names the area's module in one of those ways;
//! 4. the area's face `shell/whole/<area>.rs` holds anything but `use` lines and `impl Whole` blocks whose every
//!    function is a forward: its body the one call `self.lens::<<area>::State>().<name>(…)` (`lens_mut` for a
//!    `&mut self`) of the function of its name, its parameters in their order, with that function's visibility.
//!
//! For the whole crate it fails when:
//!
//! 5. a whole file re-exports an area's item for the crate (`pub(…) use`) or aliases one (`use … as …`);
//! 6. a file aliases the shell's module or an area's (`use crate::shell as …`, `{self as …}`);
//! 7. one method name is defined on two of `impl Frame`, `impl Whole`, `impl ShellModel` and an area's
//!    `impl Area<State>`, but where one is a forward of the other in `shell/whole.rs` or a face (its body the one
//!    call `ShellModel::<name>(…)`, `self.shell.<name>(…)` or through a lens): through `Deref` the nearer would hide
//!    the other with no error;
//! 8. a file calls `.run_handler(` outside the definition of the `run_handler!` macro.
//!
//! A path a macro builds is not seen, nor one inside an inline module but as the file's own.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::raw_read::{Parsed, Tk, exempt_mask, impl_owner, skip_angle, test_modules};

/// What each finding cites.
const REFERENCE: &str = "ADR-0035 amendment 5, decision 9";

/// The whole's files below the crate's `src/`; a name that ends in `/` is a folder.
const WHOLE: [&str; 11] = [
    "shell.rs",
    "shell/whole.rs",
    "shell/whole/",
    "shell/context_menu.rs",
    "actions.rs",
    "actions/",
    "command_bar.rs",
    "describe.rs",
    "describe/",
    "dialogs.rs",
    "help.rs",
];

/// The `[shell_areas]` section of `ci/dep-rules.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    /// The source tree of the crate that holds the shell (workspace-relative, without a trailing slash).
    pub src: String,
    /// The finished areas, each by its folder's name: the rule's items 1 to 4 hold for them.
    pub finished: Vec<String>,
}

/// One leaf of a `use` tree.
struct Use {
    /// The token the leaf stands at.
    tok: usize,
    /// Whether the `use` is `pub` in any form, and whether in a restricted one (`pub(crate)`, `pub(in …)`).
    public: bool,
    restricted: bool,
    /// The path as written; for a glob the module globbed, for `self` the module of the group.
    path: Vec<String>,
    alias: Option<String>,
    glob: bool,
    /// The leaf is `self` (`{self as …}`).
    self_leaf: bool,
}

impl Use {
    /// The name the leaf binds in the file.
    fn binding(&self) -> Option<&str> {
        match &self.alias {
            Some(a) if a == "_" => None,
            Some(a) => Some(a),
            None if self.glob => None,
            None => self.path.last().map(String::as_str),
        }
    }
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
    uses: Vec<Use>,
    /// The tokens of `use` items, which the path scan leaves to the `use` trees.
    in_use: Vec<bool>,
}

/// An `impl` header: whether it has generics and a `for`, its self type's tokens and its body.
struct Impl {
    generics: bool,
    has_for: bool,
    header: (usize, usize),
    ty: (usize, usize),
    open: usize,
    close: usize,
}

/// The crate as the rule reads it.
struct Crate {
    files: Vec<Source>,
    areas: BTreeSet<String>,
    /// A name re-exported from an area, by its absolute path, with the area.
    exports: BTreeMap<Vec<String>, String>,
}

fn text(p: &Parsed, i: usize) -> String {
    match &p.toks[i].kind {
        Tk::Ident(s) => s.clone(),
        Tk::Punct(c) => c.to_string(),
        Tk::Str(s) => format!("{s:?}"),
        Tk::Other => "'".to_owned(),
    }
}

/// Tokens `lo..hi` as text, a space between two words (`pub(in crate::shell)`, `impl Hub`).
fn joined(p: &Parsed, lo: usize, hi: usize) -> String {
    let mut out = String::new();
    for i in lo..hi {
        if i > lo && p.ident(i).is_some() && p.ident(i - 1).is_some() {
            out.push(' ');
        }
        out.push_str(&text(p, i));
    }
    out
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

fn is_whole(rel: &str) -> bool {
    WHOLE.iter().any(|w| {
        if w.ends_with('/') {
            rel.starts_with(w)
        } else {
            rel == *w
        }
    })
}

/// The leaves of the use tree in tokens `i..hi`, below `prefix`.
fn tree(p: &Parsed, mut i: usize, hi: usize, mut prefix: Vec<String>, out: &mut Vec<Use>) {
    if is_path_sep(p, i) {
        i += 2;
    }
    let leaf = |tok, path, alias, glob, self_leaf| Use {
        tok,
        public: false,
        restricted: false,
        path,
        alias,
        glob,
        self_leaf,
    };
    while i < hi {
        if p.is_p(i, '*') {
            out.push(leaf(i, prefix, None, true, false));
            return;
        }
        if p.is_p(i, '{') {
            let close = p.pair[i].unwrap_or(hi);
            let mut j = i + 1;
            while j < close {
                let mut k = j;
                while k < close && !p.is_p(k, ',') {
                    k = if p.is_p(k, '{') {
                        p.pair[k].map_or(close, |m| m + 1)
                    } else {
                        k + 1
                    };
                }
                if k > j {
                    tree(p, j, k, prefix.clone(), out);
                }
                j = k + 1;
            }
            return;
        }
        let Some(name) = p.ident(i) else { return };
        if is_path_sep(p, i + 1) {
            prefix.push(name.to_owned());
            i += 3;
            continue;
        }
        let alias = if p.is_ident(i + 1, "as") {
            p.ident(i + 2).map(str::to_owned)
        } else {
            None
        };
        if name == "self" {
            out.push(leaf(i, prefix, alias, false, true));
        } else {
            prefix.push(name.to_owned());
            out.push(leaf(i, prefix, alias, false, false));
        }
        return;
    }
}

/// The `use` leaves of a file, and the tokens of its `use` items.
fn uses(p: &Parsed, test: &[bool]) -> (Vec<Use>, Vec<bool>) {
    let n = p.toks.len();
    let mut out = Vec::new();
    let mut in_use = vec![false; n];
    for i in 0..n {
        if test[i] || !p.is_ident(i, "use") {
            continue;
        }
        let Some(end) = (i..n).find(|&k| p.is_p(k, ';')) else {
            continue;
        };
        in_use[i..=end].fill(true);
        let (public, restricted) = if i >= 1 && p.is_ident(i - 1, "pub") {
            (true, false)
        } else if i >= 1
            && p.is_p(i - 1, ')')
            && let Some(open) = p.pair[i - 1]
            && open >= 1
            && p.is_ident(open - 1, "pub")
        {
            (true, true)
        } else {
            (false, false)
        };
        let first = out.len();
        tree(p, i + 1, end, Vec::new(), &mut out);
        for u in &mut out[first..] {
            u.public = public;
            u.restricted = restricted;
        }
    }
    (out, in_use)
}

/// The `impl` whose keyword is token `k`.
fn impl_at(p: &Parsed, k: usize) -> Option<Impl> {
    let n = p.toks.len();
    let mut j = k + 1;
    let generics = p.is_p(j, '<');
    if generics {
        j = skip_angle(p, j);
    }
    let lo = j;
    let mut open = None;
    while j < n {
        match p.toks[j].kind {
            Tk::Punct('{') => {
                open = Some(j);
                break;
            }
            Tk::Punct(';') => break,
            Tk::Punct('(' | '[') => j = p.pair[j].map_or(n, |m| m + 1),
            _ => j += 1,
        }
    }
    let open = open?;
    let close = p.pair[open]?;
    let (mut ty_lo, mut ty_hi, mut has_for, mut depth) = (lo, open, false, 0usize);
    for m in lo..open {
        if p.is_p(m, '<') {
            depth += 1;
        } else if p.is_p(m, '>') && !p.is_p(m - 1, '-') {
            depth = depth.saturating_sub(1);
        } else if depth == 0 && p.is_ident(m, "for") {
            ty_lo = m + 1;
            has_for = true;
        } else if depth == 0 && p.is_ident(m, "where") {
            ty_hi = m;
            break;
        }
    }
    Some(Impl {
        generics,
        has_for,
        header: (lo, open),
        ty: (ty_lo, ty_hi),
        open,
        close,
    })
}

impl Impl {
    /// The plain inherent `impl <ty> {` of exactly the tokens `ty` (`["Area", "<", "State", ">"]`).
    fn is_plain(&self, p: &Parsed, ty: &[&str]) -> bool {
        !self.generics
            && !self.has_for
            && self.ty.1 - self.ty.0 == ty.len()
            && (0..ty.len()).all(|m| text(p, self.ty.0 + m) == ty[m])
    }
}

/// The items in tokens `lo..hi`, test items left out: each as (its first token, its keyword after the attributes
/// and the visibility, its end).
fn items(p: &Parsed, test: &[bool], lo: usize, hi: usize) -> Vec<(usize, usize, usize)> {
    let mut out = Vec::new();
    let mut i = lo;
    while i < hi {
        if test[i] {
            i += 1;
            continue;
        }
        let end = p.item_end(i).clamp(i + 1, hi);
        let v = p.skip_visibility(p.skip_attrs(i));
        if v < end {
            out.push((i, v, end));
        }
        i = end;
    }
    out
}

/// The keyword token of a function at `v` (past `const`, `async`, `unsafe`, `extern "…"`), if the item is one.
fn fn_at(p: &Parsed, mut v: usize) -> Option<usize> {
    while matches!(p.ident(v), Some("const" | "async" | "unsafe" | "extern")) {
        v += if p.is_ident(v, "extern") && matches!(p.toks.get(v + 1).map(|t| &t.kind), Some(Tk::Str(_))) {
            2
        } else {
            1
        };
    }
    (p.is_ident(v, "fn") && p.ident(v + 1).is_some()).then_some(v)
}

/// The parameters' parentheses and the body of the function whose `fn` is token `f`.
fn fn_parts(p: &Parsed, f: usize) -> Option<((usize, usize), (usize, usize))> {
    let mut j = f + 2;
    if p.is_p(j, '<') {
        j = skip_angle(p, j);
    }
    if !p.is_p(j, '(') {
        return None;
    }
    let params = (j, p.pair[j]?);
    let mut k = params.1 + 1;
    while k < p.toks.len() {
        match p.toks[k].kind {
            Tk::Punct('{') => return Some((params, (k, p.pair[k]?))),
            Tk::Punct(';') => return None,
            Tk::Punct('(' | '[') => k = p.pair[k]? + 1,
            _ => k += 1,
        }
    }
    None
}

/// Whether the body `open..=close` of function `name` is one call of the same name through `ShellModel::`,
/// `self.shell.` or a lens: a forward.
fn is_forward(p: &Parsed, (open, close): (usize, usize), name: &str) -> bool {
    let call_at = |k: usize| p.is_ident(k, name) && p.is_p(k + 1, '(') && p.pair[k + 1] == Some(close - 1);
    let k = open + 1;
    if p.is_ident(k, "ShellModel") && is_path_sep(p, k + 1) {
        return call_at(k + 3);
    }
    if p.is_ident(k, "self") && p.is_p(k + 1, '.') && p.is_ident(k + 2, "shell") && p.is_p(k + 3, '.') {
        return call_at(k + 4);
    }
    lens_call(p, k).is_some_and(|(_, _, at)| call_at(at))
}

/// A lens at token `k`: `self.lens::<…>().` or `self.lens_mut::<…>().`, as (whether `lens_mut`, the tokens of
/// its type argument, the token after the last `.`).
fn lens_call(p: &Parsed, k: usize) -> Option<(bool, (usize, usize), usize)> {
    if !(p.is_ident(k, "self") && p.is_p(k + 1, '.')) {
        return None;
    }
    let mutable = match p.ident(k + 2)? {
        "lens" => false,
        "lens_mut" => true,
        _ => return None,
    };
    if !(is_path_sep(p, k + 3) && p.is_p(k + 5, '<')) {
        return None;
    }
    let after = skip_angle(p, k + 5);
    (p.is_p(after, '(') && p.is_p(after + 1, ')') && p.is_p(after + 2, '.')).then_some((
        mutable,
        (k + 6, after - 1),
        after + 3,
    ))
}

impl Crate {
    fn new(files: &[(String, Vec<u8>)], src: &str) -> Self {
        let rs: Vec<(String, String)> = files
            .iter()
            .filter(|(path, _)| path.ends_with(".rs"))
            .map(|(path, bytes)| (path.clone(), String::from_utf8_lossy(bytes).into_owned()))
            .collect();
        let modules = test_modules(&rs);
        let prefix = format!("{src}/");
        let mut sources = Vec::new();
        let mut areas = BTreeSet::new();
        for (path, body) in &rs {
            let Some(rel) = path.strip_prefix(&prefix) else {
                continue;
            };
            if let Some(area) = rel
                .strip_prefix("shell/")
                .and_then(|r| r.strip_suffix("/state.rs"))
                && !area.contains('/')
            {
                areas.insert(area.to_owned());
            }
            if modules.contains(path) {
                continue;
            }
            let p = Parsed::new(body);
            let test = exempt_mask(&p);
            let (uses, in_use) = uses(&p, &test);
            sources.push(Source {
                path: path.clone(),
                rel: rel.to_owned(),
                module: module_of(rel),
                p,
                test,
                uses,
                in_use,
            });
        }
        let mut krate = Self {
            files: sources,
            areas,
            exports: BTreeMap::new(),
        };
        let mut exports = BTreeMap::new();
        for f in &krate.files {
            for u in f.uses.iter().filter(|u| u.public && !u.glob) {
                if let (Some(name), Some(abs)) = (u.binding(), krate.resolve_use(f, u))
                    && let Some(area) = krate.area_of(&abs)
                {
                    let mut at = f.module.clone();
                    at.push(name.to_owned());
                    exports.insert(at, area.to_owned());
                }
            }
        }
        krate.exports = exports;
        krate
    }

    /// The area a file belongs to.
    fn owner(&self, rel: &str) -> Option<&str> {
        let first = rel.strip_prefix("shell/")?.split('/').next()?;
        let area = first.strip_suffix(".rs").unwrap_or(first);
        let own = rel == format!("shell/{area}.rs") || rel.starts_with(&format!("shell/{area}/"));
        self.areas.get(area).filter(|_| own).map(String::as_str)
    }

    /// The area whose module an absolute path (below `crate`) names, directly or through a re-export.
    fn area_of(&self, abs: &[String]) -> Option<&str> {
        if abs.len() >= 2
            && abs[0] == "shell"
            && let Some(area) = self.areas.get(&abs[1])
        {
            return Some(area);
        }
        (1..=abs.len())
            .rev()
            .find_map(|k| self.exports.get(&abs[..k]).map(String::as_str))
    }

    /// The absolute path (below `crate`) a use leaf names; for a glob or `self`, the module.
    fn resolve_use(&self, f: &Source, u: &Use) -> Option<Vec<String>> {
        self.resolve(f, &u.path, 0)
    }

    /// The absolute path (below `crate`) that `segs` names in file `f`, where the rule can tell.
    fn resolve(&self, f: &Source, segs: &[String], depth: u8) -> Option<Vec<String>> {
        let first = segs.first()?;
        match first.as_str() {
            "crate" => Some(segs[1..].to_vec()),
            "self" | "super" => {
                let mut base = f.module.clone();
                let mut k = usize::from(first == "self");
                while segs.get(k).is_some_and(|s| s == "super") {
                    base.pop()?;
                    k += 1;
                }
                base.extend_from_slice(&segs[k..]);
                Some(base)
            }
            _ if depth > 4 => None,
            _ => {
                if let Some(u) = f.uses.iter().find(|u| u.binding() == Some(first.as_str())) {
                    let mut abs = self.resolve(f, &u.path, depth + 1)?;
                    abs.extend_from_slice(&segs[1..]);
                    return Some(abs);
                }
                let shell = ["shell".to_owned()];
                let globbed = f.module == shell
                    || f.uses.iter().any(|u| {
                        u.glob && self.resolve(f, &u.path, depth + 1).as_deref() == Some(&shell[..])
                    });
                let child = [shell[0].clone(), first.clone()];
                (globbed && (self.areas.contains(first) || self.exports.contains_key(&child[..])))
                    .then(|| shell.iter().chain(segs).cloned().collect())
            }
        }
    }

    /// The places where file `f` names an area's module, each with the area and how.
    fn named_areas(&self, f: &Source) -> Vec<(usize, String, String)> {
        let p = &f.p;
        let mut out = Vec::new();
        for u in &f.uses {
            let Some(abs) = self.resolve_use(f, u) else {
                continue;
            };
            let how = || u.path.join("::");
            if u.glob {
                if abs == ["shell"] {
                    out.push((
                        u.tok,
                        "shell".to_owned(),
                        format!("globs the shell's module (`{}::*`)", how()),
                    ));
                } else if let Some(a) = self.area_of(&abs) {
                    out.push((
                        u.tok,
                        a.to_owned(),
                        format!("globs {a}'s module (`{}::*`)", how()),
                    ));
                }
            } else if u.self_leaf && abs == ["shell"] {
                out.push((
                    u.tok,
                    "shell".to_owned(),
                    format!("names the shell's module through `{}::{{self}}`", how()),
                ));
            } else if let Some(a) = self.area_of(&abs) {
                out.push((
                    u.tok,
                    a.to_owned(),
                    format!("names {a}'s module (`use {}`)", how()),
                ));
            }
        }
        for k in 0..p.toks.len() {
            if f.test[k] || f.in_use[k] || (k >= 2 && is_path_sep(p, k - 2)) || (k >= 1 && p.is_p(k - 1, '.'))
            {
                continue;
            }
            let Some(name) = p.ident(k) else { continue };
            let mut segs = vec![name.to_owned()];
            let mut j = k;
            while is_path_sep(p, j + 1)
                && let Some(next) = p.ident(j + 3)
            {
                segs.push(next.to_owned());
                j += 3;
            }
            if segs.len() < 2 {
                continue;
            }
            if let Some(abs) = self.resolve(f, &segs, 0)
                && let Some(a) = self.area_of(&abs)
            {
                out.push((
                    k,
                    a.to_owned(),
                    format!("names {a}'s module (`{}`)", segs.join("::")),
                ));
            }
        }
        out
    }

    /// The struct, enum and union names that the files of area `area` define.
    fn defined(&self, area: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for f in self.files.iter().filter(|f| self.owner(&f.rel) == Some(area)) {
            for k in 0..f.p.toks.len() {
                if !f.test[k]
                    && matches!(f.p.ident(k), Some("struct" | "enum" | "union"))
                    && let Some(name) = f.p.ident(k + 1)
                {
                    out.insert(name.to_owned());
                }
            }
        }
        out
    }

    /// The functions of area `area`'s `impl Area<State>` blocks, each with its visibility as written.
    fn lens_functions(&self, area: &str) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for f in self.files.iter().filter(|f| self.owner(&f.rel) == Some(area)) {
            let p = &f.p;
            for (_, v, _) in items(p, &f.test, 0, p.toks.len()) {
                if let Some(k) = impl_keyword(p, v)
                    && let Some(imp) = impl_at(p, k)
                    && imp.is_plain(p, &["Area", "<", "State", ">"])
                {
                    for (start, fv, _) in items(p, &f.test, imp.open + 1, imp.close) {
                        if let Some(fk) = fn_at(p, fv) {
                            let vis_lo = p.skip_attrs(start);
                            out.insert(text(p, fk + 1), joined(p, vis_lo, fv));
                        }
                    }
                }
            }
        }
        out
    }
}

/// The `impl` keyword of an item whose keyword is token `v` (`impl`, `unsafe impl`).
fn impl_keyword(p: &Parsed, v: usize) -> Option<usize> {
    if p.is_ident(v, "impl") {
        Some(v)
    } else if p.is_ident(v, "unsafe") && p.is_ident(v + 1, "impl") {
        Some(v + 1)
    } else {
        None
    }
}

/// A finding.
fn finding(f: &Source, tok: usize, item: u8, what: &str) -> String {
    format!("{}:{}: {what} ({REFERENCE}, item {item})", f.path, f.p.line(tok))
}

/// Item 1 over the items `lo..hi` of a file of finished area `area`.
fn area_items(
    f: &Source,
    lo: usize,
    hi: usize,
    area: &str,
    defined: &BTreeSet<String>,
    out: &mut Vec<String>,
) {
    let p = &f.p;
    for (_, v, end) in items(p, &f.test, lo, hi) {
        let Some(word) = p.ident(v) else { continue };
        if let Some(k) = impl_keyword(p, v) {
            let Some(imp) = impl_at(p, k) else { continue };
            if imp.is_plain(p, &["Area", "<", "State", ">"]) {
                continue;
            }
            let owner = impl_owner(p, imp.header.0, imp.header.1).unwrap_or_default();
            if !defined.contains(&owner) {
                let header = joined(p, k, imp.open);
                out.push(finding(f, k, 1, &format!("`{header}` in {area}'s file: an area's `impl` is `impl Area<State>` or on a type its folder defines")));
            }
            continue;
        }
        match word {
            "use" | "struct" | "enum" | "union" | "type" | "const" | "static" | "fn" | "trait" | "async" | "unsafe" => {}
            "mod" => {
                if let Some(open) = (v..end).find(|&m| p.is_p(m, '{'))
                    && let Some(close) = p.pair[open]
                {
                    area_items(f, open + 1, close, area, defined, out);
                }
            }
            _ => out.push(finding(f, v, 1, &format!("`{word}` at item level in {area}'s file: it holds `use` and `mod` lines, `impl Area<State>` and its own items alone"))),
        }
    }
}

/// Item 4 over the face of finished area `area`.
fn face(krate: &Crate, f: &Source, area: &str, out: &mut Vec<String>) {
    let p = &f.p;
    let functions = krate.lens_functions(area);
    let state = ["shell".to_owned(), area.to_owned(), "State".to_owned()];
    for (_, v, _) in items(p, &f.test, 0, p.toks.len()) {
        let Some(word) = p.ident(v) else { continue };
        if word == "use" {
            continue;
        }
        let imp = impl_keyword(p, v).and_then(|k| impl_at(p, k));
        let Some(imp) = imp.filter(|i| i.is_plain(p, &["Whole"])) else {
            out.push(finding(f, v, 4, &format!("`{word}` in {area}'s face: a face holds `use` lines and `impl Whole` blocks of forwards alone")));
            continue;
        };
        for (start, fv, end) in items(p, &f.test, imp.open + 1, imp.close) {
            let Some(fk) = fn_at(p, fv).filter(|_| p.skip_attrs(start) == start) else {
                out.push(finding(
                    f,
                    start,
                    4,
                    &format!(
                        "`{}` in {area}'s face is no forward",
                        joined(p, start, end.min(start + 6))
                    ),
                ));
                continue;
            };
            let name = text(p, fk + 1);
            let forward = forward_args(p, fk, &name).filter(|(mutable, ty, args, params)| {
                let ty_path: Vec<String> = (ty.0..ty.1)
                    .filter_map(|m| p.ident(m).map(str::to_owned))
                    .collect();
                args == params
                    && krate.resolve(f, &ty_path, 0).as_deref() == Some(&state[..])
                    && (*mutable == receiver_mut(p, fk))
            });
            if forward.is_none() {
                out.push(finding(f, fk, 4, &format!("`{name}` in {area}'s face is no forward: its body is the one call `self.lens::<{area}::State>().{name}(…)` (`lens_mut` for `&mut self`) with its parameters in their order")));
                continue;
            }
            let vis = joined(p, start, fv);
            match functions.get(&name) {
                None => out.push(finding(f, fk, 4, &format!("`{name}` in {area}'s face forwards no function of {area}'s `impl Area<State>`"))),
                Some(own) if *own != vis => out.push(finding(f, fk, 4, &format!("`{name}` is `{vis}` in {area}'s face and `{own}` in {area}: a forward has its function's visibility"))),
                Some(_) => {}
            }
        }
    }
    for (tok, a, how) in krate.named_areas(f) {
        if a != area {
            out.push(finding(f, tok, 4, &format!("{area}'s face {how}")));
        }
    }
}

/// Whether the receiver of the function whose `fn` is token `fk` is `&mut self`.
fn receiver_mut(p: &Parsed, fk: usize) -> bool {
    fn_parts(p, fk).is_some_and(|((open, _), _)| p.is_p(open + 1, '&') && p.is_ident(open + 2, "mut"))
}

/// A face's function as a lens forward: (whether through `lens_mut`, the lens's type argument, the call's argument
/// names, the parameter names).
#[allow(clippy::type_complexity)]
fn forward_args(
    p: &Parsed,
    fk: usize,
    name: &str,
) -> Option<(bool, (usize, usize), Vec<String>, Vec<String>)> {
    let ((po, pc), (bo, bc)) = fn_parts(p, fk)?;
    // The parameters: `&self` or `&mut self`, then `name: Type`, each to its top-level comma.
    let mut params = Vec::new();
    let mut k = po + 1;
    let mut first = true;
    while k < pc {
        let mut e = k;
        let mut depth = 0usize;
        while e < pc && !(depth == 0 && p.is_p(e, ',')) {
            if p.is_p(e, '<') {
                depth += 1;
            } else if p.is_p(e, '>') && !p.is_p(e - 1, '-') {
                depth = depth.saturating_sub(1);
            }
            e = match p.toks[e].kind {
                Tk::Punct('(' | '[' | '{') => p.pair[e].map_or(pc, |m| m + 1),
                _ => e + 1,
            };
        }
        if first {
            if !(e > k && p.is_ident(e - 1, "self")) {
                return None;
            }
            first = false;
        } else if e > k {
            if !p.is_p(k + 1, ':') {
                return None;
            }
            params.push(p.ident(k)?.to_owned());
        }
        k = e + 1;
    }
    let (mutable, ty, at) = lens_call(p, bo + 1)?;
    if !(p.is_ident(at, name) && p.is_p(at + 1, '(') && p.pair[at + 1] == Some(bc - 1)) {
        return None;
    }
    let mut args = Vec::new();
    for m in at + 2..bc - 1 {
        match p.toks[m].kind {
            Tk::Punct(',') => {}
            Tk::Ident(ref s) if !p.is_p(m + 1, '.') && !p.is_p(m + 1, '(') => args.push(s.clone()),
            _ => return None,
        }
    }
    Some((mutable, ty, args, params))
}

/// The violations of the rule: `files` are every file of the repository (path and bytes), `policy` the
/// `[shell_areas]` section.
pub(crate) fn check(files: &[(String, Vec<u8>)], policy: &Policy) -> Vec<String> {
    let krate = Crate::new(files, &policy.src);
    let mut out = Vec::new();
    for area in &policy.finished {
        if !krate.areas.contains(area) {
            out.push(format!(
                "ci/dep-rules.toml: [shell_areas] lists `{area}`, which is no area of {} (no `shell/{area}/state.rs`)",
                policy.src
            ));
        }
    }
    let finished: BTreeSet<&str> = policy.finished.iter().map(String::as_str).collect();
    let mut kinds: BTreeMap<String, Vec<(&Source, usize, &'static str, bool)>> = BTreeMap::new();
    for f in &krate.files {
        let p = &f.p;
        let owner = krate.owner(&f.rel);
        let whole = is_whole(&f.rel);
        let named = krate.named_areas(f);
        // Items 1 and 2: a finished area's own files.
        if let Some(area) = owner.filter(|a| finished.contains(a)) {
            for k in (0..p.toks.len()).filter(|&k| !f.test[k] && p.is_ident(k, "ShellModel")) {
                out.push(finding(
                    f,
                    k,
                    1,
                    &format!("{area}'s file names `ShellModel`: an area reaches the shell through its lens"),
                ));
            }
            area_items(f, 0, p.toks.len(), area, &krate.defined(area), &mut out);
            for (tok, a, how) in &named {
                if a != area {
                    out.push(finding(f, *tok, 2, &format!("{area}'s file {how}")));
                }
            }
        }
        // Item 3: a frame file or another area's names a finished area.
        if !whole {
            for (tok, a, how) in &named {
                if finished.contains(a.as_str()) && owner != Some(a.as_str()) {
                    out.push(finding(f, *tok, 3, &format!("a file that is neither {a}'s nor the whole's {how}: it reaches {a} through {a}'s face")));
                }
            }
        }
        // Item 4: a finished area's face.
        if let Some(area) = f
            .rel
            .strip_prefix("shell/whole/")
            .and_then(|r| r.strip_suffix(".rs"))
            && finished.contains(area)
        {
            face(&krate, f, area, &mut out);
        }
        for u in &f.uses {
            let abs = krate.resolve_use(f, u);
            let area = abs.as_deref().and_then(|a| krate.area_of(a));
            let aliased = u.alias.as_deref().is_some_and(|a| a != "_");
            // Item 5: a whole file re-exports or aliases an area's item for the crate.
            if whole
                && !u.glob
                && let Some(a) = area
            {
                if u.restricted {
                    out.push(finding(
                        f,
                        u.tok,
                        5,
                        &format!(
                            "a whole file re-exports {a}'s `{}` for the crate: its users name {a}'s path",
                            u.path.join("::")
                        ),
                    ));
                } else if aliased && !u.self_leaf {
                    out.push(finding(
                        f,
                        u.tok,
                        5,
                        &format!("a whole file aliases {a}'s `{}`", u.path.join("::")),
                    ));
                }
            }
            // Item 6: an alias of the shell's module or an area's.
            let module = abs.as_deref().is_some_and(|a| {
                a == ["shell"] || (a.len() == 2 && a[0] == "shell" && krate.areas.contains(&a[1]))
            });
            if aliased && module {
                out.push(finding(
                    f,
                    u.tok,
                    6,
                    &format!("aliases the module `{}`", abs.unwrap_or_default().join("::")),
                ));
            }
        }
        // Item 7: the inherent impls of the four levels.
        for (_, v, _) in items(p, &f.test, 0, p.toks.len()) {
            let Some(imp) = impl_keyword(p, v).and_then(|k| impl_at(p, k)) else {
                continue;
            };
            let kind = if imp.is_plain(p, &["Frame"]) {
                "Frame"
            } else if imp.is_plain(p, &["Whole"]) {
                "Whole"
            } else if imp.is_plain(p, &["ShellModel"]) {
                "ShellModel"
            } else if owner.is_some() && imp.is_plain(p, &["Area", "<", "State", ">"]) {
                "an area's lens"
            } else {
                continue;
            };
            let forwards_here =
                kind == "Whole" && (f.rel == "shell/whole.rs" || f.rel.starts_with("shell/whole/"));
            for (_, fv, _) in items(p, &f.test, imp.open + 1, imp.close) {
                let Some(fk) = fn_at(p, fv) else { continue };
                let name = text(p, fk + 1);
                let forward =
                    forwards_here && fn_parts(p, fk).is_some_and(|(_, body)| is_forward(p, body, &name));
                kinds.entry(name).or_default().push((f, fk, kind, forward));
            }
        }
        // Item 8: `.run_handler(` outside the `run_handler!` macro's definition.
        let mut in_macro = vec![false; p.toks.len()];
        for k in 0..p.toks.len() {
            if p.is_ident(k, "macro_rules")
                && p.is_p(k + 1, '!')
                && p.is_ident(k + 2, "run_handler")
                && let Some(close) = p.pair.get(k + 3).copied().flatten()
            {
                in_macro[k..=close].fill(true);
            }
        }
        for (k, inside) in in_macro.iter().enumerate().skip(1) {
            if !f.test[k]
                && !inside
                && p.is_p(k - 1, '.')
                && p.is_ident(k, "run_handler")
                && p.is_p(k + 1, '(')
            {
                out.push(finding(
                    f,
                    k,
                    8,
                    "calls `.run_handler(` itself: a handler alone runs through `run_handler!`",
                ));
            }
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
                    "`{name}` is defined on {}: through `Deref` the nearer hides the other with no error",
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

    /// A small crate: the shell, the frame, two areas (plc finished) and plc's face.
    fn base() -> Vec<(&'static str, &'static str)> {
        vec![
            (
                "shell.rs",
                "mod frame; mod whole; mod getters; mod plc; mod outputs; pub struct ShellModel; pub struct Outcome;
                 pub use outputs::print::PrintJob;
                 impl ShellModel { pub fn dispatch(&mut self) {} }",
            ),
            ("shell/frame.rs", "pub struct Frame; impl Frame { pub fn mode(&self) -> u8 { 0 } }"),
            (
                "shell/whole.rs",
                "pub struct Whole { shell: ShellModel } pub(crate) struct Area<S>(S);
                 impl Whole { pub fn dispatch(&mut self) { self.shell.dispatch() } }
                 impl<S> Area<S> { pub fn state(&self) -> &S { &self.0 } }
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
            ("shell/getters.rs", "use super::*; impl Frame { pub fn page(&self) -> u8 { 1 } }"),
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
            ("shell/outputs/print.rs", "pub struct PrintJob;"),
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
            finished: vec!["plc".to_owned()],
        };
        check(&files, &policy)
    }

    /// The small crate as built passes: its finished area, its face, the frame and the whole.
    #[test]
    fn the_finished_area_as_built_passes() {
        assert_eq!(run_with(&[]), Vec::<String>::new());
    }

    /// The four forms amendment 5's review compiled past the first wording (decision 9) each fail for their own
    /// item, and so does one way round of each of items 1 to 4 that the pilot tried.
    #[test]
    fn each_way_round_fails_for_its_own_item() {
        let cases: [(&str, &str, &str, u8); 8] = [
            // The review's four.
            (
                "an alias of the whole carries an impl",
                "shell/plc/station/hub.rs",
                "use crate::shell::whole::Whole as Hub; impl Hub { pub fn reach(&self) {} }",
                1,
            ),
            (
                "a blanket impl of a frame trait",
                "shell/plc/station/hub.rs",
                "use crate::shell::whole::Whole as Hub; use std::ops::Deref;
                 impl<T: Deref<Target = Hub>> FrameTrait for T { fn reach(&self) {} }",
                1,
            ),
            (
                "a glob of the shell, then another area",
                "shell/plc/station/hub.rs",
                "use crate::shell::*; fn x() -> outputs::State { todo!() }",
                2,
            ),
            (
                "the shell named through `{self as …}`",
                "shell/plc/station.rs",
                "use super::super::{self as sh}; fn x() -> sh::outputs::State { todo!() }",
                2,
            ),
            // The pilot's own.
            (
                "a macro that writes the impl",
                "shell/plc/station/hub.rs",
                "macro_rules! hub { () => { impl crate::shell::whole::Whole { fn reach(&self) {} } } } hub!();",
                1,
            ),
            (
                "another area's item through a frame file's re-export",
                "shell/plc/station/hub.rs",
                "fn x() -> crate::shell::getters::Job { todo!() }",
                2,
            ),
            (
                "the area named by a frame file through its glob of the shell",
                "shell/getters.rs",
                "use super::*; fn x() -> plc::State { todo!() }",
                3,
            ),
            (
                "a forward with its arguments turned round",
                "shell/whole/plc.rs",
                "use super::Whole; use crate::shell::plc;
                 impl Whole {
                     pub fn station_tab(&self, at: u8) -> u8 { self.lens::<plc::State>().station_tab(at).max(0) }
                     pub(in crate::shell) fn drop_gone(&mut self) { self.lens_mut::<plc::State>().drop_gone() }
                 }",
                4,
            ),
        ];
        for (what, rel, text, item) in cases {
            let mut changes = vec![(rel, text)];
            // The frame file's re-export stands beside the area file that uses it.
            if what.starts_with("another area's item") {
                changes.push((
                    "shell/getters.rs",
                    "pub(crate) use crate::shell::outputs::print::PrintJob as Job;",
                ));
            }
            let found = run_with(&changes);
            let tag = format!("item {item})");
            assert!(
                found.iter().any(|v| v.ends_with(&tag)),
                "{what}: no finding of item {item} in {found:#?}"
            );
        }
    }

    /// Items 5 to 8 hold for the whole crate.
    #[test]
    fn the_whole_crate_items_fail_where_they_should() {
        let cases: [(&str, &str, u8); 5] = [
            ("shell/navigation.rs", "use crate::shell::{self as sh};", 6),
            (
                "dialogs.rs",
                "pub(crate) use crate::shell::outputs::print::PrintJob;",
                5,
            ),
            ("shell/navigation.rs", "use crate::shell as sh;", 6),
            (
                "shell/navigation.rs",
                "impl ShellModel { pub fn mode(&self) -> u8 { 0 } }",
                7,
            ),
            (
                "shell/navigation.rs",
                "fn x(w: &mut Whole) { w.run_handler(); }",
                8,
            ),
        ];
        for (rel, text, item) in cases {
            let found = run_with(&[(rel, text)]);
            let tag = format!("item {item})");
            assert!(
                found.iter().any(|v| v.ends_with(&tag)),
                "{rel}: no finding of item {item} in {found:#?}"
            );
        }
        // A forward of the frame's method on the whole stands beside it.
        let forward = run_with(&[(
            "shell/whole.rs",
            "pub struct Whole { shell: ShellModel } pub(crate) struct Area<S>(S);
             impl Whole { pub fn dispatch(&mut self) { self.shell.dispatch() } pub fn mode(&self) -> u8 { ShellModel::mode(&self.shell) } }",
        )]);
        assert!(!forward.iter().any(|v| v.ends_with("item 7)")), "{forward:#?}");
    }
}
