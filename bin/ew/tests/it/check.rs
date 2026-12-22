// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! End-to-end tests of `ew check`: its output formats, the schemes a project names and the language of its messages.

use crate::cli::{ew, sample_copy};
use crate::support::{SAMPLE, Tmp, copy_dir, stderr, stdout};

/// `ew check` of the sample in each output format: JSON (the check result of the pre-delivery scheme, exit 0: the sample
/// is clean) and Markdown (the report title); neither leaves a lock behind.
#[test]
fn check_the_sample_in_each_format() {
    let check = |format: &str| {
        ew(&[
            "check".as_ref(),
            SAMPLE.as_ref(),
            "--format".as_ref(),
            format.as_ref(),
        ])
    };
    let o = check("json");
    let code = o.status.code();
    assert_eq!(code, Some(0), "case json: {}", String::from_utf8_lossy(&o.stderr));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["$schema"], "ew.check-result/1");
    assert_eq!(v["scheme"], "pre-delivery");
    assert_eq!(v["exit_code"].as_i64(), Some(0));
    assert!(!std::path::Path::new(SAMPLE).join(".~ew.lock").exists());
    let o = check("md");
    assert!(
        matches!(o.status.code(), Some(0 | 1)),
        "case check_markdown_title"
    );
    assert!(
        stdout(&o).starts_with("# Check report: pre-delivery"),
        "case check_markdown_title: {}",
        stdout(&o)
    );
    // The About dialog's sentence ends the report.
    assert!(
        stdout(&o).ends_with(
            "\n\nElektraWatt's checks do not replace engineering verification by a competent person.\n"
        ),
        "case check_markdown_disclaimer: {}",
        stdout(&o)
    );
}

/// A damaged project: the integrity findings of opening join the counts and the exit code (doc 15 §4.2).
#[test]
fn check_counts_integrity_errors_of_a_damaged_project() {
    let tmp = Tmp::new("ew-cli-test");
    let dir = tmp.0.join("damaged.ew");
    copy_dir(std::path::Path::new(SAMPLE), &dir);
    // A JSON syntax error in a page file (EW-CORE-005, error, opens read-only).
    let pages = dir.join("pages");
    let page = std::fs::read_dir(&pages)
        .unwrap()
        .map(|e| e.unwrap().path())
        .min()
        .unwrap();
    let mut text = std::fs::read_to_string(&page).unwrap();
    text.push_str("{not json\n");
    std::fs::write(&page, text).unwrap();
    let o = ew(&[
        "check".as_ref(),
        dir.as_os_str(),
        "--format".as_ref(),
        "json".as_ref(),
    ]);
    assert_eq!(o.status.code(), Some(1), "{}", String::from_utf8_lossy(&o.stderr));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    let rules: Vec<&str> = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["rule"].as_str())
        .collect();
    assert!(rules.contains(&"EW-CORE-005"), "{rules:?}");
}

/// Without `--scheme`, `ew check` runs the scheme the project names in `settings.extra.checks`
/// (`release_scheme` in the default mode `release`, `active_scheme` in mode `online`); `--scheme` still wins and a
/// project that names none gets `pre-delivery`.
#[test]
fn check_uses_the_schemes_the_project_names() {
    let t = Tmp::new("ew-cli-test");
    let dir = t.0.join("named.ew");
    copy_dir(std::path::Path::new(SAMPLE), &dir);
    let file = dir.join("project.jsonl");
    let text = std::fs::read_to_string(&file).unwrap();
    let (first, rest) = text.split_once('\n').unwrap();
    let mut record: serde_json::Value = serde_json::from_str(first).unwrap();
    record["settings"]["checks"] = serde_json::json!({"release_scheme": "full", "active_scheme": "drafting"});
    std::fs::write(&file, format!("{record}\n{rest}")).unwrap();
    let scheme_of = |extra: &[&str]| {
        let mut args: Vec<&std::ffi::OsStr> = vec![
            "check".as_ref(),
            dir.as_os_str(),
            "--format".as_ref(),
            "json".as_ref(),
        ];
        args.extend(extra.iter().map(|a| std::ffi::OsStr::new(*a)));
        let o = ew(&args);
        assert!(
            matches!(o.status.code(), Some(0 | 1)),
            "{}",
            String::from_utf8_lossy(&o.stderr)
        );
        let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
        v["scheme"].as_str().unwrap().to_owned()
    };
    assert_eq!(scheme_of(&[]), "full");
    assert_eq!(scheme_of(&["--mode", "online"]), "drafting");
    assert_eq!(scheme_of(&["--scheme", "migration"]), "migration");
    // The sample names none: the default.
    let o = ew(&[
        "check".as_ref(),
        SAMPLE.as_ref(),
        "--format".as_ref(),
        "json".as_ref(),
    ]);
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["scheme"], "pre-delivery");
}

/// `ew check` says what the window shows and its release scheme leaves out: a separator in a structure code (EW-RDS-002)
/// is no finding of the release run, and the notice counts it; `--mode online` prints it, by the window's scheme. A
/// `--scheme` chosen by the person gives no notice.
#[test]
fn check_says_what_the_window_s_check_shows_beside_it() {
    let t = Tmp::new("ew-cli-test");
    let dir = t.0.join("separator.ew");
    copy_dir(std::path::Path::new(SAMPLE), &dir);
    let file = dir.join("structure.jsonl");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains(r#""code":"FLD""#));
    std::fs::write(&file, text.replace(r#""code":"FLD""#, r#""code":"F.D""#)).unwrap();
    let out = |extra: &[&str]| {
        let mut args: Vec<&std::ffi::OsStr> = vec!["check".as_ref(), dir.as_os_str()];
        args.extend(extra.iter().map(|a| std::ffi::OsStr::new(*a)));
        let o = ew(&args);
        (stdout(&o), String::from_utf8_lossy(&o.stderr).into_owned())
    };
    let (release, said) = out(&[]);
    let (online, online_said) = out(&["--mode", "online"]);
    assert!(!release.contains("EW-RDS-002"), "{release}");
    assert!(
        said.contains("the window's check (drafting) shows 1 finding more, of EW-RDS-002"),
        "{said}"
    );
    assert!(online.contains("EW-RDS-002"), "{online}");
    assert!(!online_said.contains("notice:"), "{online_said}");
    let (_, chosen) = out(&["--scheme", "pre-delivery"]);
    assert!(!chosen.contains("notice:"), "{chosen}");
}

/// A project naming a scheme this build does not ship (a newer writer, a hand edit) is
/// checked with `pre-delivery` and a notice on stderr naming the scheme; the exit status is the check's own, the same
/// as for the project without the slot. A shipped name in the other slot, or `--scheme`, prints no notice; only the
/// slot for the run's mode is read.
#[test]
fn check_notices_a_project_scheme_this_build_does_not_ship() {
    let t = Tmp::new("ew-cli-test");
    let dir = t.0.join("unshipped.ew");
    copy_dir(std::path::Path::new(SAMPLE), &dir);
    let file = dir.join("project.jsonl");
    let text = std::fs::read_to_string(&file).unwrap();
    let (first, rest) = text.split_once('\n').unwrap();
    let mut record: serde_json::Value = serde_json::from_str(first).unwrap();
    record["settings"]["checks"] =
        serde_json::json!({"release_scheme": "strict-2031", "active_scheme": "drafting"});
    std::fs::write(&file, format!("{record}\n{rest}")).unwrap();
    let run = |project: &std::path::Path, extra: &[&str]| {
        let mut args: Vec<&std::ffi::OsStr> = vec![
            "check".as_ref(),
            project.as_os_str(),
            "--format".as_ref(),
            "json".as_ref(),
        ];
        args.extend(extra.iter().map(|a| std::ffi::OsStr::new(*a)));
        let o = ew(&args);
        let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
        (
            o.status.code(),
            v["scheme"].as_str().unwrap().to_owned(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    };
    const NOTICE: &str = "project scheme 'strict-2031' is not shipped by this build; using pre-delivery";
    let (code, scheme, stderr) = run(&dir, &[]);
    assert_eq!(scheme, "pre-delivery");
    assert!(stderr.contains(NOTICE), "{stderr}");
    let (sample_code, _, sample_err) = run(std::path::Path::new(SAMPLE), &[]);
    assert_eq!(code, sample_code, "the exit status is unchanged");
    assert!(matches!(code, Some(0 | 1)), "{stderr}");
    assert!(!sample_err.contains("not shipped"), "{sample_err}");
    // Mode `online` reads the shipped `active_scheme`; `--scheme` reads no slot: no notice either way.
    let (_, scheme, stderr) = run(&dir, &["--mode", "online"]);
    assert_eq!(scheme, "drafting");
    assert!(!stderr.contains("not shipped"), "{stderr}");
    let (_, scheme, stderr) = run(&dir, &["--scheme", "full"]);
    assert_eq!(scheme, "full");
    assert!(!stderr.contains("not shipped"), "{stderr}");
    // An unshipped `active_scheme` is noticed in mode `online`.
    let text = std::fs::read_to_string(&file).unwrap();
    let (first, rest) = text.split_once('\n').unwrap();
    let mut record: serde_json::Value = serde_json::from_str(first).unwrap();
    record["settings"]["checks"] = serde_json::json!({"active_scheme": "live-2031"});
    std::fs::write(&file, format!("{record}\n{rest}")).unwrap();
    let (_, scheme, stderr) = run(&dir, &["--mode", "online"]);
    assert_eq!(scheme, "drafting", "the window's default");
    assert!(
        stderr.contains("project scheme 'live-2031' is not shipped by this build; using drafting"),
        "{stderr}"
    );
    // Only the slot for the run's mode is read: the release run ignores the unshipped online slot.
    let (_, scheme, stderr) = run(&dir, &[]);
    assert_eq!(scheme, "pre-delivery");
    assert!(!stderr.contains("not shipped"), "{stderr}");
}

/// P5-2: `ew check --lang nl-NL` prints the Dutch text of the rules with an nl-NL pattern (EW-POT-006 on the sample's
/// shield wire, set to 1.5 mm² for the test; its values with the point the sample sets, in Dutch too);
/// the default and `--lang en-GB` print the en-GB message; an unknown language is a usage error. The counts and the
/// exit status do not depend on the language. A rule without an nl-NL pattern falls back to en-GB in `ew-checks`'
/// `messages` tests.
#[test]
fn check_lang_renders_the_messages_in_a_shipped_language() {
    let t = Tmp::new("ew-cli-test");
    let project = sample_copy(&t);
    let log = t.0.join("shield.ewcmd");
    std::fs::write(
        &log,
        format!(
            "{{\"$schema\":\"ew.cmdlog/1\",\"label\":\"the shield set below its line conductors\"}}\n{}\n",
            serde_json::json!({"cmd": "fields.set", "params": {"kind": "connection",
                "targets": [crate::merge_driver::shield_id()], "path": "overrides.csa", "value": "1.5"}})
        ),
    )
    .unwrap();
    let o = t.ew(&["apply".as_ref(), project.as_os_str(), log.as_os_str()]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let check = |lang: Option<&str>| {
        let mut args: Vec<&std::ffi::OsStr> = vec!["check".as_ref(), project.as_os_str()];
        if let Some(l) = lang {
            args.push(std::ffi::OsStr::new("--lang"));
            args.push(std::ffi::OsStr::new(l));
        }
        ew(&args)
    };
    let en = check(None);
    assert_eq!(en.status.code(), Some(1));
    let en_text = stdout(&en);
    assert!(
        en_text.contains("-103W1/SHIELD: PE wire -103W1/SHIELD has 1.5 mm², below the 2.5 mm² required"),
        "{en_text}"
    );
    assert_eq!(stdout(&check(Some("en-GB"))), en_text);
    let nl = check(Some("nl-NL"));
    assert_eq!(nl.status.code(), Some(1));
    let nl_text = stdout(&nl);
    assert!(
        nl_text.contains("-103W1/SHIELD: PE-draad -103W1/SHIELD heeft 1.5 mm², minder dan de 2.5 mm²"),
        "{nl_text}"
    );
    // The same lines in the same order, the totals line equal.
    assert_eq!(nl_text.lines().count(), en_text.lines().count());
    assert_eq!(nl_text.lines().last(), en_text.lines().last());
    let bad = check(Some("xx-YY"));
    assert_eq!(bad.status.code(), Some(2));
    assert!(
        stderr(&bad).contains("[possible values: en-GB, nl-NL]"),
        "{}",
        stderr(&bad)
    );
}
