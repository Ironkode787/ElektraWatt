// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The command-names rule of `cargo xtask rules` (architecture C3, step 6): in the source of the programs that issue
//! commands, a command is made from its struct (`AnyCommand::of(&C { … })`, or the typed call that sends at once) or,
//! where a person's text is its members, named by its type (`AnyCommand::named::<C>(members)`); its name is never
//! written as text. So "who issues this command" is one reference search for `C`, and a misspelt name does not
//! compile. Driven by the `[command_names]` section of `ci/dep-rules.toml`.
//!
//! In the non-test source below `scope` (the three programs: `ew-api`, `ew`, the view model) these are findings:
//!
//! - an `AnyCommand::named::<C>(…)` call in a file the policy does not list as the bridge's (`[[command_names.bridge]]`):
//!   `named` is the one way a person's text reaches a command as members the engine reads and refuses, so the files
//!   that do it are few and listed, each with its reason; a listed file with no such call fails;
//! - an `AnyCommand { … }` struct expression, whatever its name (a literal, a constant, a variable, a `format!`): the
//!   name is read from the struct's `NAME` by `AnyCommand::of` and `AnyCommand::named`, never written by hand;
//! - a command's name as a string literal among the arguments of a call or the elements of a tuple beside a JSON
//!   value, a `json!` call, a `Value` or the `params` the site holds (`host_create("page.set_grid", json!({}))`,
//!   `("page.create", params)`): a command built from a name and JSON;
//! - a constant or static that holds a command's name as a literal (`const COMMAND: &str = "fields.set_many"`);
//! - a way round the rule: `AnyCommand` under another name (`use … as Cmd`), `AnyCommand` read from JSON text
//!   (`from_value::<AnyCommand>`, or `let c: AnyCommand = serde_json::from_value(…)`), a command's `name` set after
//!   `named` or `of` made it (`c.name = …`), a command's name as the `"cmd"` of a `json!` object, and `named` called
//!   through a generic parameter (`fn wrap<C>(…) { AnyCommand::named::<C>(…) }`, which hides the command's type from
//!   a search for it). `AnyCommand` has no `Default` (a doc test in `ew-commands` pins that), so no empty command can
//!   be filled in by assignment.
//!
//! The names are the `NAME` constants and the aliases that the commands declare in `names_in`, read from the source:
//! the rule keeps no list. A command named alone (`command_title("page.copy")`, `menu_item("layout.route")`, a
//! `match` arm, a comparison) is not a finding: the window names an action by the same word, and a title or a
//! comparison builds nothing; such a site uses the struct's `NAME` where there is a struct, by review.
//!
//! **What stays outside.** `[[command_names.edge]]` names, with its reason, each function (or file) where a command
//! is made from text on purpose: a script's or a command log's line, the palette's `command.run`, the one command a
//! card holds that could be any, a check's fix, and the constants that hold the IDs of the window's actions (an
//! action is named by an ID that is often a command's name), each named as `const NAME`. The IDs among the arguments of the calls
//! `action_calls` names (`act`, `aimed`, `menu_item`, …), also in a step of the list an offer takes, are no command made
//! from text. An entry that finds nothing fails, so the list shrinks with the code. `ew-checks` is outside the
//! scope: it stands below the commands, so a fix of a check names its command as text, data that is kept and run
//! later. Test code is outside it too: a test writes a command as a script would.
//!
//! **What the rule does not see.** A name made by `format!` or `concat!` and assembled into a tuple or a call is
//! seen only where it is a literal; a name carried through a variable from another file (`let name = other::NAME`)
//! is not a literal. The window's `json!({"cmd": …})` parameters of an action stand outside, as the action table does.
//! Four contrived ways round it are not seen either: `AnyCommand` under a `type` alias, `named` through the generic
//! parameter of an `impl<C>`, a `macro_rules!` that writes the call, and a check's `FixCommand { cmd: "…" }`.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::raw_read::{Parsed, Tk, exempt_mask, test_modules};

/// The policy file the section lives in (named by an entry that finds nothing).
const POLICY_FILE: &str = "ci/dep-rules.toml";

/// The `[command_names]` section of `ci/dep-rules.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    /// The source trees whose non-test files are scanned (workspace-relative, without a trailing slash).
    pub scope: Vec<String>,
    /// The source trees whose commands declare the names (`const NAME`, the aliases).
    pub names_in: Vec<String>,
    /// The functions where a command is made from text on purpose.
    #[serde(default)]
    pub edge: Vec<Edge>,
    /// The files that call `AnyCommand::named::<C>(members)`: the bridge for a person's text.
    #[serde(default)]
    pub bridge: Vec<Bridge>,
    /// The functions whose first argument is the ID of a window action (`act`, `dispatch`, `menu_item`, …): an action's
    /// ID is often a command's name, and is no command made from text.
    #[serde(default)]
    pub action_calls: Vec<String>,
}

/// One file of the bridge for a person's text.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bridge {
    /// The file, relative to the workspace root, with forward slashes.
    pub path: String,
    /// What person's text the file hands to a command, in one line.
    pub reason: String,
}

/// One function of the outer edge.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    /// The file, relative to the workspace root, with forward slashes.
    pub path: String,
    /// The function whose body may make a command from text; absent: every function of the file.
    pub function: Option<String>,
    /// Why the command is made from text here, in one line.
    pub reason: String,
}

impl Edge {
    fn place(&self) -> String {
        match &self.function {
            Some(function) => format!("`{function}` in `{}`", self.path),
            None => format!("`{}`", self.path),
        }
    }
}

/// One finding: a place in a file and what is wrong with it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Finding {
    path: String,
    line: usize,
    /// The innermost function around it (`<top level>` outside a function).
    function: String,
    message: String,
}

fn in_tree(path: &str, trees: &[String]) -> bool {
    path.ends_with(".rs")
        && trees
            .iter()
            .any(|t| path.strip_prefix(t.as_str()).is_some_and(|r| r.starts_with('/')))
}

/// The `.rs` files below `trees` that are not test code, as path and text.
fn source_files<'a>(files: &'a [(String, String)], trees: &[String]) -> Vec<&'a (String, String)> {
    let modules = test_modules(files);
    files
        .iter()
        .filter(|(path, _)| in_tree(path, trees) && !modules.contains(path) && !path.contains("/tests/"))
        .collect()
}

/// The command names and aliases the commands of `files` declare: `const NAME: &'static str = "…"`, the strings of
/// `with_aliases(&[…])` and of an `aliases: &[…]` member. Test code is left out.
pub(crate) fn command_names(files: &[(String, String)], trees: &[String]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for (_, text) in source_files(files, trees) {
        let p = Parsed::new(text);
        let exempt = exempt_mask(&p);
        for (i, &skip) in exempt.iter().enumerate() {
            if skip {
                continue;
            }
            // `const NAME: &'static str = "x";`
            if p.is_ident(i, "const") && p.is_ident(i + 1, "NAME") {
                if let Some(Tk::Str(s)) = (i + 2..(i + 10).min(p.toks.len()))
                    .map(|k| &p.toks[k].kind)
                    .find(|k| matches!(k, Tk::Str(_)))
                {
                    names.insert(s.clone());
                }
            }
            // `.with_aliases(&["a"])` and `aliases: &["a"]`
            let open = if p.is_ident(i, "with_aliases") && p.is_p(i + 1, '(') {
                Some(i + 1)
            } else if p.is_ident(i, "aliases")
                && p.is_p(i + 1, ':')
                && p.is_p(i + 2, '&')
                && p.is_p(i + 3, '[')
            {
                Some(i + 3)
            } else {
                None
            };
            if let Some(open) = open
                && let Some(close) = p.pair[open]
            {
                for k in open..close {
                    if let Tk::Str(s) = &p.toks[k].kind {
                        names.insert(s.clone());
                    }
                }
            }
        }
    }
    names
}

/// The findings of one file, and the lines of its `AnyCommand::named::<C>` calls.
fn scan(
    path: &str,
    text: &str,
    names: &BTreeSet<String>,
    action_calls: &BTreeSet<&str>,
) -> (Vec<Finding>, Vec<usize>) {
    let p = Parsed::new(text);
    let exempt = exempt_mask(&p);
    let n = p.toks.len();
    // The innermost bracket around each token.
    let mut around: Vec<Option<usize>> = vec![None; n];
    let mut stack: Vec<usize> = Vec::new();
    for (i, enclosing) in around.iter_mut().enumerate() {
        *enclosing = stack.last().copied();
        match p.toks[i].kind {
            Tk::Punct('(' | '[' | '{') => stack.push(i),
            Tk::Punct(')' | ']' | '}') => {
                stack.pop();
            }
            _ => {}
        }
    }
    // The function bodies, to name the function around a finding.
    let mut bodies: Vec<(usize, usize, String, Vec<String>)> = Vec::new();
    // The names of the generic parameters a function declares (`fn f<'a, C: Command>` gives `C`), not its bounds.
    let generics = |start: usize| -> Vec<String> {
        let mut names = Vec::new();
        if !p.is_p(start, '<') {
            return names;
        }
        let mut depth = 0usize;
        for j in start..n {
            match &p.toks[j].kind {
                Tk::Punct('<') => depth += 1,
                Tk::Punct('>') => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                Tk::Ident(w) if depth == 1 && (p.is_p(j - 1, '<') || p.is_p(j - 1, ',')) => {
                    names.push(w.clone())
                }
                _ => {}
            }
        }
        names
    };
    for k in 0..n {
        if !(p.is_ident(k, "fn") && p.ident(k + 1).is_some()) {
            continue;
        }
        let mut j = k + 2;
        while j < n && !p.is_p(j, '{') && !p.is_p(j, ';') {
            j = match p.toks[j].kind {
                Tk::Punct('(' | '[') => p.pair[j].map_or(n, |m| m + 1),
                _ => j + 1,
            };
        }
        if p.is_p(j, '{')
            && let (Some(close), Some(name)) = (p.pair[j], p.ident(k + 1))
        {
            bodies.push((j, close, name.to_owned(), generics(k + 2)));
        }
    }
    let innermost = |i: usize| {
        bodies
            .iter()
            .filter(|(open, close, _, _)| *open < i && i < *close)
            .min_by_key(|(open, close, _, _)| close - open)
    };
    let function =
        |i: usize| innermost(i).map_or_else(|| "<top level>".to_owned(), |(_, _, name, _)| name.clone());
    let is_name = |i: usize| matches!(&p.toks[i].kind, Tk::Str(s) if names.contains(s));
    // Whether the token `i` is an argument of a call of `action_calls`, directly or through tuples and lists.
    let in_action_call = |i: usize| {
        let mut bracket = around[i];
        while let Some(open) = bracket {
            match p.toks[open].kind {
                Tk::Punct('(') => {
                    if let Some(callee) = open.checked_sub(1).and_then(|k| p.ident(k)) {
                        return action_calls.contains(callee);
                    }
                }
                Tk::Punct('[') => {}
                _ => return false,
            }
            bracket = around[open];
        }
        false
    };
    let mut out = Vec::new();
    let mut reported: BTreeSet<usize> = BTreeSet::new();
    // `place` names what the finding stands in when it is not the function around it (a constant).
    let mut found = |i: usize, place: Option<String>, message: String| {
        out.push(Finding {
            path: path.to_owned(),
            line: p.line(i),
            function: place.unwrap_or_else(|| function(i)),
            message,
        });
    };
    for (i, &skip) in exempt.iter().enumerate() {
        if skip {
            continue;
        }
        // 1. A struct expression `AnyCommand { … }`.
        if p.is_ident(i, "AnyCommand") && p.is_p(i + 1, '{') {
            let mut first = i;
            while first >= 3
                && p.is_p(first - 1, ':')
                && p.is_p(first - 2, ':')
                && p.ident(first - 3).is_some()
            {
                first -= 3;
            }
            // A type position: `struct`, `impl`, `for`, `-> AnyCommand {` (the body of a function), and so on.
            let type_position = first > 0
                && (matches!(
                    p.ident(first - 1),
                    Some("struct" | "enum" | "impl" | "for" | "as" | "dyn" | "trait" | "type" | "where")
                ) || (p.is_p(first - 1, '>') && first >= 2 && p.is_p(first - 2, '-')));
            let Some(close) = p.pair[i + 1] else { continue };
            let pattern = p.is_p(close + 1, ':')
                || p.is_p(close + 1, '|')
                || p.is_ident(close + 1, "if")
                || p.is_ident(close + 1, "in")
                || (p.is_p(close + 1, '=') && !p.is_p(close + 2, '='));
            if type_position || pattern {
                continue;
            }
            let literal = (i + 2..close).find(|&k| is_name(k));
            if let Some(k) = literal {
                let Tk::Str(name) = &p.toks[k].kind else { continue };
                reported.insert(k);
                found(
                    i,
                    None,
                    format!(
                        "`AnyCommand {{ name: \"{name}\" … }}` writes a command's name as text: write the command's \
                         struct and `AnyCommand::of(&…)` (a person's text as its members: `AnyCommand::named::<C>(…)`)"
                    ),
                );
            } else {
                found(
                    i,
                    None,
                    "`AnyCommand { … }` is written by hand: write the command's struct and `AnyCommand::of(&…)`, or, \
                     for a person's text as its members, `AnyCommand::named::<C>(…)`"
                        .to_owned(),
                );
            }
        }
        // 1b. `AnyCommand as Other` (a `use` under another name hides every call from this rule).
        if p.is_ident(i, "AnyCommand") && p.is_ident(i + 1, "as") && p.ident(i + 2).is_some() {
            found(
                i,
                None,
                "`AnyCommand` is renamed with `as`: the rule reads the name `AnyCommand`; use it as it is"
                    .to_owned(),
            );
        }
        // 1c. `from_value::<AnyCommand>` and its like: a command made from the text of a file.
        if p.is_ident(i, "AnyCommand")
            && i >= 4
            && p.is_p(i - 1, '<')
            && p.is_p(i - 2, ':')
            && p.is_p(i - 3, ':')
            && p.ident(i - 4).is_some_and(|w| w.starts_with("from_"))
        {
            found(
                i,
                None,
                "an `AnyCommand` is read from JSON text: a command is made from its struct, or named by its type".to_owned(),
            );
        }
        // 1e. The same with its type by annotation: `let c: AnyCommand = serde_json::from_value(v)`, the initialiser's
        //     first call a `from_*`.
        if p.is_ident(i, "AnyCommand") && p.is_p(i + 1, '=') && !p.is_p(i + 2, '=') {
            let mut first = i;
            while first >= 3
                && p.is_p(first - 1, ':')
                && p.is_p(first - 2, ':')
                && p.ident(first - 3).is_some()
            {
                first -= 3;
            }
            let annotated = first >= 2 && p.is_p(first - 1, ':') && !p.is_p(first - 2, ':');
            let call = (i + 2..n)
                .take_while(|&k| !p.is_p(k, ';'))
                .find(|&k| p.is_p(k, '('));
            if annotated && call.is_some_and(|k| p.ident(k - 1).is_some_and(|w| w.starts_with("from_"))) {
                found(
                    i,
                    None,
                    "an `AnyCommand` is read from JSON text: a command is made from its struct, or named by its type"
                        .to_owned(),
                );
            }
        }
        // 1f. `c.name = …` where `c` was made by `AnyCommand::named` or `AnyCommand::of` in the same function: a
        //     command renamed by hand.
        if p.is_p(i, '.')
            && p.is_ident(i + 1, "name")
            && p.is_p(i + 2, '=')
            && !p.is_p(i + 3, '=')
            && let Some(var) = i.checked_sub(1).and_then(|k| p.ident(k))
            && let Some((open, _, _, _)) = innermost(i)
        {
            // Whether the statement from `from` to its `;` calls `AnyCommand::named` or `AnyCommand::of`.
            let made = |from: usize| {
                (from..n).take_while(|&m| !p.is_p(m, ';')).any(|m| {
                    p.is_ident(m, "AnyCommand") && {
                        let c = if p.is_p(m + 1, '>') { m + 2 } else { m + 1 };
                        p.is_p(c, ':')
                            && p.is_p(c + 1, ':')
                            && (p.is_ident(c + 2, "named") || p.is_ident(c + 2, "of"))
                    }
                })
            };
            let bound = (*open..i).any(|k| {
                let v = if p.is_ident(k + 1, "mut") { k + 2 } else { k + 1 };
                p.is_ident(k, "let") && p.is_ident(v, var) && made(v + 1)
            });
            if bound {
                found(
                    i,
                    None,
                    format!(
                        "`{var}.name` is set after the command was made: its name is its struct's `NAME`; make the \
                         command of the struct you mean"
                    ),
                );
            }
        }
    }
    let mut named_calls: Vec<usize> = Vec::new();
    for i in 0..n {
        // 4. `AnyCommand::named::<C>(…)`: its file must be one of the bridge's.
        if !exempt[i]
            && i >= 3
            && p.is_ident(i, "named")
            && p.is_p(i + 1, ':')
            && p.is_p(i + 2, ':')
            && p.is_p(i + 3, '<')
            && p.is_p(i - 1, ':')
            && p.is_p(i - 2, ':')
            && (p.is_ident(i - 3, "AnyCommand") || p.is_p(i - 3, '>'))
        {
            named_calls.push(p.line(i));
            // A command's type that is a generic parameter of the function around hides which command it is.
            if let Some(ty) = p.ident(i + 4)
                && innermost(i).is_some_and(|(_, _, _, g)| g.iter().any(|name| name == ty))
            {
                found(
                    i,
                    None,
                    format!(
                        "`AnyCommand::named::<{ty}>` names its command through a generic parameter: write the command's \
                         type at the call, so that a search for the command finds it"
                    ),
                );
            }
        }
        if exempt[i] || reported.contains(&i) || !is_name(i) {
            continue;
        }
        let Tk::Str(name) = &p.toks[i].kind else { continue };
        // An argument of a call that takes an action's ID (`act("page.set_grid", …)`, `aimed("page.set_grid", json!({}))`,
        // a step `("page.set_grid", json!({}))` in the list an offer takes) names an action: the first call around
        // it, through tuples and lists, is one of `action_calls`.
        if in_action_call(i) {
            continue;
        }
        // 1d. A command's name as the `"cmd"` of a JSON object (`json!({"cmd": "page.set_grid", …})`).
        if p.is_p(i.wrapping_sub(1), ':')
            && matches!(p.toks.get(i.wrapping_sub(2)).map(|t| &t.kind), Some(Tk::Str(key)) if key == "cmd")
        {
            found(
                i,
                None,
                format!(
                    "`\"{name}\"` is the `\"cmd\"` of a JSON object: write the command's struct (a script's line is read by the command log)"
                ),
            );
            continue;
        }
        // 2. A name among the arguments of a call or the elements of a tuple, beside a JSON value: a `json!` call, a
        //    `Value` or the `params` the site holds (a command built from a name and JSON).
        let element = (p.is_p(i.wrapping_sub(1), '(') || p.is_p(i.wrapping_sub(1), ','))
            && (p.is_p(i + 1, ',') || p.is_p(i + 1, ')'));
        if element
            && let Some(open) = around[i].filter(|&o| p.is_p(o, '('))
            && let Some(close) = p.pair[open]
            && (open + 1..close).any(|k| {
                p.is_ident(k, "Value")
                    || p.is_ident(k, "params")
                    || (p.is_ident(k, "json") && p.is_p(k + 1, '!'))
            })
        {
            found(
                i,
                None,
                format!(
                    "`\"{name}\"` names a command beside a JSON value: write the command's struct (its `NAME` where \
                     only the name is wanted)"
                ),
            );
            continue;
        }
        // 3. A constant or a static that holds a name.
        // Back over the groups already closed to the `;` that ends the item before, or the `const` or `static` that
        // starts this one (its initialiser may be a list: the groups it stands in are not left).
        let mut k = i;
        let mut depth = 0usize;
        while k > 0 {
            k -= 1;
            match p.toks[k].kind {
                Tk::Punct(')' | ']' | '}') => depth += 1,
                Tk::Punct('(' | '[' | '{') => depth = depth.saturating_sub(1),
                Tk::Punct(';') if depth == 0 => break,
                Tk::Ident(ref w) if depth == 0 && (w == "const" || w == "static") => {
                    let item_position = k == 0
                        || p.is_p(k - 1, ';')
                        || p.is_p(k - 1, '}')
                        || p.is_p(k - 1, '{')
                        || p.is_p(k - 1, ']')
                        || p.is_p(k - 1, ')')
                        || p.is_ident(k - 1, "pub");
                    if item_position && p.ident(k + 1).is_some_and(|w| w != "fn") {
                        found(
                            i,
                            p.ident(k + 1).map(|constant| format!("const {constant}")),
                            format!(
                                "a constant holds the command name `\"{name}\"`: use the struct's `NAME` \
                                 (`<C as Command>::NAME`)"
                            ),
                        );
                    }
                    break;
                }
                _ => {}
            }
        }
    }
    (out, named_calls)
}

/// The violations of the rule: `files` are every file of the repository (path and bytes), `policy` the
/// `[command_names]` section.
pub(crate) fn check(files: &[(String, Vec<u8>)], policy: &Policy) -> Vec<String> {
    let rs: Vec<(String, String)> = files
        .iter()
        .filter(|(path, _)| path.ends_with(".rs"))
        .map(|(path, bytes)| (path.clone(), String::from_utf8_lossy(bytes).into_owned()))
        .collect();
    let names = command_names(&rs, &policy.names_in);
    let action_calls: BTreeSet<&str> = policy.action_calls.iter().map(String::as_str).collect();
    let mut findings: Vec<Finding> = Vec::new();
    let mut bridge_used: BTreeSet<&str> = BTreeSet::new();
    for (path, text) in source_files(&rs, &policy.scope) {
        let (found, named_calls) = scan(path, text, &names, &action_calls);
        findings.extend(found);
        match policy.bridge.iter().find(|b| b.path == *path) {
            Some(b) if !named_calls.is_empty() => {
                bridge_used.insert(b.path.as_str());
            }
            Some(_) => {}
            None => {
                for line in named_calls {
                    findings.push(Finding {
                        path: path.clone(),
                        line,
                        function: "<named>".to_owned(),
                        message: "`AnyCommand::named::<C>` is the bridge for a person's text and this file is not one of \
                                  its files: write the command's struct (the values are the program's), or list the file \
                                  under `[[command_names.bridge]]` with its reason"
                            .to_owned(),
                    });
                }
            }
        }
    }
    // The outer edge: a finding in a listed function is no finding; a listed function that has none is stale.
    let mut used: BTreeMap<usize, usize> = BTreeMap::new();
    let mut out: Vec<String> = Vec::new();
    findings.retain(|f| {
        let edge = policy.edge.iter().position(|e| {
            e.path == f.path && e.function.as_ref().is_none_or(|function| *function == f.function)
        });
        match edge {
            Some(k) => {
                *used.entry(k).or_default() += 1;
                false
            }
            None => true,
        }
    });
    findings.sort();
    findings.dedup();
    out.extend(
        findings
            .iter()
            .map(|f| format!("{}:{}: in `{}`: {}", f.path, f.line, f.function, f.message)),
    );
    for b in &policy.bridge {
        if b.reason.trim().is_empty() {
            out.push(format!(
                "{POLICY_FILE}:1: the bridge entry for `{}` has no reason",
                b.path
            ));
        }
        if !bridge_used.contains(b.path.as_str()) {
            out.push(format!(
                "{POLICY_FILE}:1: stale bridge entry: `{}` calls no `AnyCommand::named::<C>`; remove it",
                b.path
            ));
        }
    }
    for (k, e) in policy.edge.iter().enumerate() {
        if e.reason.trim().is_empty() {
            out.push(format!(
                "{POLICY_FILE}:1: the outer-edge entry for {} has no reason",
                e.place()
            ));
        }
        if !used.contains_key(&k) {
            out.push(format!(
                "{POLICY_FILE}:1: stale outer-edge entry: {} makes no command from text; remove it",
                e.place()
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMANDS: &str = r#"
        impl Command for SetPageGrid { const NAME: &'static str = "page.set_grid"; }
        impl Command for PlaceSymbol { const NAME: &'static str = "device.place"; fn meta() -> M { M::edit(Self::NAME).with_aliases(&["symbol.place"]) } }
        impl Command for Other { const NAME: &'static str = "other.thing"; }
        #[cfg(test)] mod tests { const NAME: &str = "test.only"; }
    "#;

    fn policy(edge: &str) -> Policy {
        toml::from_str(&format!(
            "scope = [\"crates/app/src\"]\nnames_in = [\"crates/cmds/src\"]\n{edge}"
        ))
        .expect("test policy parses")
    }

    fn run(app: &str, edge: &str) -> Vec<String> {
        let files = vec![
            ("crates/cmds/src/lib.rs".to_owned(), COMMANDS.as_bytes().to_vec()),
            ("crates/app/src/lib.rs".to_owned(), app.as_bytes().to_vec()),
        ];
        check(&files, &policy(edge))
    }

    /// The names come from the `NAME` constants and the aliases, test code left out.
    #[test]
    fn the_names_are_read_from_the_commands_source() {
        let files = vec![("crates/cmds/src/lib.rs".to_owned(), COMMANDS.to_owned())];
        let names = command_names(&files, &["crates/cmds/src".to_owned()]);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        assert_eq!(
            names,
            ["device.place", "other.thing", "page.set_grid", "symbol.place"]
        );
    }

    /// A struct expression `AnyCommand { … }` is a finding with a literal name, a constant, a variable; a pattern, a
    /// type, an `impl` and `AnyCommand::of` are not.
    #[test]
    fn a_hand_made_any_command_is_found() {
        let v = run(
            "fn a() { let c = AnyCommand { name: \"page.set_grid\".into(), params }; }\n\
             fn b() { let c = ew_api::AnyCommand { name: name.into(), params }; }\n\
             fn c(x: AnyCommand) { let AnyCommand { name, params } = x; }\n\
             fn d() -> AnyCommand { AnyCommand::of(&SetPageGrid {}).unwrap() }\n\
             impl From<X> for AnyCommand { fn from(x: X) -> AnyCommand { AnyCommand::named::<Other>(v) } }\n\
             fn e(x: AnyCommand) { match x { AnyCommand { name, .. } if name == y => {} _ => {} } }\n",
            "[[bridge]]\npath = \"crates/app/src/lib.rs\"\nreason = \"the fixture's named call\"\n",
        );
        let lines: Vec<&str> = v.iter().map(|s| s.split(": ").next().unwrap()).collect();
        assert_eq!(
            lines,
            ["crates/app/src/lib.rs:1", "crates/app/src/lib.rs:2"],
            "{v:?}"
        );
        assert!(
            v[0].contains("`AnyCommand { name: \"page.set_grid\" … }`"),
            "{}",
            v[0]
        );
    }

    /// A name beside other values in a call or a tuple is a finding (a call of `host_create("page.set_grid",
    /// json!({}))`), a name alone, in a list or in a comparison is not; a constant that holds one is.
    #[test]
    fn a_name_beside_a_value_and_a_constant_are_found() {
        let v = run(
            "fn a() { host_create(\"page.set_grid\", json!({})); }\n\
             fn b() { let t = (\"symbol.place\", params); }\n\
             fn c() { command_title(\"page.set_grid\"); let l = [\"page.set_grid\"]; if n == \"other.thing\" {} }\n\
             const COMMAND: &str = \"other.thing\";\n\
             fn d() { let s = \"not.a.command\"; f(\"x\", s); }\n",
            "",
        );
        let lines: Vec<&str> = v.iter().map(|s| s.split(": ").next().unwrap()).collect();
        assert_eq!(
            lines,
            [
                "crates/app/src/lib.rs:1",
                "crates/app/src/lib.rs:2",
                "crates/app/src/lib.rs:4"
            ],
            "{v:?}"
        );
    }

    /// `AnyCommand::named::<C>` is found in a file the bridge does not list; a listed file is not a finding, a listed
    /// file without such a call is stale, an entry without a reason fails, and test code is outside.
    #[test]
    fn named_is_the_bridges_and_its_files_are_listed() {
        let app = "fn a() { let c = AnyCommand::named::<SetPageGrid>(json!({})); }\n\
                   fn b() { let d = ew_api::AnyCommand::named :: < Other >(m); let e = Foo::named::<X>(1); }\n\
                   #[cfg(test)] mod tests { fn t() { let c = AnyCommand::named::<SetPageGrid>(json!({})); } }\n";
        let v = run(app, "");
        let lines: Vec<&str> = v.iter().map(|s| s.split(": ").next().unwrap()).collect();
        assert_eq!(
            lines,
            ["crates/app/src/lib.rs:1", "crates/app/src/lib.rs:2"],
            "{v:?}"
        );
        assert!(v[0].contains("not one of its files"), "{}", v[0]);
        let listed = "[[bridge]]\npath = \"crates/app/src/lib.rs\"\nreason = \"a form's text\"\n";
        assert!(run(app, listed).is_empty(), "{:?}", run(app, listed));
        let stale = "[[bridge]]\npath = \"crates/app/src/lib.rs\"\nreason = \"x\"\n\
                     [[bridge]]\npath = \"crates/app/src/gone.rs\"\nreason = \"\"\n";
        let v = run(app, stale);
        assert!(
            v.iter()
                .any(|m| m.contains("stale bridge entry: `crates/app/src/gone.rs`")),
            "{v:?}"
        );
        assert!(v.iter().any(|m| m.contains("has no reason")), "{v:?}");
    }

    /// An argument of a call the policy names as taking an action's ID, also in a step of the list an offer takes, is no
    /// command made from text; one of another call, or inside the body of a closure of the action, is.
    #[test]
    fn an_action_id_is_no_command_made_from_text() {
        let app = "fn a() { act(\"page.set_grid\", json!({})); other(\"page.set_grid\", json!({})); }\n\
                   fn b() { act(\"x\", |s| s.other(\"page.set_grid\", json!({}))); }\n\
                   fn c() { act(vec![(\"page.set_grid\", json!({}))]); }\n";
        let none = run(app, "");
        assert_eq!(none.len(), 3, "{none:?}");
        let files = vec![
            ("crates/cmds/src/lib.rs".to_owned(), COMMANDS.as_bytes().to_vec()),
            ("crates/app/src/lib.rs".to_owned(), app.as_bytes().to_vec()),
        ];
        let named: Policy = toml::from_str(
            "scope = [\"crates/app/src\"]\nnames_in = [\"crates/cmds/src\"]\naction_calls = [\"act\"]\n",
        )
        .expect("test policy parses");
        let v = check(&files, &named);
        assert_eq!(v.len(), 2, "{v:?}");
        assert!(v[0].starts_with("crates/app/src/lib.rs:1: in `a`"), "{}", v[0]);
        assert!(v[1].starts_with("crates/app/src/lib.rs:2: in `b`"), "{}", v[1]);
    }

    /// The ways round the rule are findings: `AnyCommand` under another name, one read from JSON, a name as the
    /// `"cmd"` of a JSON object, `named` called through a generic parameter; a qualified `<AnyCommand>::named` is a
    /// `named` call like the others, and one outside the bridge's files is a finding.
    #[test]
    fn the_ways_round_the_rule_are_found() {
        let app = "use ew_api::AnyCommand as Cmd;\n\
                   fn a() { let c = serde_json::from_value::<AnyCommand>(v); }\n\
                   fn b() { let v = json!({\"cmd\": \"page.set_grid\", \"params\": {}}); }\n\
                   fn c() { let c = <AnyCommand>::named::<SetPageGrid>(v); }\n\
                   fn d<C: Command>(v: Value) -> AnyCommand { AnyCommand::named::<C>(v) }\n\
                   fn e<T: Into<Other>>(v: Value) { AnyCommand::named::<Other>(v); }\n";
        let listed = "[[bridge]]\npath = \"crates/app/src/lib.rs\"\nreason = \"the fixture's named calls\"\n";
        let v = run(app, listed);
        let lines: Vec<&str> = v.iter().map(|s| s.split(": ").next().unwrap()).collect();
        assert_eq!(
            lines,
            [
                "crates/app/src/lib.rs:1",
                "crates/app/src/lib.rs:2",
                "crates/app/src/lib.rs:3",
                "crates/app/src/lib.rs:5"
            ],
            "{v:?}"
        );
        assert!(v[3].contains("through a generic parameter"), "{}", v[3]);
        let v = run("fn c() { let c = <AnyCommand>::named::<SetPageGrid>(v); }\n", "");
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(v[0].contains("not one of its files"), "{}", v[0]);
    }

    /// An `AnyCommand` read from JSON with its type by annotation, and a command's `name` set after `named` or `of`
    /// made it, are found; a `from_*` inside the initialiser's call, a `name` set on another value and a comparison
    /// are not.
    #[test]
    fn a_command_read_by_annotation_and_one_renamed_are_found() {
        let app = "fn a() { let c: AnyCommand = serde_json::from_value(v)?; }\n\
                   fn b() { let c: ew_api::AnyCommand = serde_json::from_str(&t).unwrap(); }\n\
                   fn c() { let c: AnyCommand = AnyCommand::of(&C::from_parts(x)).unwrap(); }\n\
                   fn d() { let mut c = AnyCommand::named::<SetPageGrid>(v); c.name = n.into(); }\n\
                   fn e() { let mut c = ew_api::AnyCommand::of(&SetPageGrid {})?; c.name = n; }\n\
                   fn f() { let mut row = Row::default(); row.name = n; if c.name == n {} }\n";
        let listed = "[[bridge]]\npath = \"crates/app/src/lib.rs\"\nreason = \"the fixture's named call\"\n";
        let v = run(app, listed);
        let lines: Vec<&str> = v.iter().map(|s| s.split(": ").next().unwrap()).collect();
        assert_eq!(
            lines,
            [
                "crates/app/src/lib.rs:1",
                "crates/app/src/lib.rs:2",
                "crates/app/src/lib.rs:4",
                "crates/app/src/lib.rs:5"
            ],
            "{v:?}"
        );
        assert!(v[0].contains("read from JSON text"), "{}", v[0]);
        assert!(
            v[2].contains("`c.name` is set after the command was made"),
            "{}",
            v[2]
        );
    }

    /// An outer-edge entry names a constant as `const NAME` and exempts that one alone, not every constant of the file.
    #[test]
    fn an_edge_names_a_constant_and_exempts_that_one_alone() {
        let app = "const SPLIT: &[&str] = &[\"page.set_grid\"];\nconst OTHER: &str = \"other.thing\";\n";
        let edge = "[[edge]]\npath = \"crates/app/src/lib.rs\"\nfunction = \"const SPLIT\"\nreason = \"action IDs\"\n";
        let v = run(app, edge);
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(v[0].contains("in `const OTHER`"), "{}", v[0]);
    }

    /// Test code is outside the rule; a listed function is exempt, an entry that finds nothing or has no reason fails.
    #[test]
    fn test_code_and_the_outer_edge_are_outside_and_a_stale_entry_fails() {
        let app = "fn run_line() { let c = AnyCommand { name, params }; }\n\
                   fn other() { let c = AnyCommand { name, params }; }\n\
                   #[cfg(test)] mod tests { fn t() { let c = AnyCommand { name: \"page.set_grid\".into(), params }; } }\n";
        let edge = "[[edge]]\npath = \"crates/app/src/lib.rs\"\nfunction = \"run_line\"\nreason = \"a script's line\"\n";
        let v = run(app, edge);
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(v[0].contains("in `other`"), "{}", v[0]);
        let stale = "[[edge]]\npath = \"crates/app/src/lib.rs\"\nfunction = \"gone\"\nreason = \"x\"\n\
                     [[edge]]\npath = \"crates/app/src/lib.rs\"\nfunction = \"run_line\"\nreason = \"\"\n";
        let v = run(app, stale);
        assert!(
            v.iter().any(|m| m.contains("stale outer-edge entry: `gone`")),
            "{v:?}"
        );
        assert!(v.iter().any(|m| m.contains("has no reason")), "{v:?}");
    }
}
