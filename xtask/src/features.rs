// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The feature rule of `cargo xtask rules`, driven by `[[banned_features]]`, `banned_crates` and
//! `[[required_features]]` in `ci/dep-rules.toml`.
//!
//! The shipped binaries' resolved graph (`cargo tree -e normal,build` over every workspace package with a binary
//! target) must hold no banned crate and no banned feature (doc 18 CI-R-09, the graph half), whoever enables it: a
//! manifest of the workspace, a feature that forwards it, or a third-party crate.
//!
//! `[[required_features]]` is the opposite rule over the resolved graph: a feature that must stay enabled when
//! its crate is in the build (`wgpu-hal/gles`, which gives `wayland-sys` its `dlopen`), so that no build script
//! probes `pkg-config` for a system library.

use std::collections::BTreeMap;

use serde::Deserialize;

/// A feature that no shipped binary may enable.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BannedFeature {
    /// The crate that owns the feature.
    #[serde(rename = "crate")]
    pub krate: String,
    /// The banned feature.
    pub feature: String,
}

/// A feature that must stay enabled somewhere in the resolved dependency graph whenever the crate is in it.
///
/// For a feature that keeps the build free of a system library: without `wgpu-hal/gles`, `wayland-sys` loses
/// its `dlopen` feature and its build script probes `pkg-config` for libwayland (no system package on any CI image).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequiredFeature {
    /// The crate that owns the feature.
    #[serde(rename = "crate")]
    pub krate: String,
    /// The feature that must be enabled.
    pub feature: String,
    /// Why, in one line (printed with the violation).
    pub reason: String,
}

/// A package of the resolved graph with the features cargo enabled on it (unified over all targets).
#[derive(Debug, Clone)]
pub struct Resolved {
    /// Package name.
    pub name: String,
    /// The enabled features.
    pub features: Vec<String>,
}

/// The resolved packages of `cargo metadata` output (empty without a resolve).
pub fn resolved_from_metadata(metadata: &cargo_metadata::Metadata) -> Vec<Resolved> {
    let Some(resolve) = &metadata.resolve else {
        return Vec::new();
    };
    resolve
        .nodes
        .iter()
        .filter_map(|n| {
            let p = metadata.packages.iter().find(|p| p.id == n.id)?;
            Some(Resolved {
                name: p.name.to_string(),
                features: n.features.iter().map(ToString::to_string).collect(),
            })
        })
        .collect()
}

/// The violations of the required features: a crate of the graph that lacks one. A crate that is not in the
/// graph at all is not a violation (the rule only guards builds that contain it).
pub fn check_required(required: &[RequiredFeature], resolved: &[Resolved]) -> Vec<String> {
    let mut v = Vec::new();
    for r in required {
        for p in resolved.iter().filter(|p| p.name == r.krate) {
            if !p.features.contains(&r.feature) {
                v.push(format!(
                    "required feature: `{}` is in the build without its feature `{}`: {}",
                    r.krate, r.feature, r.reason
                ));
            }
        }
    }
    v.sort();
    v.dedup();
    v
}

/// The violations of the shipping graph (doc 18 CI-R-09, the graph half): a banned crate or a banned feature in the
/// resolved graph of the shipped binaries (`cargo tree -e normal,build`). `graph` maps each package name to its
/// enabled features.
pub fn check_shipping(
    rules: &Rules<'_>,
    graph: &BTreeMap<String, std::collections::BTreeSet<String>>,
    roots: &str,
) -> Vec<String> {
    let mut v = Vec::new();
    for krate in rules.crates.iter().filter(|c| graph.contains_key(*c)) {
        v.push(format!(
            "shipping graph: `{krate}` is in the build of {roots}; it may only be a dev-dependency (18 CI-R-09)"
        ));
    }
    for ban in rules.features {
        if graph.get(&ban.krate).is_some_and(|fs| fs.contains(&ban.feature)) {
            v.push(format!(
                "shipping graph: `{}/{}` is enabled in the build of {roots}; it is test-only (18 CI-R-09)",
                ban.krate, ban.feature
            ));
        }
    }
    v.sort();
    v
}

/// The arguments of [`shipping_graph`]'s `cargo tree` call over `packages`: every target (`--target all`), normal
/// and build edges, one `<package>|<features>` line per package.
fn shipping_graph_args(packages: &[&str]) -> Vec<String> {
    let mut args: Vec<String> = ["tree", "--locked", "--target", "all"]
        .map(str::to_owned)
        .to_vec();
    for p in packages {
        args.extend(["-p".to_owned(), (*p).to_owned()]);
    }
    args.extend(["-e", "normal,build", "--prefix", "none", "--format", "{p}|{f}"].map(str::to_owned));
    args
}

/// The resolved graph of the shipped binaries for every target (`cargo tree --target all -e normal,build` over
/// `packages`: a platform-gated dependency counts too), as a map
/// of package name to its enabled features.
pub fn shipping_graph(
    root: &std::path::Path,
    packages: &[&str],
) -> anyhow::Result<BTreeMap<String, std::collections::BTreeSet<String>>> {
    let mut cmd = std::process::Command::new(crate::cargo());
    cmd.current_dir(root).args(shipping_graph_args(packages));
    let output = cmd
        .output()
        .map_err(|e| anyhow::anyhow!("running `cargo tree`: {e}"))?;
    if !output.status.success() {
        anyhow::bail!(
            "`cargo tree` failed ({}):\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(parse_tree(&String::from_utf8_lossy(&output.stdout)))
}

/// Parses `cargo tree --prefix none --format "{p}|{f}"` lines into package name → enabled features.
pub(crate) fn parse_tree(stdout: &str) -> BTreeMap<String, std::collections::BTreeSet<String>> {
    let mut graph = BTreeMap::<String, std::collections::BTreeSet<String>>::new();
    for line in stdout.lines() {
        let Some((package, features)) = line.split_once('|') else {
            continue;
        };
        let Some(name) = package.split_whitespace().next() else {
            continue;
        };
        graph.entry(name.to_owned()).or_default().extend(
            features
                .split(',')
                .map(str::trim)
                .filter(|f| !f.is_empty())
                .map(str::to_owned),
        );
    }
    graph
}

/// The policy of the check, borrowed from `ci/dep-rules.toml`.
pub struct Rules<'a> {
    /// Banned features.
    pub features: &'a [BannedFeature],
    /// Crates that may only appear as dev-dependencies.
    pub crates: &'a [String],
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ban(krate: &str, feature: &str) -> BannedFeature {
        BannedFeature {
            krate: krate.into(),
            feature: feature.into(),
        }
    }

    /// The shipping graph's `cargo tree` covers every target (`--target all`) and no dev edge.
    #[test]
    fn the_shipping_graph_command_covers_every_target() {
        assert_eq!(
            shipping_graph_args(&["elektrawatt", "ew"]),
            [
                "tree",
                "--locked",
                "--target",
                "all",
                "-p",
                "elektrawatt",
                "-p",
                "ew",
                "-e",
                "normal,build",
                "--prefix",
                "none",
                "--format",
                "{p}|{f}",
            ]
        );
    }

    #[test]
    fn shipping_graph_with_a_test_only_crate_or_feature_fails() {
        let bans = vec![ban("ew-commands", "testkit"), ban("rhai", "unchecked")];
        let crates = vec!["ew-testids".to_owned()];
        let rules = Rules {
            features: &bans,
            crates: &crates,
        };
        let graph = parse_tree(
            "ew-commands v0.1.0 (/w/crates/ew-commands)|\n\
             ew-model v0.1.0 (/w/crates/ew-model)|raw-read\n\
             regex v1.13.1|std\n",
        );
        assert_eq!(check_shipping(&rules, &graph, "app"), Vec::<String>::new());
        let graph = parse_tree(
            "ew-commands v0.1.0 (/w/crates/ew-commands)|default,testkit\n\
             ew-testids v0.1.0 (/w/crates/ew-testids)|\n",
        );
        assert_eq!(
            check_shipping(&rules, &graph, "app"),
            [
                "shipping graph: `ew-commands/testkit` is enabled in the build of app; it is test-only (18 CI-R-09)",
                "shipping graph: `ew-testids` is in the build of app; it may only be a dev-dependency (18 CI-R-09)",
            ]
        );
    }

    fn resolved(name: &str, features: &[&str]) -> Resolved {
        Resolved {
            name: name.to_owned(),
            features: features.iter().map(|f| (*f).to_owned()).collect(),
        }
    }

    /// The clipboard of the desktop, target by target: `--target all` and the workspace's own graph, which the
    /// repository rules read, can hold a feature that one shipped build lacks.
    #[test]
    fn the_desktop_shipping_graph_enables_the_native_clipboard() {
        let root = crate::workspace_root();
        for target in ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"] {
            let args = shipping_graph_args(&["elektrawatt"]);
            let output = std::process::Command::new(crate::cargo())
                .current_dir(&root)
                .args(args.iter().map(|a| if a == "all" { target } else { a }))
                .output()
                .expect("cargo tree runs");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(output.status.success(), "{target}: {stderr}");
            let graph = parse_tree(&String::from_utf8_lossy(&output.stdout));
            let has = |krate: &str, feature: &str| graph.get(krate).is_some_and(|fs| fs.contains(feature));
            let linux = target
                .contains("linux")
                .then_some(("egui-winit", "smithay-clipboard"));
            for (krate, feature) in [
                ("eframe", "clipboard"),
                ("egui-winit", "clipboard"),
                ("egui-winit", "arboard"),
            ]
            .into_iter()
            .chain(linux)
            {
                assert!(has(krate, feature), "{target} lacks {krate}/{feature}");
            }
            for feature in ["default_fonts", "glow", "persistence"] {
                assert!(!has("eframe", feature), "{target} has eframe/{feature}");
            }
        }
    }

    fn required(krate: &str, feature: &str) -> RequiredFeature {
        RequiredFeature {
            krate: krate.to_owned(),
            feature: feature.to_owned(),
            reason: "no pkg-config".to_owned(),
        }
    }

    #[test]
    fn a_required_feature_must_be_on_when_the_crate_is_in_the_graph() {
        let rules = [required("wayland-sys", "dlopen")];
        assert!(check_required(&rules, &[resolved("wayland-sys", &["client", "dlopen"])]).is_empty());
        // The crate is not in the graph: nothing to guard.
        assert!(check_required(&rules, &[resolved("other", &[])]).is_empty());
        let v = check_required(&rules, &[resolved("wayland-sys", &["client"])]);
        assert_eq!(v.len(), 1, "{v:#?}");
        assert!(
            v[0].contains("`wayland-sys`") && v[0].contains("`dlopen`") && v[0].contains("no pkg-config")
        );
    }
}
