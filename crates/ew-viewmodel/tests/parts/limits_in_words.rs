// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A file one byte over a reader's limit, made in the test, is refused in the Dutch window with the limit in the one
//! form of a size ("4 MiB"), never as a count of bytes: a symbol file and a QElectroTech element (Parts ▸ Import), a
//! parts table and an EPLAN report, a drawing and a PLC exchange file. Each file is made at its length
//! without being written: a reader refuses it by its size, or reads at most one byte past the limit.

use crate::common::{Tmp, done, failed};

use ew_viewmodel::ew_api;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// A file `name` in `tmp` one byte over `limit`.
fn over(tmp: &Tmp, name: &str, limit: u64) -> String {
    let path = tmp.0.join(name);
    std::fs::File::create(&path)
        .and_then(|f| f.set_len(limit + 1))
        .unwrap();
    path.to_string_lossy().into_owned()
}

/// `message` names `limit` in its size form, in Dutch, and holds no count of bytes.
#[track_caller]
fn says_the_size(message: &str, limit: u64) {
    let size = ew_viewmodel::strings::size(limit);
    assert!(message.contains(&size), "{size} in: {message}");
    assert!(
        !message.contains(&limit.to_string()) && !message.contains("bytes"),
        "{message}"
    );
}

/// The shell in Dutch.
fn dutch(mut shell: ShellModel) -> ShellModel {
    done(&mut shell, "view.language", json!({ "value": "nl" }));
    shell
}

#[test]
fn a_symbol_file_over_its_limit_names_the_limit() {
    let tmp = Tmp::new("limit-symbol");
    let mut shell = dutch(tmp.empty_shell(Mode::Headless));
    for (name, limit) in [
        ("big.symbol.json", ew_api::symbols::MAX_BYTES),
        ("big.elmt", ew_api::symbols::MAX_BYTES),
    ] {
        let path = over(&tmp, name, limit);
        says_the_size(
            &failed(&mut shell, "parts.import", json!({ "path": path })),
            limit,
        );
    }
    shell.shutdown();
}

#[test]
fn a_table_and_a_report_over_their_limit_name_the_limit() {
    let tmp = Tmp::new("limit-table");
    let mut shell = dutch(tmp.empty_shell(Mode::Headless));
    let limit = ew_api::catalog::table_limits().max_input_bytes;
    let table = over(&tmp, "big.csv", limit);
    says_the_size(
        &failed(&mut shell, "parts.import", json!({ "path": table })),
        limit,
    );
    shell.shutdown();
    let mut shell = dutch(tmp.sample_in(Mode::Headless, true, "101"));
    let report = over(&tmp, "report.xlsx", limit);
    says_the_size(
        &failed(&mut shell, "file.import_eplan", json!({ "file": report })),
        limit,
    );
    shell.shutdown();
}

#[test]
fn a_drawing_and_an_exchange_file_over_their_limit_name_the_limit() {
    let tmp = Tmp::new("limit-drawing");
    let mut shell = dutch(tmp.sample_in(Mode::Headless, true, "101"));
    let limit = ew_api::import::Limits::default().max_input_bytes;
    let drawing = over(&tmp, "big.dxf", limit);
    says_the_size(
        &failed(
            &mut shell,
            "file.import_drawing",
            json!({"file": drawing, "as": "page", "units": "mm"}),
        ),
        limit,
    );
    let limit = ew_api::plc_exchange::max_file_bytes();
    let exchange = over(&tmp, "big.aml", limit);
    says_the_size(
        &failed(&mut shell, "plc.import", json!({ "path": exchange })),
        limit,
    );
    shell.shutdown();
}
