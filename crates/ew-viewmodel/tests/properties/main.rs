// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The integration tests of the properties area of `ew-viewmodel`, one test binary: each module is one test file.

#[path = "../common/mod.rs"]
#[allow(dead_code)] // a program uses part of the shared helpers
mod common;

// Every other file of tests/properties is a module (automod 1.0, sorted by name).
automod::dir!("tests/properties");
