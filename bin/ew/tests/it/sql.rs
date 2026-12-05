// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! End-to-end tests of `ew sql`: its queries, its deadline, and the panics its guard catches, beside the like guard of
//! `ew import table`.

use std::process::Output;

use crate::cli::{ew, sample_copy};
use crate::support::{SAMPLE, Tmp, stderr, stdout, tree};

fn sql(query: &str) -> Output {
    ew(&["sql".as_ref(), SAMPLE.as_ref(), query.as_ref()])
}

/// An inline query may start with an SQL comment; the count prints as CSV, stderr reports the row count, and the
/// read leaves no lock behind.
#[test]
fn sql_inline_query_may_start_with_a_comment() {
    let o = sql("-- the sample's terminals\nSELECT count(*) AS n FROM api_v1_terminal");
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(
        stdout(&o),
        format!("n\n{}\n", ew_testdir::sample_facts().terminals)
    );
    assert!(stderr(&o).contains("1 rows"), "{}", stderr(&o));
    assert!(!std::path::Path::new(SAMPLE).join(".~ew.lock").exists());
}

#[test]
fn sql_huge_timeout_is_a_usage_error_not_a_panic() {
    let o = ew(&[
        "sql".as_ref(),
        SAMPLE.as_ref(),
        "SELECT 1".as_ref(),
        "--timeout".as_ref(),
        "18446744073709551615".as_ref(),
    ]);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    assert!(stderr(&o).contains("--timeout"), "{}", stderr(&o));
}

#[test]
fn sql_json_natural_order() {
    let o = ew(&[
        "sql".as_ref(),
        SAMPLE.as_ref(),
        "SELECT designation FROM api_v1_terminal WHERE strip_tag = '-X1021' ORDER BY designation COLLATE ew_natural LIMIT 3"
            .as_ref(),
        "--format".as_ref(),
        "json".as_ref(),
    ]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["$schema"], "ew.sql-result/1");
    assert_eq!(v["rows"], serde_json::json!([["1"], ["2"], ["3"]]));
}

#[test]
fn sql_query_from_file() {
    let t = Tmp::new("ew-cli-test");
    let f = t.0.join("q.sql");
    std::fs::write(
        &f,
        "SELECT count(*) AS n FROM api_v1_wire WHERE kind = 'bridge'\n",
    )
    .unwrap();
    let o = ew(&["sql".as_ref(), SAMPLE.as_ref(), "--file".as_ref(), f.as_os_str()]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    // The two bridges of -X1021 (terminals 1 to 4 and 5 to 8).
    assert_eq!(stdout(&o), "n\n2\n");
}

#[test]
fn sql_schema_lists_views() {
    let o = ew(&["sql".as_ref(), "schema".as_ref()]);
    assert_eq!(o.status.code(), Some(0));
    let out = stdout(&o);
    assert!(out.contains("api_v1_terminal"), "{out}");
    assert!(out.contains("api_v1_wire"), "{out}");
}

#[test]
fn sql_random_is_denied_and_missing_project_is_exit_2() {
    let o = sql("SELECT random()");
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("function random"), "{}", stderr(&o));
    let t = Tmp::new("ew-cli-test");
    let missing = t.0.join("nope.ew");
    let o = ew(&["sql".as_ref(), missing.as_os_str(), "SELECT 1".as_ref()]);
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("error:"));
}

/// `ew <args>` with `EW_DEBUG_PANIC` set to `site`: a debug build's test fault inside the panic guard of that site.
fn ew_faulted(site: &str, args: &[&std::ffi::OsStr]) -> Output {
    Tmp::new("ew-cli-run")
        .ew_command(args)
        .env("EW_DEBUG_PANIC", site)
        .output()
        .unwrap()
}

/// The last line of a command's stderr (a caught panic's message from the default hook comes first).
fn last_line(o: &Output) -> String {
    stderr(o).lines().last().unwrap_or_default().to_owned()
}

/// At the call site: `ew sql`'s statement panics inside `run_sql`'s guard; the run ends
/// with S1 and exit 2, prints no result, and the copy of the sample's files are as they were.
#[test]
fn sql_a_panicking_statement_ends_with_s1_and_changes_nothing() {
    let t = Tmp::new("ew-cli-test");
    let project = sample_copy(&t);
    let before = tree(&project);
    let o = ew_faulted("sql", &["sql".as_ref(), project.as_os_str(), "SELECT 1".as_ref()]);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    assert_eq!(
        last_line(&o),
        "error: the query stopped on an internal error; nothing was changed"
    );
    assert_eq!(stdout(&o), "");
    assert!(tree(&project) == before, "the copy's files changed");
}

/// The writing of `ew sql`'s result (CSV in both presets, JSON, the workbook) panics inside
/// `run_sql`'s guard; each run ends with S1 and exit 2, prints no result and writes no file.
#[test]
fn sql_a_panicking_result_writer_ends_with_s1_and_writes_nothing() {
    let t = Tmp::new("ew-cli-test");
    let project = sample_copy(&t);
    let out = t.0.join("result.xlsx");
    for format in [
        &["--format", "csv"][..],
        &["--format", "csv", "--preset", "rfc4180"],
        &["--format", "json"],
        &["--format", "xlsx", "--out", out.to_str().unwrap()],
    ] {
        let mut args: Vec<&std::ffi::OsStr> = vec!["sql".as_ref(), project.as_os_str(), "SELECT 1".as_ref()];
        args.extend(format.iter().map(std::ffi::OsStr::new));
        let o = ew_faulted("sql-write", &args);
        assert_eq!(o.status.code(), Some(2), "{format:?}: {}", stderr(&o));
        assert_eq!(
            last_line(&o),
            "error: the query stopped on an internal error; nothing was changed",
            "{format:?}"
        );
        assert_eq!(stdout(&o), "", "{format:?}");
        assert!(!out.exists(), "{format:?}");
    }
}

/// At the call site: `ew import table --apply`'s read panics inside
/// `run_import_table`'s guard; the run ends with `error: ` and S2 with its first letter in lower case, exit 2, and the
/// copy of the sample's files are as they were.
#[test]
fn import_table_a_panicking_read_ends_with_s2_and_changes_nothing() {
    let t = Tmp::new("ew-cli-test");
    let project = sample_copy(&t);
    let file = t.0.join("pages.csv");
    std::fs::write(&file, "id,Title\n").unwrap();
    let before = tree(&project);
    let o = ew_faulted(
        "table-read",
        &[
            "import".as_ref(),
            "table".as_ref(),
            file.as_os_str(),
            project.as_os_str(),
            "--table".as_ref(),
            "nav:pages".as_ref(),
            "--apply".as_ref(),
        ],
    );
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    assert_eq!(
        last_line(&o),
        "error: the table import stopped on an internal error while reading pages.csv; nothing was changed."
    );
    assert_eq!(stdout(&o), "");
    assert!(tree(&project) == before, "the copy's files changed");
}

/// A recursive-CTE bomb in `ew sql` on a copy of the sample stops at its deadline with
/// exit 2, and the copy's files are as they were.
#[test]
fn sql_a_recursive_cte_bomb_stops_at_its_deadline_and_changes_nothing() {
    let t = Tmp::new("ew-cli-test");
    let project = sample_copy(&t);
    let before = tree(&project);
    let o = ew(&[
        "sql".as_ref(),
        project.as_os_str(),
        "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) SELECT count(*) FROM c".as_ref(),
        "--timeout".as_ref(),
        "1".as_ref(),
    ]);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    assert_eq!(
        stderr(&o),
        "error: the statement passed its deadline of 1000 ms\n"
    );
    assert_eq!(stdout(&o), "");
    assert!(tree(&project) == before, "the copy's files changed");
}
