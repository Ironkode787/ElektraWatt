// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The integration tests of `ew-viewmodel` that no area of the shell claims (an area's tests are its own program,
//! `tests/<area>/`): each module is one test file.

#[path = "../common/mod.rs"]
#[allow(dead_code)] // a program uses part of the shared helpers
mod common;

// Every other file of tests/it is a module (automod 1.0, sorted by name).
automod::dir!("tests/it");
