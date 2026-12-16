// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The shell-areas rule of `cargo xtask rules` (ADR-0035 amendment 5, decision 9): an area of the shell reaches the
//! shell through its lens alone, nothing else reaches the area past its face, and only `shell.rs` holds the methods
//! of `ShellModel`. Driven by the `[shell_areas]` section of `ci/dep-rules.toml`, which names the crate and the
//! whole's files.
//!
//! An area is a folder `shell/<area>/` of the crate that holds `state.rs`, with its module file `shell/<area>.rs`.
//! The whole's files are the section's `whole`; the frame's are the crate's other files. The rule reads paths, `use`
//! trees, `type` aliases and `impl` headers outside comments, strings and test code (`#[cfg(test)]` items and the
//! files a `#[cfg(test)] mod` declares); the test programs may name any area. A name is followed to what it names
//! through the bindings of every file of the crate: a `use` or a `type` alias at any visibility, a glob and a chain
//! of globs, a child module, `crate::`, `super::` and `self::`. For each area it fails when:
//!
//! 1. a file of the area names `ShellModel`, or holds anything but `use` and `mod` lines, `impl Area<State>` blocks,
//!    the area's own types, constants, statics, traits and functions, and `impl` blocks on a struct, enum or union
//!    the area's folder defines: an `impl` at any depth (inside a `const` or a function too), on an alias, a
//!    blanket `impl<T …>`, an `impl<S> Area<S>` and a macro at item level fail; and `#[path]` fails in any file of
//!    the crate, which would read a module from outside its place;
//! 2. a file of the area names another area's module or item by any of those ways, globs the shell's module or
//!    another area's, or names either through `{self as …}`;
//! 3. a file that is neither the area's nor the whole's names the area's module or item, or a file but the area's
//!    and `shell/whole.rs` reads its field of `areas` (`.areas.<area>`, or `<area>` in an `Areas { … }`);
//! 4. the area's face `shell/whole/<area>.rs` holds anything but `use` lines and `impl Whole` blocks whose every
//!    function is a forward: its body the one call `self.lens::<<area>::State>().<name>(…)` (`lens_mut` for a
//!    `&mut self`) of the function of its name, its parameters in their order, with that function's visibility.
//!
//! For the whole crate it fails when:
//!
//! 5. a whole file re-exports an area's item for the crate (`pub(…) use`), aliases one (`use … as …`, `type`), or,
//!    where a file outside the whole globs it (`shell.rs`, which hands its children `Frame` and `Whole` so), names
//!    an area's item in a `use` that is not a plain `pub use` (the window's public paths): the glob would carry the
//!    item to a file that may not name it. A `use` of an area's module stays: the whole names it to call its lens;
//! 6. a file aliases the shell's module or an area's, or `ShellModel`, `Whole`, `Area` or an area's `State`
//!    (`use … as …`, `type`), or names the crate itself under another name (`extern crate self`);
//! 7. one method name is defined on two of `Frame`, `Whole`, `ShellModel` and an area's `Area<State>` (each named
//!    alone or by a path into the shell; `impl<S> Area<S>` is every area's), by an inherent `impl` at any depth or
//!    by an `impl` of a trait of the crate, whose every method counts, or on one of
//!    them and by a blanket `impl` of a trait of the crate, but where one is a forward of the other in
//!    `shell/whole.rs` or a face (its body the one call `ShellModel::<name>(…)`, `self.shell.<name>(…)` or through
//!    a lens): through `Deref` the nearer would hide the other with no error;
//! 8. a file names `run_handler` after `.` or `::` (a call of, or a path to, `Whole::run_handler`) outside the
//!    definition of the `run_handler!` macro, a `use` of it and the macro called by its path;
//! 9. a file but `shell.rs` and `shell/whole.rs` (which holds its `Deref`) holds an `impl` of `ShellModel`, inherent
//!    or of a trait, at any depth: the type named alone, by a path into the shell or through a binding
//!    (`use super::ShellModel as Model; impl Model`), or a blanket `impl` bounded on it by name or binding
//!    (`impl<T: Deref<Target = ShellModel>> Ask for T`, in its generics or its `where` clause); a root module, an
//!    area's file and a face too.
//!
//! **Not seen:** a path or an `impl` a macro builds; a field of `areas` reached through a binding of `areas` itself
//! (`let a = &self.areas; a.plc`); a bare lower-case name that is no call (a function passed as a value); a path
//! inside an inline module, which is read as the file's own.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::raw_read::{Parsed, Tk, exempt_mask, impl_owner, skip_angle, test_modules};

/// What each finding cites.
const REFERENCE: &str = "ADR-0035 amendment 5, decision 9";

/// The types of the shell's levels, which no file aliases (item 6).
const LEVELS: [&str; 3] = ["ShellModel", "Whole", "Area"];

/// Words that declare the name after them, which is no use of a name.
const DECLARING: [&str; 11] = [
    "fn",
    "struct",
    "enum",
    "union",
    "trait",
    "type",
    "mod",
    "let",
    "const",
    "static",
    "macro_rules",
];

/// The `[shell_areas]` section of `ci/dep-rules.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    /// The source tree of the crate that holds the shell (workspace-relative, without a trailing slash).
    pub src: String,
    /// The whole's files below `src`; a name that ends in `/` is a folder.
    pub whole: Vec<String>,
}

/// One binding of a file: a leaf of a `use` tree, or a `type` alias.
struct Use {
    /// The token the leaf or the alias's name stands at.
    tok: usize,
    /// Whether it is `pub` in any form, and whether in a restricted one (`pub(crate)`, `pub(in …)`).
    public: bool,
    restricted: bool,
    /// The path as written; for a glob the module globbed, for `self` the module of the group, for a `type` alias
    /// the path of the type it names.
    path: Vec<String>,
    alias: Option<String>,
    glob: bool,
    /// The leaf is `self` (`{self as …}`).
    self_leaf: bool,
    /// A `type` alias, not a `use`.
    is_type: bool,
}

impl Use {
    /// The name the binding brings into the file.
    fn binding(&self) -> Option<&str> {
        match &self.alias {
            Some(a) if a == "_" => None,
            Some(a) => Some(a),
            None if self.glob => None,
            None => self.path.last().map(String::as_str),
        }
    }

    /// Whether it gives what it names another name in the file (`as`, `type`).
    fn renames(&self) -> bool {
        self.is_type || self.alias.as_deref().is_some_and(|a| a != "_")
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
    /// The tokens of `use` items and `type` aliases, which the path scan leaves to their bindings.
    in_use: Vec<bool>,
}

/// An `impl` header: its generics, its trait, its self type's tokens and its body.
struct Impl {
    /// The tokens inside its own generics (`<…>` after `impl`), an empty range for none.
    generics: (usize, usize),
    /// The `for` of a trait `impl`.
    for_at: Option<usize>,
    header: (usize, usize),
    ty: (usize, usize),
    open: usize,
    close: usize,
}

/// A method a blanket `impl` of a trait of the crate gives every type: the file, the `impl`, the method, the trait.
type Blanket<'a> = (&'a Source, usize, String, String);

/// The crate as the rule reads it.
struct Crate {
    files: Vec<Source>,
    areas: BTreeSet<String>,
    whole: Vec<String>,
    /// Every module a file is.
    modules: BTreeSet<Vec<String>>,
    /// Every binding by its module and name: the file and the binding.
    bindings: BTreeMap<Vec<String>, (usize, usize)>,
    /// The globs of each module: the file and the binding.
    globs: BTreeMap<Vec<String>, Vec<(usize, usize)>>,
    /// The traits the crate defines, each with its functions.
    traits: BTreeMap<String, BTreeSet<String>>,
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

/// Whether token `k` stands where an item may start: an `impl` there is an item, not `-> impl Trait`.
fn item_position(p: &Parsed, k: usize) -> bool {
    k == 0
        || p.is_p(k - 1, '{')
        || p.is_p(k - 1, '}')
        || p.is_p(k - 1, ';')
        || p.is_p(k - 1, ']')
        || p.is_ident(k - 1, "unsafe")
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
        is_type: false,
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

/// Whether the item keyword at `k` has a visibility before it, and whether a restricted one.
fn visibility_before(p: &Parsed, k: usize) -> (bool, bool) {
    if k >= 1 && p.is_ident(k - 1, "pub") {
        (true, false)
    } else if k >= 1
        && p.is_p(k - 1, ')')
        && let Some(open) = p.pair[k - 1]
        && open >= 1
        && p.is_ident(open - 1, "pub")
    {
        (true, true)
    } else {
        (false, false)
    }
}

/// The tokens inside the bodies of `impl` and `trait` blocks, where a `type` is an associated type, no alias.
fn in_bodies(p: &Parsed) -> Vec<bool> {
    let mut mask = vec![false; p.toks.len()];
    for k in 0..p.toks.len() {
        let block = p.is_ident(k, "trait") || (p.is_ident(k, "impl") && item_position(p, k));
        if !block {
            continue;
        }
        if let Some(open) = (k..p.toks.len()).find(|&m| p.is_p(m, '{') || p.is_p(m, ';'))
            && p.is_p(open, '{')
            && let Some(close) = p.pair[open]
        {
            mask[open..=close].fill(true);
        }
    }
    mask
}

/// The path of a type at token `k` (past `&`, lifetimes, `mut`, `dyn` and a leading `::`), up to its generics.
fn type_path(p: &Parsed, mut k: usize) -> Vec<String> {
    while p.is_p(k, '&')
        || matches!(p.toks.get(k).map(|t| &t.kind), Some(Tk::Other))
        || p.is_ident(k, "mut")
        || p.is_ident(k, "dyn")
    {
        k += 1;
    }
    if is_path_sep(p, k) {
        k += 2;
    }
    let mut path = Vec::new();
    while let Some(seg) = p.ident(k) {
        path.push(seg.to_owned());
        if !is_path_sep(p, k + 1) {
            break;
        }
        k += 3;
    }
    path
}

/// The bindings of a file (its `use` leaves and its `type` aliases), and the tokens they stand on.
fn bindings_of(p: &Parsed, test: &[bool]) -> (Vec<Use>, Vec<bool>) {
    let n = p.toks.len();
    let mut out = Vec::new();
    let mut in_use = vec![false; n];
    let bodies = in_bodies(p);
    for i in 0..n {
        if test[i] {
            continue;
        }
        let Some(end) = (i..n).find(|&k| p.is_p(k, ';')) else {
            continue;
        };
        let (public, restricted) = visibility_before(p, i);
        if p.is_ident(i, "use") {
            in_use[i..=end].fill(true);
            let first = out.len();
            tree(p, i + 1, end, Vec::new(), &mut out);
            for u in &mut out[first..] {
                u.public = public;
                u.restricted = restricted;
            }
        } else if p.is_ident(i, "type")
            && !bodies[i]
            && let Some(name) = p.ident(i + 1)
        {
            let mut k = i + 2;
            if p.is_p(k, '<') {
                k = skip_angle(p, k);
            }
            if !p.is_p(k, '=') {
                continue;
            }
            in_use[i..=end].fill(true);
            out.push(Use {
                tok: i + 1,
                public,
                restricted,
                path: type_path(p, k + 1),
                alias: Some(name.to_owned()),
                glob: false,
                self_leaf: false,
                is_type: true,
            });
        }
    }
    (out, in_use)
}

/// The `impl` whose keyword is token `k`.
fn impl_at(p: &Parsed, k: usize) -> Option<Impl> {
    let n = p.toks.len();
    let mut j = k + 1;
    let generics = if p.is_p(j, '<') {
        j = skip_angle(p, j);
        (k + 2, j - 1)
    } else {
        (j, j)
    };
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
    let (mut ty_lo, mut ty_hi, mut for_at, mut depth) = (lo, open, None, 0usize);
    for m in lo..open {
        if p.is_p(m, '<') {
            depth += 1;
        } else if p.is_p(m, '>') && !p.is_p(m - 1, '-') {
            depth = depth.saturating_sub(1);
        } else if depth == 0 && p.is_ident(m, "for") {
            ty_lo = m + 1;
            for_at = Some(m);
        } else if depth == 0 && p.is_ident(m, "where") {
            ty_hi = m;
            break;
        }
    }
    Some(Impl {
        generics,
        for_at,
        header: (lo, open),
        ty: (ty_lo, ty_hi),
        open,
        close,
    })
}

impl Impl {
    /// Whether the self type is exactly the tokens `ty` (`["Area", "<", "State", ">"]`).
    fn ty_is(&self, p: &Parsed, ty: &[&str]) -> bool {
        self.ty.1 - self.ty.0 == ty.len() && (0..ty.len()).all(|m| text(p, self.ty.0 + m) == ty[m])
    }

    fn has_generics(&self) -> bool {
        self.generics.0 != self.generics.1
    }

    /// The plain inherent `impl <ty> {`.
    fn is_plain(&self, p: &Parsed, ty: &[&str]) -> bool {
        !self.has_generics() && self.for_at.is_none() && self.ty_is(p, ty)
    }

    /// The name of the trait of a trait `impl`.
    fn trait_name(&self, p: &Parsed) -> Option<String> {
        let at = self.for_at?;
        let mut depth = 0usize;
        let mut name = None;
        for m in self.header.0..at {
            if p.is_p(m, '<') {
                depth += 1;
            } else if p.is_p(m, '>') && !p.is_p(m - 1, '-') {
                depth = depth.saturating_sub(1);
            } else if depth == 0
                && let Some(s) = p.ident(m)
            {
                name = Some(s.to_owned());
            }
        }
        name
    }

    /// Whether a trait `impl` is a blanket one: its self type is one of its own type parameters.
    fn is_blanket(&self, p: &Parsed) -> bool {
        let (lo, hi) = self.generics;
        self.for_at.is_some()
            && self.ty.1 - self.ty.0 == 1
            && (lo..hi).any(|m| {
                p.ident(m).is_some() && p.ident(m) == p.ident(self.ty.0) && (m == lo || p.is_p(m - 1, ','))
            })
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

/// The `impl` keywords of a file at item position, at any depth, test code left out.
fn impls(p: &Parsed, test: &[bool]) -> Vec<usize> {
    (0..p.toks.len())
        .filter(|&k| !test[k] && p.is_ident(k, "impl") && item_position(p, k))
        .collect()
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

/// The `fn` tokens of the functions declared directly in the body `open..=close`.
fn functions_in(p: &Parsed, test: &[bool], open: usize, close: usize) -> Vec<usize> {
    items(p, test, open + 1, close)
        .into_iter()
        .filter_map(|(_, v, _)| fn_at(p, v))
        .collect()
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
            modules: BTreeSet::new(),
            bindings: BTreeMap::new(),
            globs: BTreeMap::new(),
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
            let (uses, in_use) = bindings_of(&p, &test);
            krate.files.push(Source {
                path: path.clone(),
                rel: rel.to_owned(),
                module: module_of(rel),
                p,
                test,
                uses,
                in_use,
            });
        }
        for (fi, f) in krate.files.iter().enumerate() {
            krate.modules.insert(f.module.clone());
            for (ui, u) in f.uses.iter().enumerate() {
                if u.glob {
                    krate.globs.entry(f.module.clone()).or_default().push((fi, ui));
                } else if let Some(name) = u.binding() {
                    let mut key = f.module.clone();
                    key.push(name.to_owned());
                    krate.bindings.insert(key, (fi, ui));
                }
            }
            let p = &f.p;
            for k in 0..p.toks.len() {
                if !f.test[k]
                    && p.is_ident(k, "trait")
                    && let Some(name) = p.ident(k + 1)
                    && let Some(open) = (k..p.toks.len()).find(|&m| p.is_p(m, '{') || p.is_p(m, ';'))
                    && p.is_p(open, '{')
                    && let Some(close) = p.pair[open]
                {
                    let fns = functions_in(p, &f.test, open, close)
                        .into_iter()
                        .map(|fk| text(p, fk + 1));
                    krate.traits.entry(name.to_owned()).or_default().extend(fns);
                }
            }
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

    /// The area whose module an absolute path (below `crate`) names, or an item of it.
    fn area_of(&self, abs: &[String]) -> Option<&str> {
        if abs.len() >= 2 && abs[0] == "shell" {
            return self.areas.get(&abs[1]).map(String::as_str);
        }
        None
    }

    /// What `name` names in `module`: its binding there, its child module, or what a glob of it brings.
    fn lookup(&self, module: &[String], name: &str, depth: u8) -> Option<Vec<String>> {
        if depth > 12 {
            return None;
        }
        let mut key = module.to_vec();
        key.push(name.to_owned());
        if let Some(&(fi, ui)) = self.bindings.get(&key) {
            let f = &self.files[fi];
            return self.resolve(&f.module, &f.uses[ui].path, depth + 1);
        }
        if self.modules.contains(&key) {
            return Some(key);
        }
        for &(fi, ui) in self.globs.get(module).into_iter().flatten() {
            let f = &self.files[fi];
            if let Some(g) = self.resolve(&f.module, &f.uses[ui].path, depth + 1)
                && g != module
                && let Some(t) = self.lookup(&g, name, depth + 1)
            {
                return Some(t);
            }
        }
        None
    }

    /// The absolute path (below `crate`) that `segs` names in `module`, each step followed through its bindings,
    /// where the rule can tell.
    fn resolve(&self, module: &[String], segs: &[String], depth: u8) -> Option<Vec<String>> {
        if depth > 12 {
            return None;
        }
        let first = segs.first()?;
        let (mut base, rest) = match first.as_str() {
            "crate" => (Vec::new(), &segs[1..]),
            "self" | "super" => {
                let mut base = module.to_vec();
                let mut k = usize::from(first == "self");
                while segs.get(k).is_some_and(|s| s == "super") {
                    base.pop()?;
                    k += 1;
                }
                (base, &segs[k..])
            }
            _ => (self.lookup(module, first, depth + 1)?, &segs[1..]),
        };
        for seg in rest {
            base = match self.lookup(&base, seg, depth + 1) {
                Some(t) => t,
                None => {
                    base.push(seg.clone());
                    base
                }
            };
        }
        Some(base)
    }

    /// The places where file `f` names an area's module or item, each with the area and how.
    fn named_areas(&self, f: &Source) -> Vec<(usize, String, String)> {
        let p = &f.p;
        let mut out = Vec::new();
        for u in &f.uses {
            let Some(abs) = self.resolve(&f.module, &u.path, 0) else {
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
                let word = if u.is_type { "type" } else { "use" };
                out.push((
                    u.tok,
                    a.to_owned(),
                    format!("names {a}'s module or item (`{word} … {}`)", how()),
                ));
            }
        }
        for k in 0..p.toks.len() {
            if f.test[k]
                || f.in_use[k]
                || (k >= 2 && is_path_sep(p, k - 2))
                || (k >= 1 && p.is_p(k - 1, '.'))
                || (k >= 1 && p.ident(k - 1).is_some_and(|w| DECLARING.contains(&w)))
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
            // A bare name counts where it names a type or calls a function.
            let bare = name.starts_with(|c: char| c.is_ascii_uppercase()) || p.is_p(k + 1, '(');
            if segs.len() < 2 && !bare {
                continue;
            }
            if let Some(abs) = self.resolve(&f.module, &segs, 0)
                && let Some(a) = self.area_of(&abs)
            {
                out.push((
                    k,
                    a.to_owned(),
                    format!("names {a}'s module or item (`{}`)", segs.join("::")),
                ));
            }
        }
        out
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

    /// The functions of area `area`'s `impl Area<State>` blocks, each with its visibility as written, after
    /// [`DEBUG_ONLY`] where the function is a debug build's.
    fn lens_functions(&self, area: &str) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for f in self.files.iter().filter(|f| self.owner(&f.rel) == Some(area)) {
            let p = &f.p;
            for k in impls(p, &f.test) {
                let Some(imp) = impl_at(p, k).filter(|i| i.is_plain(p, &["Area", "<", "State", ">"])) else {
                    continue;
                };
                for (start, fv, _) in items(p, &f.test, imp.open + 1, imp.close) {
                    if let Some(fk) = fn_at(p, fv) {
                        out.insert(text(p, fk + 1), marked_visibility(p, start, fv));
                    }
                }
            }
        }
        out
    }
}

/// The level an `impl`'s self type is, if it is one of the four: named alone (`Whole`) or by a path into the shell
/// (`super::ShellModel`, `crate::shell::whole::Whole`). `Area<…>` is a lens, `impl<S> Area<S>` every area's.
fn level(krate: &Crate, f: &Source, imp: &Impl) -> Option<&'static str> {
    let path = type_path(&f.p, imp.ty.0);
    let into_shell = || {
        krate
            .resolve(&f.module, &path, 0)
            .is_some_and(|abs| abs.first().is_some_and(|s| s == "shell"))
    };
    let name = match path.as_slice() {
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

/// Whether an `impl`'s self type is `ShellModel`: named alone, by a path into the shell, or through a binding
/// (`use super::ShellModel as Model; impl Model`).
fn is_shell_model(krate: &Crate, f: &Source, imp: &Impl) -> bool {
    level(krate, f, imp) == Some("ShellModel")
        || krate
            .resolve(&f.module, &type_path(&f.p, imp.ty.0), 0)
            .is_some_and(|abs| abs == ["shell", "ShellModel"])
}

/// Whether an `impl` is a blanket one (as item 1 reads it in an area's file) bounded on `ShellModel`: its generics
/// or its `where` clause name the type, alone or through a binding (`impl<T: Deref<Target = ShellModel>> Ask for
/// T`), which gives the shell the trait's methods as an `impl ShellModel` would.
fn blanket_on_shell_model(krate: &Crate, f: &Source, imp: &Impl) -> bool {
    let p = &f.p;
    let bounds = if p.is_ident(imp.ty.1, "where") {
        imp.ty.1..imp.open
    } else {
        0..0
    };
    imp.is_blanket(p)
        && (imp.generics.0..imp.generics.1).chain(bounds).any(|m| {
            p.ident(m).is_some_and(|name| {
                name == "ShellModel"
                    || krate
                        .resolve(&f.module, &[name.to_owned()], 0)
                        .is_some_and(|abs| abs == ["shell", "ShellModel"])
            })
        })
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

/// Item 1 over the items `lo..hi` of a file of area `area`, its `impl` blocks apart (they are read at any
/// depth).
fn area_items(f: &Source, lo: usize, hi: usize, area: &str, out: &mut Vec<String>) {
    let p = &f.p;
    for (_, v, end) in items(p, &f.test, lo, hi) {
        let Some(word) = p.ident(v) else { continue };
        if impl_keyword(p, v).is_some() {
            continue;
        }
        match word {
            "use" | "struct" | "enum" | "union" | "type" | "const" | "static" | "fn" | "trait" | "async"
            | "unsafe" => {}
            "mod" => {
                if let Some(open) = (v..end).find(|&m| p.is_p(m, '{'))
                    && let Some(close) = p.pair[open]
                {
                    area_items(f, open + 1, close, area, out);
                }
            }
            _ => out.push(finding(
                f,
                v,
                1,
                &format!(
                    "`{word}` at item level in {area}'s file: an area's file holds `use` and `mod` lines, \
                     `impl Area<State>` and its own items alone; write out what it makes"
                ),
            )),
        }
    }
}

/// The attribute of an item that only a debug build has (doc 18, "Test-build hooks").
const DEBUG_ONLY: &str = "#[cfg(debug_assertions)]";

/// The visibility of the item whose attributes begin at `start` and whose visibility ends before `fv`, after
/// [`DEBUG_ONLY`] where the item carries it: what a forward repeats of its function.
fn marked_visibility(p: &Parsed, start: usize, fv: usize) -> String {
    let after = p.skip_attrs(start);
    let vis = joined(p, after, fv);
    if joined(p, start, after).contains(DEBUG_ONLY) {
        format!("{DEBUG_ONLY} {vis}")
    } else {
        vis
    }
}

/// Item 4 over the face of area `area`.
fn face(krate: &Crate, f: &Source, area: &str, out: &mut Vec<String>) {
    let p = &f.p;
    let functions = krate.lens_functions(area);
    let state = krate.resolve(&[], &["shell".to_owned(), area.to_owned(), "State".to_owned()], 0);
    for (_, v, _) in items(p, &f.test, 0, p.toks.len()) {
        let Some(word) = p.ident(v) else { continue };
        if word == "use" {
            continue;
        }
        let imp = impl_keyword(p, v).and_then(|k| impl_at(p, k));
        let Some(imp) = imp.filter(|i| i.is_plain(p, &["Whole"])) else {
            out.push(finding(
                f,
                v,
                4,
                &format!(
                    "`{word}` in {area}'s face: a face holds `use` lines and `impl Whole` blocks of forwards alone; \
                     move it into {area} or the frame"
                ),
            ));
            continue;
        };
        for (start, fv, end) in items(p, &f.test, imp.open + 1, imp.close) {
            // A forward carries no attribute but the one that says its function is a debug build's: without it a
            // release build finds no such function in the area, and the forward calls itself.
            let attrs = joined(p, start, p.skip_attrs(start));
            let Some(fk) = fn_at(p, fv).filter(|_| attrs.is_empty() || attrs == DEBUG_ONLY) else {
                out.push(finding(
                    f,
                    start,
                    4,
                    &format!(
                        "`{}` in {area}'s face is no forward: move it into {area}, and forward it here",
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
                    && state.is_some()
                    && krate.resolve(&f.module, &ty_path, 0) == state
                    && (*mutable == receiver_mut(p, fk))
            });
            if forward.is_none() {
                out.push(finding(
                    f,
                    fk,
                    4,
                    &format!(
                        "`{name}` in {area}'s face is no forward: write its body as the one call \
                         `self.lens::<{area}::State>().{name}(…)` (`lens_mut` for `&mut self`) with its parameters in \
                         their order, and move what else it does into {area}"
                    ),
                ));
                continue;
            }
            let vis = marked_visibility(p, start, fv);
            match functions.get(&name) {
                None => out.push(finding(
                    f,
                    fk,
                    4,
                    &format!("`{name}` in {area}'s face forwards no function of {area}'s `impl Area<State>`: remove it"),
                )),
                Some(own) if *own != vis => out.push(finding(
                    f,
                    fk,
                    4,
                    &format!(
                        "`{name}` is `{vis}` in {area}'s face and `{own}` in {area}: give the forward its function's \
                         visibility, and `{DEBUG_ONLY}` where its function has it"
                    ),
                )),
                Some(_) => {}
            }
        }
    }
    for (tok, a, how) in krate.named_areas(f) {
        if a != area {
            out.push(finding(
                f,
                tok,
                4,
                &format!("{area}'s face {how}: a face reaches its own area alone; forward from {a}'s face"),
            ));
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

/// Items 5 and 6 over the bindings of file `f`.
fn bindings_check(
    krate: &Crate,
    f: &Source,
    whole: bool,
    globbed: &BTreeSet<Vec<String>>,
    out: &mut Vec<String>,
) {
    for u in &f.uses {
        let abs = krate.resolve(&f.module, &u.path, 0);
        let area = abs.as_deref().and_then(|a| krate.area_of(a));
        let shown = || u.path.join("::");
        // Item 5: a whole file re-exports or aliases an area's item for the crate.
        if whole
            && !u.glob
            && let Some(a) = area
        {
            let item = abs.as_ref().is_some_and(|a| a.len() > 2);
            if u.restricted {
                out.push(finding(
                    f,
                    u.tok,
                    5,
                    &format!(
                        "a whole file re-exports {a}'s `{}` for the crate: let its users name {a}'s path, or take the \
                         item down into the frame (test 5)",
                        shown()
                    ),
                ));
            } else if u.renames() {
                out.push(finding(
                    f,
                    u.tok,
                    5,
                    &format!(
                        "a whole file aliases {a}'s `{}`: name it by its own path",
                        shown()
                    ),
                ));
            } else if item && !u.public && globbed.contains(&f.module) {
                out.push(finding(
                    f,
                    u.tok,
                    5,
                    &format!(
                        "a whole file that files outside the whole glob brings in {a}'s item `{}`, and the glob carries \
                         it on: name {a}'s path where it is used",
                        shown()
                    ),
                ));
            }
        }
        // Item 6: an alias of the shell's module, an area's, a level or an area's `State`.
        if u.renames() {
            let target = abs.clone().unwrap_or_else(|| u.path.clone());
            let module = target == ["shell"] || (target.len() == 2 && area.is_some());
            let level = (abs.is_none() || target.first().is_some_and(|s| s == "shell"))
                && target.last().is_some_and(|l| LEVELS.contains(&l.as_str()));
            let state = area.is_some() && target.last().is_some_and(|l| l == "State");
            if module || level || state {
                out.push(finding(
                    f,
                    u.tok,
                    6,
                    &format!("aliases `{}`: name it by its own path", target.join("::")),
                ));
            }
        }
    }
}

/// The violations of the rule: `files` are every file of the repository (path and bytes), `policy` the
/// `[shell_areas]` section.
pub(crate) fn check(files: &[(String, Vec<u8>)], policy: &Policy) -> Vec<String> {
    let krate = Crate::new(files, policy);
    let mut out = Vec::new();
    // The modules a file outside the whole globs: a binding there reaches that file.
    let globbed: BTreeSet<Vec<String>> = krate
        .files
        .iter()
        .filter(|f| !krate.is_whole(&f.rel))
        .flat_map(|f| {
            f.uses
                .iter()
                .filter(|u| u.glob)
                .filter_map(|u| krate.resolve(&f.module, &u.path, 0))
                .collect::<Vec<_>>()
        })
        .collect();
    let mut kinds: BTreeMap<String, Vec<(&Source, usize, &'static str, bool)>> = BTreeMap::new();
    let mut blankets: Vec<Blanket<'_>> = Vec::new();
    for f in &krate.files {
        let p = &f.p;
        let owner = krate.owner(&f.rel);
        let whole = krate.is_whole(&f.rel);
        let named = krate.named_areas(f);
        // Items 1 and 2: an area's own files.
        if let Some(area) = owner {
            for k in (0..p.toks.len()).filter(|&k| !f.test[k] && p.is_ident(k, "ShellModel")) {
                out.push(finding(
                    f,
                    k,
                    1,
                    &format!("{area}'s file names `ShellModel`: reach the shell through the lens (`self`, a `Whole`)"),
                ));
            }
            area_items(f, 0, p.toks.len(), area, &mut out);
            let defined = krate.defined(area);
            for k in impls(p, &f.test) {
                let Some(imp) = impl_at(p, k) else { continue };
                if imp.is_plain(p, &["Area", "<", "State", ">"]) {
                    continue;
                }
                let owner_ty = impl_owner(p, imp.header.0, imp.header.1).unwrap_or_default();
                if imp.is_blanket(p) || !defined.contains(&owner_ty) {
                    out.push(finding(
                        f,
                        k,
                        1,
                        &format!(
                            "`{}` in {area}'s file: an area's `impl` is `impl Area<State>` or on a type its folder \
                             defines; put the function on the lens, or the `impl` in the frame or the whole",
                            joined(p, k, imp.open)
                        ),
                    ));
                }
            }
            for (tok, a, how) in &named {
                if a != area {
                    out.push(finding(
                        f,
                        *tok,
                        2,
                        &format!(
                            "{area}'s file {how}: reach {a} through its face on `Whole`, or take a model-free item \
                             down into the frame (decision 6, test 5)"
                        ),
                    ));
                }
            }
        }
        // `#[path]` would read a module from outside its place: an area's from outside its folder, a frame file's
        // from the whole's.
        for k in 1..p.toks.len() {
            if !f.test[k] && p.is_p(k - 1, '[') && p.is_ident(k, "path") && p.is_p(k + 1, '=') {
                out.push(finding(
                    f,
                    k,
                    1,
                    "`#[path]` in the crate: the rule reads a module's area or level by its place; put the file in its \
                     folder",
                ));
            }
        }
        // Item 3: a frame file or another area's names an area, or reads its field of `areas`.
        if !whole {
            for (tok, a, how) in &named {
                if krate.areas.contains(a) && owner != Some(a.as_str()) {
                    out.push(finding(
                        f,
                        *tok,
                        3,
                        &format!(
                            "a file that is neither {a}'s nor the whole's {how}: call it through {a}'s face on `Whole` \
                             (shell/whole/{a}.rs), or take a model-free item down into the frame (decision 6, test 5)"
                        ),
                    ));
                }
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
        // Item 4: an area's face.
        if let Some(area) = f
            .rel
            .strip_prefix("shell/whole/")
            .and_then(|r| r.strip_suffix(".rs"))
            && krate.areas.contains(area)
        {
            face(&krate, f, area, &mut out);
        }
        // Item 9: no file but `shell.rs` and `shell/whole.rs` (its `Deref`) holds an `impl ShellModel`, at any depth,
        // by any name of the type, or a blanket `impl` bounded on it.
        if f.rel != "shell.rs" && f.rel != "shell/whole.rs" {
            for k in impls(p, &f.test) {
                let Some(imp) = impl_at(p, k) else { continue };
                if is_shell_model(&krate, f, &imp) {
                    out.push(finding(
                        f,
                        k,
                        9,
                        "`impl ShellModel` outside shell.rs: make its methods the whole's (`impl Whole`) or the frame's \
                         (`impl Frame`) where they stand; what needs the shell itself stands in shell.rs",
                    ));
                } else if blanket_on_shell_model(&krate, f, &imp) {
                    out.push(finding(
                        f,
                        k,
                        9,
                        "a blanket `impl` bounded on `ShellModel` gives the shell the trait's methods outside shell.rs: \
                         implement the trait for `Whole` or `Frame`, or write the methods there",
                    ));
                }
            }
        }
        // Items 5 and 6: the file's bindings, and the crate under another name.
        bindings_check(&krate, f, whole, &globbed, &mut out);
        for k in 0..p.toks.len() {
            if !f.test[k]
                && p.is_ident(k, "extern")
                && p.is_ident(k + 1, "crate")
                && p.is_ident(k + 2, "self")
            {
                out.push(finding(
                    f,
                    k,
                    6,
                    "`extern crate self` names the crate under another name: name its paths from `crate`",
                ));
            }
        }
        // Item 7: the methods of the four levels, from `impl` blocks at any depth.
        let forwards_here = f.rel == "shell/whole.rs" || f.rel.starts_with("shell/whole/");
        for k in impls(p, &f.test) {
            let Some(imp) = impl_at(p, k) else { continue };
            let crate_trait = imp
                .trait_name(p)
                .and_then(|t| krate.traits.get(&t).map(|fns| (t, fns)));
            if imp.is_blanket(p) {
                if let Some((t, fns)) = &crate_trait {
                    for name in fns.iter() {
                        blankets.push((f, k, name.clone(), t.clone()));
                    }
                }
                continue;
            }
            let Some(level) = level(&krate, f, &imp) else {
                continue;
            };
            match (imp.for_at, &crate_trait) {
                (None, _) => {
                    for fk in functions_in(p, &f.test, imp.open, imp.close) {
                        let name = text(p, fk + 1);
                        let forward = forwards_here
                            && level == "Whole"
                            && fn_parts(p, fk).is_some_and(|(_, body)| is_forward(p, body, &name));
                        kinds.entry(name).or_default().push((f, fk, level, forward));
                    }
                }
                (Some(_), Some((_, fns))) => {
                    for name in fns.iter() {
                        kinds.entry(name.clone()).or_default().push((f, k, level, false));
                    }
                }
                (Some(_), None) => {}
            }
        }
        // Item 8: `run_handler` after `.` or `::` outside the `run_handler!` macro's definition.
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
            // A `use` of the macro names its path, as does the macro called by it; a method cannot be either.
            if !f.test[k]
                && !inside
                && !f.in_use[k]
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
    for (f, k, name, t) in blankets {
        if kinds.contains_key(&name) {
            out.push(finding(
                f,
                k,
                7,
                &format!(
                    "a blanket `impl` of `{t}` gives every type `{name}`, which a level of the shell defines: rename \
                     one, or implement `{t}` for the types that need it"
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

    /// The area's station file with `drop_gone` a debug build's.
    const DEBUG_STATION: &str = "use super::State; use crate::shell::whole::Area;
         impl Area<State> {
             pub fn station_tab(&self, at: u8) -> u8 { at }
             #[cfg(debug_assertions)] pub(in crate::shell) fn drop_gone(&mut self) {}
         }";

    /// A forward of a debug build's function carries the same mark, and passes with it.
    #[test]
    fn a_forward_of_a_debug_builds_function_carries_its_mark() {
        let face = "use super::Whole; use crate::shell::plc;
             impl Whole {
                 pub fn station_tab(&self, at: u8) -> u8 { self.lens::<plc::State>().station_tab(at) }
                 #[cfg(debug_assertions)]
                 pub(in crate::shell) fn drop_gone(&mut self) { self.lens_mut::<plc::State>().drop_gone() }
             }";
        let found = run_with(&[
            ("shell/plc/station.rs", DEBUG_STATION),
            ("shell/whole/plc.rs", face),
        ]);
        assert_eq!(found, Vec::<String>::new());
        // Without the mark a release build has no `drop_gone` in the area and the forward calls itself; with a mark
        // its function does not have, a release build loses a function the area offers; another attribute is refused.
        let marked_alone = run_with(&[("shell/whole/plc.rs", face)]);
        let unmarked = run_with(&[("shell/plc/station.rs", DEBUG_STATION)]);
        let other = face.replace("#[cfg(debug_assertions)]", "#[inline]");
        let other = run_with(&[("shell/whole/plc.rs", &other)]);
        for (what, found) in [
            ("a mark its function lacks", marked_alone),
            ("no mark", unmarked),
            ("#[inline]", other),
        ] {
            assert!(
                found.iter().any(|v| v.ends_with("item 4)")),
                "{what}: no finding of item 4 in {found:#?}"
            );
        }
    }

    /// A shell module as the fixtures replace it: the shell's module lines with `extra`.
    const SHELL: &str = "mod frame; mod whole; mod getters; mod plc; mod outputs; pub struct ShellModel;";

    /// Each way round fails for its own item: the four forms amendment 5's review compiled past the first wording,
    /// the pilot's own four, the seven of the pilot's review and the two of its second.
    #[test]
    fn each_way_round_fails_for_its_own_item() {
        let private_use = format!("{SHELL} use plc::station::StationPart;");
        let private_fn = format!("{SHELL} use outputs::print::draw_valves_params;");
        /// What a case shows, the files it writes over the small crate, the item it fails.
        type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], u8);
        let cases: &[Case<'_>] = &[
            // The amendment's review.
            (
                "an alias of the whole carries an impl",
                &[(
                    "shell/plc/station/hub.rs",
                    "use crate::shell::whole::Whole as Hub; impl Hub { pub fn reach(&self) {} }",
                )],
                1,
            ),
            (
                "a blanket impl of a frame trait",
                &[(
                    "shell/plc/station/hub.rs",
                    "use crate::shell::whole::Whole as Hub; use std::ops::Deref;
                     impl<T: Deref<Target = Hub>> FrameTrait for T { fn reach(&self) {} }",
                )],
                1,
            ),
            (
                "a glob of the shell, then another area",
                &[("shell/plc/station/hub.rs", "use crate::shell::*; fn x() -> outputs::State { todo!() }")],
                2,
            ),
            (
                "the shell named through `{self as …}`",
                &[(
                    "shell/plc/station.rs",
                    "use super::super::{self as sh}; fn x() -> sh::outputs::State { todo!() }",
                )],
                2,
            ),
            // The pilot's own.
            (
                "a macro that writes the impl",
                &[(
                    "shell/plc/station/hub.rs",
                    "macro_rules! hub { () => { impl crate::shell::whole::Whole { fn reach(&self) {} } } } hub!();",
                )],
                1,
            ),
            (
                "another area's item through a frame file's re-export",
                &[
                    ("shell/plc/station/hub.rs", "fn x() -> crate::shell::getters::Job { todo!() }"),
                    ("shell/getters.rs", "pub(crate) use crate::shell::outputs::print::PrintJob as Job;"),
                ],
                2,
            ),
            (
                "the area named by a frame file through its glob of the shell",
                &[("shell/getters.rs", "use super::*; fn x() -> plc::State { todo!() }")],
                3,
            ),
            (
                "a forward with more in it than the call",
                &[(
                    "shell/whole/plc.rs",
                    "use super::Whole; use crate::shell::plc;
                     impl Whole {
                         pub fn station_tab(&self, at: u8) -> u8 { self.lens::<plc::State>().station_tab(at).max(0) }
                         pub(in crate::shell) fn drop_gone(&mut self) { self.lens_mut::<plc::State>().drop_gone() }
                     }",
                )],
                4,
            ),
            // The pilot's review. 1: a private `use` of the whole that a glob carries on.
            (
                "the whole's private use, through a frame file's glob",
                &[("shell.rs", &private_use), ("shell/getters.rs", "use super::*; fn x(p: StationPart) {}")],
                3,
            ),
            (
                "the whole's private use of another area's function, called from the area",
                &[("shell.rs", &private_fn), ("shell/plc/station/hub.rs", "fn x() { crate::shell::draw_valves_params() }")],
                2,
            ),
            ("the whole's private use that a glob below carries", &[("shell.rs", &private_use)], 5),
            // 2: the area's field of `areas`.
            (
                "a frame file reads plc's field",
                &[(
                    "shell/getters.rs",
                    "impl ShellModel { fn reset(&mut self) { self.areas.plc = Default::default(); } }",
                )],
                3,
            ),
            // 3: a `type` alias.
            (
                "a type alias of plc's state in the whole, used by a frame file",
                &[
                    ("shell/whole/alias.rs", "pub(crate) type X = super::super::plc::State;"),
                    ("shell/getters.rs", "use crate::shell::whole::alias::X; fn x(w: &Whole) { w.lens::<X>(); }"),
                ],
                3,
            ),
            (
                "a type alias of plc's state in the whole",
                &[("shell/whole/alias.rs", "pub(crate) type X = super::super::plc::State;")],
                5,
            ),
            (
                "a type alias of another area's state in plc",
                &[("shell/plc/station/hub.rs", "type O = crate::shell::outputs::State;")],
                2,
            ),
            (
                "an alias of the shell model in a frame file",
                &[("shell/getters.rs", "pub(crate) type Model = super::ShellModel;")],
                6,
            ),
            // 4: a path call of the handler.
            (
                "a path call of `Whole::run_handler`",
                &[("shell/getters.rs", "fn x(w: &mut Whole) { Whole::run_handler(w); }")],
                8,
            ),
            // 5: `#[path]`.
            (
                "a module of plc read from outside its folder",
                &[(
                    "shell/plc.rs",
                    "pub mod station; mod state; pub(crate) use state::State; #[path = \"../x.rs\"] mod x;",
                )],
                1,
            ),
            // 6: the crate under another name.
            (
                "the crate under another name",
                &[("shell/getters.rs", "extern crate self as vm; fn x() -> vm::shell::plc::State { todo!() }")],
                6,
            ),
            // 7: an `impl` below item level, and methods a trait brings.
            (
                "an impl inside a const in plc",
                &[(
                    "shell/plc/station/hub.rs",
                    "const _: () = { impl crate::shell::whole::Whole { fn reach(&self) {} } };",
                )],
                1,
            ),
            (
                "an impl inside a const of a frame file hides the frame's method",
                &[(
                    "shell/getters.rs",
                    "const _: () = { impl Whole { pub fn is_writable(&self) -> bool { false } } };",
                )],
                7,
            ),
            (
                "a trait of the crate gives the whole a method of the frame's name",
                &[(
                    "shell/getters.rs",
                    "trait Ask { fn is_writable(&self) -> bool { false } } impl Ask for Whole {}",
                )],
                7,
            ),
            (
                "a blanket impl of a trait of the crate gives every level a frame method's name",
                &[(
                    "shell/getters.rs",
                    "trait Ask { fn is_writable(&self) -> bool { false } } impl<T> Ask for T {}",
                )],
                7,
            ),
            // The review of the mend: a level named by its path, and every lens's methods.
            (
                "the whole named by its path hides the frame's method",
                &[(
                    "shell/getters.rs",
                    "impl crate::shell::whole::Whole { pub fn is_writable(&self) -> bool { false } }",
                )],
                7,
            ),
            (
                "a method of every lens hides the frame's",
                &[(
                    "shell/getters.rs",
                    "impl<S> crate::shell::whole::Area<S> { pub fn mode(&self) -> u8 { 1 } }",
                )],
                7,
            ),
        ];
        for (what, changes, item) in cases {
            let found = run_with(changes);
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
                "shell/whole/x.rs",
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
        // The macro called by its path is the macro, not the method.
        let by_path = run_with(&[(
            "shell/navigation.rs",
            "fn x(w: &mut Whole) { crate::shell::whole::run_handler!(w); }",
        )]);
        assert!(!by_path.iter().any(|v| v.ends_with("item 8)")), "{by_path:#?}");
    }

    /// Item 9: no file but `shell.rs` and `shell/whole.rs` holds an `impl ShellModel`, by any name of the type and at
    /// any depth: a frame file, a file outside the shell, a root module of the whole, a file of a root folder of the
    /// whole and a face fail, as does a blanket `impl` bounded on it, and `#[path]` outside the shell fails as in it;
    /// `shell/whole.rs`'s `Deref`, a blanket `impl` bounded on another type and test code stand.
    #[test]
    fn only_the_shell_module_holds_an_impl_of_the_shell_model() {
        let cases: [(&str, &str, u8); 14] = [
            ("shell/navigation.rs", "impl ShellModel { fn go(&self) {} }", 9),
            (
                "shell/navigation.rs",
                "impl super::ShellModel { fn go(&self) {} }",
                9,
            ),
            (
                "shell/navigation/deep.rs",
                "impl crate::shell::ShellModel { fn go(&self) {} }",
                9,
            ),
            (
                "shell/navigation/deep.rs",
                "use crate::shell::ShellModel as Model; impl Model { fn go(&self) {} }",
                9,
            ),
            (
                "shell/navigation.rs",
                "type Model = super::ShellModel; impl Model {}",
                9,
            ),
            (
                "shell/navigation.rs",
                "impl std::fmt::Debug for ShellModel { fn fmt(&self) {} }",
                9,
            ),
            (
                "shell/navigation.rs",
                "fn x() { const _: () = { impl ShellModel { fn go(&self) {} } }; }",
                9,
            ),
            ("tools.rs", "impl crate::shell::ShellModel { fn go(&self) {} }", 9),
            ("tools.rs", "#[path = \"shell/whole/tools.rs\"] mod tools;", 1),
            // The whole's files but the shell's module and `shell/whole.rs`.
            (
                "command_bar.rs",
                "impl crate::shell::ShellModel { fn go(&self) {} }",
                9,
            ),
            (
                "describe/lines.rs",
                "use crate::shell::ShellModel; impl ShellModel { fn go(&self) {} }",
                9,
            ),
            (
                "shell/whole/plc.rs",
                "use super::Whole; impl crate::shell::ShellModel { fn go(&self) {} }",
                9,
            ),
            // A blanket `impl` bounded on the shell model, in its generics or its `where` clause.
            (
                "shell/navigation.rs",
                "use std::ops::Deref; trait Ask { fn go(&self) {} } impl<T: Deref<Target = ShellModel>> Ask for T {}",
                9,
            ),
            (
                "tools.rs",
                "use crate::shell::ShellModel; trait Ask { fn go(&self) {} }
                 impl<T> Ask for T where T: std::ops::Deref<Target = ShellModel> {}",
                9,
            ),
        ];
        for (rel, text, item) in cases {
            let found = run_with(&[(rel, text)]);
            let tag = format!("item {item})");
            assert!(
                found.iter().any(|v| v.ends_with(&tag)),
                "{rel}: {text}: no finding of item {item} in {found:#?}"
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
                "#[cfg(test)] mod tests { impl super::ShellModel { fn go(&self) {} } }
                 trait Ask { fn go(&self) {} } impl<T: std::ops::Deref<Target = Frame>> Ask for T {}",
            ),
        ]);
        assert_eq!(allowed, Vec::<String>::new());
    }
}
