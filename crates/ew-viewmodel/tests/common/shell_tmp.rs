// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The temporary shells of the shell's tests: the resources of a temporary directory, its config and the
//! dispatch helpers. Shared by the programs that test the shell on temporary directories.

use super::Tmp;
use ew_testdir::{CONTENT, SAMPLE};
use ew_viewmodel::shell::{Mode, Outcome, Resources, ShellConfig, ShellModel};
use serde_json::Value;

use std::path::{Path, PathBuf};

pub(crate) const VERSION: &str = "0.0.0-test";

/// The directory stem of this module's temporary directories.
pub(crate) const STEM: &str = "ew-vm2-test";

pub(crate) fn resources() -> Resources {
    Resources {
        sample_dir: Some(PathBuf::from(SAMPLE)),
        content_dir: Some(PathBuf::from(CONTENT)),
        docs_dir: None,
        notices_file: None,
        privacy_file: None,
    }
}

/// The shell models of a temporary directory.
pub(crate) trait ShellTmp {
    fn config_with_resources(&self) -> ShellConfig;
    fn shell(&self) -> ShellModel;
    fn gui(&self) -> ShellModel;
}

impl ShellTmp for Tmp {
    fn config_with_resources(&self) -> ShellConfig {
        ShellConfig::in_dir(&self.0.join("config"), VERSION).with_resources(resources())
    }

    fn shell(&self) -> ShellModel {
        ShellModel::new(Mode::Headless, self.config_with_resources())
    }

    fn gui(&self) -> ShellModel {
        ShellModel::new(Mode::Gui, self.config_with_resources())
    }
}

pub(crate) fn path(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

pub(crate) fn run(shell: &mut ShellModel, action: &str, params: Value) -> Outcome {
    shell.dispatch(action, &params)
}

pub(crate) fn done(shell: &mut ShellModel, action: &str, params: Value) {
    let out = run(shell, action, params);
    assert_eq!(out, Outcome::Done, "{action}: {out:?}");
}
