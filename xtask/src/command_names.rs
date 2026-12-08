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
//! - a constant or static that holds a command's name as a literal (`const COMMAND: &str = "fields.set_many"`).
//!
//! The names are the `NAME` constants and the aliases that the commands declare in `names_in`, read from the source:
//! the rule keeps no list. A command named alone (`command_title("page.copy")`, `menu_item("layout.route")`, a
//! `match` arm, a comparison) is not a finding: the window names an action by the same word, and a title or a
//! comparison builds nothing; such a site uses the struct's `NAME` where there is a struct, by review.
//!
//! **What stays outside.** `[[command_names.edge]]` names, with its reason, each function (or file) where a command
//! is made from text on purpose: a script's or a command log's line, the palette's `command.run`, the one command a
//! card holds that could be any, a check's fix, and the constants at the top of a file that hold the IDs of the window's
//! actions (an action is named by an ID that is often a command's name). The IDs among the arguments of the calls
//! `action_calls` names (`act`, `aimed`, `menu_item`, …), also in a step of the list an offer takes, are no command made
//! from text. An entry that finds nothing fails, so the list shrinks with the code. `ew-checks` is outside the
//! scope: it stands below the commands, so a fix of a check names its command as text, data that is kept and run
//! later. Test code is outside it too: a test writes a command as a script would.
//!
//! **What the rule does not see.** A name made by `format!` or `concat!` and assembled into a tuple or a call is
//! seen only where it is a literal; a name carried through a variable from another file (`let name = other::NAME`)
//! is not a literal, and an `AnyCommand` made through `serde_json::from_value` (reading a file's text) is not a
//! struct expression. The window's `json!({"cmd": …})` parameters of an action stand outside, as the action table does.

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
    let mut bodies: Vec<(usize, usize, String)> = Vec::new();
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
            bodies.push((j, close, name.to_owned()));
        }
    }
    let function = |i: usize| {
        bodies
            .iter()
            .filter(|(open, close, _)| *open < i && i < *close)
            .min_by_key(|(open, close, _)| close - open)
            .map_or_else(|| "<top level>".to_owned(), |(_, _, name)| name.clone())
    };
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
    let mut found = |i: usize, message: String| {
        out.push(Finding {
            path: path.to_owned(),
            line: p.line(i),
            function: function(i),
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
                    format!(
                        "`AnyCommand {{ name: \"{name}\" … }}` writes a command's name as text: write the command's \
                         struct and `AnyCommand::of(&…)` (a person's text as its members: `AnyCommand::named::<C>(…)`)"
                    ),
                );
            } else {
                found(
                    i,
                    "`AnyCommand { … }` is written by hand: write the command's struct and `AnyCommand::of(&…)`, or, \
                     for a person's text as its members, `AnyCommand::named::<C>(…)`"
                        .to_owned(),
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
            && p.is_ident(i - 3, "AnyCommand")
        {
            named_calls.push(p.line(i));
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
