// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Revisions (doc 03 §18): `revision.create`, `revision.set_author`,
//! `revision.withdraw`, `revision.approve`, `revision.release`, `fields.set` on the revision kind, `edit.delete` of a revision, the automatic open revision (normaliser
//! `revision_ensure_open`) and the open revision's notes on deleted pages; released and withdrawn revisions are
//! immutable (FR-REV-009).
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use crate::common;

use common::*;
use ew_commands::commands::{
    ApproveRevision, ApprovedPack, CreateRevision, DeletePages, DeleteSelection, KindName, LABEL_ORDER_RULE,
    NewRevisionState, ReleaseRevision, ReleasedArchive, RevisionPageNote, SetFields, SetRevisionAuthor,
    TargetRef, WaiveFinding, WithdrawRevision,
};
use ew_commands::{CmdError, Engine, Exposure, Origin, Submit};
use ew_ids::Id;
use ew_mltext::MlText;
use ew_model::fixture::*;
use ew_model::{AnyRow, Model, Op, Rev};
use ew_schema::{
    Date, Extra, Kind, LabelFormat, PartyRole, Record, ReleaseRecord, Revision, RevisionState, Sha256,
};
use serde_json::{Value, json};

fn create(label: &str, state: NewRevisionState) -> CreateRevision {
    CreateRevision {
        label: ident(label),
        state,
        date: None,
        author: None,
        checker: None,
        description: MlText::default(),
        page_notes: Vec::new(),
    }
}

fn note(page: Id<ew_schema::Page>) -> RevisionPageNote {
    RevisionPageNote {
        page,
        description: MlText::default(),
    }
}

fn revision(e: &Engine, id: Id<Revision>) -> std::sync::Arc<Revision> {
    e.model().table::<Revision>().get(&id).expect("revision").clone()
}

fn set(targets: &[Id<Revision>], path: &str, value: Value) -> SetFields {
    SetFields {
        kind: KindName::Revision,
        targets: targets.iter().map(|t| t.cast()).collect(),
        path: path.into(),
        value,
        copies: Vec::new(),
    }
}

fn delete(id: Id<Revision>) -> DeleteSelection {
    DeleteSelection {
        targets: vec![TargetRef {
            kind: KindName::Revision,
            id: id.cast(),
        }],
    }
}

/// `(command, path)` of an `InvalidParams` error.
fn invalid_at(err: CmdError) -> (String, String) {
    match err {
        CmdError::InvalidParams { command, path, .. } => (command, path),
        other => panic!("expected InvalidParams, got {other:?}"),
    }
}

fn rejected(err: &CmdError) -> bool {
    matches!(err, CmdError::Rejected { .. })
}

/// A history of two revisions through commands: V1.0 historic released, V2.0 open with two page notes.
fn with_history() -> (Engine, Id<Revision>, Id<Revision>) {
    let mut e = engine(mini_model());
    let v1 = CreateRevision {
        date: Some(Date::new(2025, 3, 3).unwrap()),
        description: MlText::neutral("Initial issue"),
        ..create("V1.0", NewRevisionState::Released)
    };
    let v1 = typed(e.execute(&v1).expect("V1.0").outcome.primary.expect("primary"));
    let v2 = CreateRevision {
        date: Some(Date::new(2025, 4, 14).unwrap()),
        author: Some(PartyRole::Engineer),
        description: MlText::neutral("Changes on 101 and 106"),
        page_notes: vec![note(PAGE_101), note(PAGE_102)],
        ..create("V2.0", NewRevisionState::Open)
    };
    let v2 = typed(e.execute(&v2).expect("V2.0").outcome.primary.expect("primary"));
    (e, v1, v2)
}

// ---------------------------------------------------------------------------------------------------------
// revision.create

#[test]
fn create_writes_an_open_and_a_historic_released_revision() {
    let (e, v1, v2) = with_history();
    let r1 = revision(&e, v1);
    assert_eq!(r1.state, RevisionState::Released);
    assert_eq!(r1.label.as_str(), "V1.0");
    assert!(r1.extra.is_empty() && r1.source_ref.is_none() && r1.page_notes.is_empty());
    let r2 = revision(&e, v2);
    assert!(r2.is_open());
    assert_eq!(r2.author, Some(PartyRole::Engineer));
    assert_eq!(
        r2.page_notes.iter().map(|n| n.page).collect::<Vec<_>>(),
        [PAGE_101, PAGE_102]
    );
    assert_eq!(e.model().table::<Revision>().len(), 2);
}

/// The default state is `open`; one undo removes the revision again, redo restores it byte for byte.
#[test]
fn create_is_undoable() {
    let mut e = engine(mini_model());
    let before = lines(e.model());
    let id: Id<Revision> = typed(
        e.execute(&serde_json::from_value::<CreateRevision>(json!({"label": "V1.0"})).unwrap())
            .expect("created")
            .outcome
            .primary
            .expect("primary"),
    );
    assert!(revision(&e, id).is_open());
    let after = lines(e.model());
    e.undo(&ew_commands::Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), before);
    e.redo(&ew_commands::Origin::Gui).expect("redo");
    assert_eq!(lines(e.model()), after);
}

/// The refusals name a revision by its label and a page by its folio, never by an ID.
#[test]
fn create_refusals_name_revisions_and_pages_in_words() {
    let (mut e, _, _) = with_history();
    let reason = |err: CmdError| match err {
        CmdError::Rejected { text, .. } => text.english(),
        CmdError::InvalidParams { text, .. } => text.english(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        reason(e.execute(&create("V3.0", NewRevisionState::Open)).unwrap_err()),
        "revision V2.0 is open. Only one revision can be open at a time."
    );
    assert_eq!(
        reason(
            e.execute(&create("V1.0", NewRevisionState::Released))
                .unwrap_err()
        ),
        "another revision already has the label V1.0. Each revision needs its own label."
    );
    let twice = CreateRevision {
        page_notes: vec![note(PAGE_101), note(PAGE_101)],
        ..create("V0.9", NewRevisionState::Released)
    };
    assert_eq!(
        reason(e.execute(&twice).unwrap_err()),
        "page 101 already has a note. A page can have only one note."
    );
}

#[test]
fn create_refuses_author_as_checker() {
    let mut e = engine(mini_model());
    let cmd = CreateRevision {
        author: Some(PartyRole::Engineer),
        checker: Some(PartyRole::Engineer),
        ..create("V1.0", NewRevisionState::Released)
    };
    assert_eq!(
        invalid_at(e.execute(&cmd).unwrap_err()),
        ("revision.create".into(), "/checker".into())
    );
    let ok = CreateRevision {
        checker: Some(PartyRole::Checker),
        ..cmd
    };
    assert!(e.execute(&ok).is_ok());
}

#[test]
fn create_refuses_a_missing_page_or_a_page_noted_twice() {
    let mut e = engine(mini_model());
    let missing = CreateRevision {
        page_notes: vec![note(PAGE_101), note(Id::from_uuid(uuid(0xdead)))],
        ..create("V1.0", NewRevisionState::Open)
    };
    assert_eq!(
        invalid_at(e.execute(&missing).unwrap_err()),
        ("revision.create".into(), "/page_notes/1/page".into())
    );
    let twice = CreateRevision {
        page_notes: vec![note(PAGE_101), note(PAGE_101)],
        ..create("V1.0", NewRevisionState::Open)
    };
    assert_eq!(
        invalid_at(e.execute(&twice).unwrap_err()),
        ("revision.create".into(), "/page_notes/1".into())
    );
}

/// The parameters take no `withdrawn` state and no unknown member, also inside a page note.
#[test]
fn create_parameters_are_closed() {
    let registry = ew_commands::CommandRegistry::builtin();
    for params in [
        json!({"label": "V1.0", "state": "withdrawn"}),
        json!({"label": "V1.0", "release": {}}),
        json!({"state": "open"}),
        json!({"label": "V1.0", "page_notes": [{"page": PAGE_101.to_string(), "cloud": true}]}),
    ] {
        let cmd = ew_commands::AnyCommand {
            name: "revision.create".into(),
            params,
        };
        assert!(
            matches!(registry.resolve(&cmd), Err(CmdError::InvalidParams { .. })),
            "accepted {:?}",
            cmd.params
        );
    }
}

/// On the typed member: once a revision has a release
/// record (written by `revision.release` later), a historic released revision is refused; an open one is still
/// accepted.
#[test]
fn create_refuses_a_historic_release_after_a_release_record() {
    let (e, v1, _) = with_history();
    let mut released = (*revision(&e, v1)).clone();
    released.id = Id::from_uuid(uuid(0x7002));
    released.label = ident("V2.5");
    released.release = Some(ReleaseRecord {
        changed_pages: Some(Vec::new()),
        ..ReleaseRecord::default()
    });
    let v2 = e
        .model()
        .table::<Revision>()
        .iter()
        .find(|(_, r)| r.is_open())
        .map(|(_, r)| r.clone())
        .expect("V2.0");
    let model: Model = e
        .model()
        .apply_history(
            &[Op::insert(AnyRow::of(released)), Op::delete(AnyRow::Revision(v2))],
            Rev(e.model().rev().0 + 1),
        )
        .expect("a project released by ElektraWatt, nothing open");
    // Another seed: the IDs the first engine minted are taken.
    let mut e = engine_seeded(model, 0x7e57);
    let err = e
        .execute(&create("V0.9", NewRevisionState::Released))
        .unwrap_err();
    assert!(rejected(&err), "{err:?}");
    assert!(e.execute(&create("V3.0", NewRevisionState::Open)).is_ok());
}

// ---------------------------------------------------------------------------------------------------------
// fields.set on the revision kind

#[test]
fn the_open_revision_is_editable() {
    let (mut e, _, v2) = with_history();
    e.execute(&set(&[v2], "description", json!("Changes on 102")))
        .expect("description");
    e.execute(&set(&[v2], "label", json!("V2.1"))).expect("label");
    e.execute(&set(&[v2], "date", Value::Null)).expect("date reset");
    e.execute(&set(
        &[v2],
        "page_notes",
        json!([{"page": PAGE_102.to_string(), "description": "moved"}]),
    ))
    .expect("notes");
    let r = revision(&e, v2);
    assert_eq!(r.description, MlText::neutral("Changes on 102"));
    assert_eq!(r.label.as_str(), "V2.1");
    assert!(r.date.is_none());
    assert_eq!(r.page_notes.len(), 1);
    assert!(!r.page_notes[0].description.is_empty());
}

/// A released revision is immutable (FR-REV-009): refused at its target, nothing changes.
#[test]
fn a_released_revision_is_not_editable() {
    let (mut e, v1, v2) = with_history();
    let before = lines(e.model());
    let err = e
        .execute(&set(&[v2, v1], "description", json!("rewritten")))
        .unwrap_err();
    // A refusal text is words, with no JSON pointer, UUID, requirement ID or nanometres ... and ends
    // with what the user can do
    match &err {
        CmdError::InvalidParams { text, .. } => assert_eq!(
            text.english(),
            "revision V1.0 is not open. A released or withdrawn revision cannot be changed. Make the change in the open revision."
        ),
        other => panic!("expected InvalidParams, got {other:?}"),
    }
    assert_eq!(invalid_at(err), ("fields.set".into(), "/targets/1".into()));
    assert_eq!(lines(e.model()), before);
}

#[test]
fn the_state_is_not_settable_and_invariants_hold() {
    let (mut e, _, v2) = with_history();
    let (_, path) = invalid_at(e.execute(&set(&[v2], "state", json!("released"))).unwrap_err());
    assert_eq!(path, "/path");
    // EW-INV-017 holds for fields.set too.
    let label = e.execute(&set(&[v2], "label", json!("V1.0"))).unwrap_err();
    assert!(
        matches!(&label, CmdError::Model(ew_model::ModelError::Invariant { id, .. }, _) if *id == ew_model::REVISION_LABEL_UNIQUE),
        "{label:?}"
    );
    let missing = e
        .execute(&set(
            &[v2],
            "page_notes",
            json!([{"page": uuid(0xdead).to_string()}]),
        ))
        .unwrap_err();
    assert_eq!(invalid_at(missing), ("fields.set".into(), "/value/0/page".into()));
    // A note takes no unknown member: it would land in `PageNote.extra`.
    let unknown = e
        .execute(&set(
            &[v2],
            "page_notes",
            json!([{"page": PAGE_101.to_string(), "cloud": true}]),
        ))
        .unwrap_err();
    assert_eq!(invalid_at(unknown), ("fields.set".into(), "/value".into()));
}

// ---------------------------------------------------------------------------------------------------------
// edit.delete of a revision

#[test]
fn the_open_revision_can_be_deleted_a_released_one_cannot() {
    let (mut e, v1, v2) = with_history();
    let err = e.execute(&delete(v1)).unwrap_err();
    assert_eq!(invalid_at(err), ("edit.delete".into(), "/targets/0".into()));
    e.execute(&delete(v2)).expect("the open revision goes");
    assert!(e.model().table::<Revision>().get(&v2).is_none());
    e.undo(&ew_commands::Origin::Gui).expect("undo");
    assert!(revision(&e, v2).is_open());
}

/// Deleting a page drops the open revision's note on it in the same transaction, by
/// `edit.delete` and by `page.delete`; a released revision's note on it stays (history, not a link); undo restores
/// the note with the page.
#[test]
fn deleting_a_noted_page_drops_the_open_revision_note_and_keeps_a_released_one() {
    let mut e = engine(mini_model());
    let v1 = CreateRevision {
        page_notes: vec![note(PAGE_101)],
        ..create("V1.0", NewRevisionState::Released)
    };
    let v1: Id<Revision> = typed(e.execute(&v1).expect("V1.0").outcome.primary.expect("primary"));
    let v2 = CreateRevision {
        page_notes: vec![note(PAGE_101), note(PAGE_102)],
        ..create("V2.0", NewRevisionState::Open)
    };
    let v2: Id<Revision> = typed(e.execute(&v2).expect("V2.0").outcome.primary.expect("primary"));
    let released_before = lines(e.model())
        .into_iter()
        .find(|(k, _)| *k == (Kind::Revision, v1.cast()))
        .expect("V1.0 line");
    let noted = |e: &Engine, id| {
        revision(e, id)
            .page_notes
            .iter()
            .map(|n| n.page)
            .collect::<Vec<_>>()
    };
    let before = lines(e.model());
    let cmd = DeleteSelection {
        targets: vec![TargetRef {
            kind: KindName::Page,
            id: PAGE_101.cast(),
        }],
    };
    e.execute(&cmd).expect("the page goes");
    assert!(e.model().table::<ew_schema::Page>().get(&PAGE_101).is_none());
    assert_eq!(noted(&e, v2), [PAGE_102]);
    assert_eq!(noted(&e, v1), [PAGE_101]);
    assert!(
        lines(e.model()).contains(&released_before),
        "the released record is byte-identical"
    );
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), before);
    // page.delete is bulk: previewed, then committed.
    let preview = e
        .preview(&DeletePages {
            pages: vec![PAGE_102],
            delete_devices: false,
        })
        .expect("preview");
    e.commit(preview).expect("page.delete");
    assert_eq!(noted(&e, v2), [PAGE_101]);
    assert_eq!(noted(&e, v1), [PAGE_101]);
}

/// A withdrawal record (written by `revision.withdraw` later; here a raw record) is immutable too and may
/// repeat the label of the revision it withdraws.
#[test]
fn a_withdrawn_revision_is_not_editable() {
    let (e, v1, _) = with_history();
    let w = Revision {
        id: Id::from_uuid(uuid(0x7001)),
        state: RevisionState::Withdrawn,
        ..(*revision(&e, v1)).clone()
    };
    let wid = w.id;
    let model: Model = e
        .model()
        .apply_history(&[Op::insert(AnyRow::of(w))], Rev(e.model().rev().0 + 1))
        .expect("a withdrawal record");
    let mut e = engine(model);
    let err = e.execute(&set(&[wid], "description", json!("x"))).unwrap_err();
    assert_eq!(invalid_at(err), ("fields.set".into(), "/targets/0".into()));
    let err = e.execute(&delete(wid)).unwrap_err();
    assert_eq!(invalid_at(err), ("edit.delete".into(), "/targets/0".into()));
    assert_eq!(
        e.model().table::<Revision>().get(&wid).map(|r| r.state.clone()),
        Some(RevisionState::Withdrawn)
    );
}

// ---------------------------------------------------------------------------------------------------------
// Labels, the automatic open revision, the roles, withdrawal

/// A raw revision record (an older file, a merge, an import).
fn raw(id: u128, label: &str, state: RevisionState) -> Revision {
    Revision {
        id: Id::from_uuid(uuid(id)),
        v: 1,
        label: ident(label),
        date: None,
        author: None,
        checker: None,
        description: MlText::default(),
        state,
        page_notes: Vec::new(),
        withdraws: None,
        source_ref: None,
        reason: MlText::default(),
        release: None,
        sign_off: None,
        extra: Extra::new(),
    }
}

/// The mini model with a label format and revisions.
fn model_with(format: Option<LabelFormat>, revisions: Vec<Revision>) -> Model {
    let (mut project, mut records, _) = mini_project_parts();
    project.settings.revision_label = format;
    records.extend(revisions.into_iter().map(Record::Revision));
    Model::from_records(project, records, library()).expect("a valid model")
}

/// A content edit: a device's function text.
fn device_edit(text: &str) -> SetFields {
    SetFields {
        kind: KindName::Device,
        targets: vec![DEV_102F2.cast()],
        path: "function_text".into(),
        value: json!(text),
        copies: Vec::new(),
    }
}

fn open_revision(e: &Engine) -> Option<std::sync::Arc<Revision>> {
    e.model()
        .table::<Revision>()
        .iter()
        .find(|(_, r)| r.is_open())
        .map(|(_, r)| r.clone())
}

/// `(rule, finding)` of a `Prevented` error.
fn prevented(err: CmdError) -> (String, String) {
    match err {
        CmdError::Prevented { rule, text, .. } => (rule, text.english()),
        other => panic!("expected Prevented, got {other:?}"),
    }
}

fn withdraw(revision: Id<Revision>, reason: &str) -> WithdrawRevision {
    WithdrawRevision {
        revision,
        reason: MlText::neutral(reason),
    }
}

/// The scripted origins that `HumanOnly` commands refuse (ADR-0008 amendment 3).
fn scripted() -> [Origin; 3] {
    [
        Origin::CmdLog {
            file: "replay.ewcmd".into(),
        },
        Origin::Mcp {
            client: "agent".into(),
        },
        Origin::Cli {
            subcommand: "apply".into(),
            confirmed: false,
        },
    ]
}

/// Free labels (such as "Draft" or "2") are accepted without an order check; among labels in `V{major}.{minor}`,
/// an open revision must follow every earlier formatted label, and a historic released revision must precede the open one.
#[test]
fn create_prevents_a_label_out_of_format_or_order() {
    let mut e = engine(mini_model());
    e.execute(&create("Draft", NewRevisionState::Released))
        .expect("a free label is accepted");
    e.execute(&create("V2.0", NewRevisionState::Released))
        .expect("V2.0");
    let (rule, finding) = prevented(e.execute(&create("V1.5", NewRevisionState::Open)).unwrap_err());
    assert_eq!(rule, "EW-REL-004");
    assert_eq!(
        finding,
        "the label V1.5 does not come after revision V2.0. Enter a later label. The next free label is V3.0."
    );
    e.execute(&create("V3.0", NewRevisionState::Open))
        .expect("V3.0 follows");
    let (_, finding) = prevented(
        e.execute(&create("V3.5", NewRevisionState::Released))
            .unwrap_err(),
    );
    assert_eq!(
        finding,
        "the label V3.5 does not come before V3.0, the label of the open revision. The open revision must be the last one. Enter an earlier label."
    );
    e.execute(&create("V0.9", NewRevisionState::Released))
        .expect("history before the open revision");
}

/// For `fields.set label` on the open revision: a formatted label not after every other formatted revision's
/// is prevented with the rule and nothing changes; a free label or an in-order formatted label is accepted.
#[test]
fn fields_set_label_prevents_a_label_out_of_format_or_order() {
    let (mut e, _, v2) = with_history();
    let before = lines(e.model());
    let (rule, finding) = prevented(e.execute(&set(&[v2], "label", json!("V0.5"))).unwrap_err());
    assert_eq!(rule, LABEL_ORDER_RULE);
    assert_eq!(
        finding,
        "the label V0.5 does not come after revision V1.0. Enter a later label. The next free label is V3.0."
    );
    assert_eq!(lines(e.model()), before, "a prevented label writes nothing");
    e.execute(&set(&[v2], "label", json!("Draft")))
        .expect("a free label is accepted");
    assert_eq!(revision(&e, v2).label.as_str(), "Draft");
    e.execute(&set(&[v2], "label", json!("V3.0")))
        .expect("an in-order label is accepted");
    assert_eq!(revision(&e, v2).label.as_str(), "V3.0");
}

/// In the other formats: `two_digit` proposes 03 after 02 and refuses 01, `letter` proposes J after H and
/// refuses G (while free labels like "Draft" or "I" are accepted); a format of a newer build is not judged.
#[test]
fn create_follows_the_project_label_format() {
    let mut e = engine(model_with(
        Some(LabelFormat::TwoDigit),
        vec![raw(0x7101, "02", RevisionState::Released)],
    ));
    let (_, finding) = prevented(e.execute(&create("01", NewRevisionState::Open)).unwrap_err());
    assert!(finding.contains("The next free label is 03"), "{finding}");
    e.execute(&create("03", NewRevisionState::Open)).expect("03");
    let mut e = engine(model_with(
        Some(LabelFormat::Letter),
        vec![raw(0x7101, "H", RevisionState::Released)],
    ));
    let (_, finding) = prevented(e.execute(&create("G", NewRevisionState::Open)).unwrap_err());
    assert!(finding.contains("The next free label is J"), "{finding}");
    e.execute(&create("J", NewRevisionState::Open)).expect("J");
    let mut e = engine(model_with(
        Some(LabelFormat::Letter),
        vec![raw(0x7101, "H", RevisionState::Released)],
    ));
    e.execute(&create("Draft", NewRevisionState::Open))
        .expect("free label in letter project");
    let newer = LabelFormat::Unknown(json!("roman"));
    let mut e = engine(model_with(
        Some(newer),
        vec![raw(0x7101, "IV", RevisionState::Released)],
    ));
    e.execute(&create("2", NewRevisionState::Open))
        .expect("not judged");
}

/// Free labels (such as "Draft") are accepted by `revision.create` and `fields.set`, a content edit after a
/// released free label opens the format's first label (V1.0), and a formatted label that goes backwards is still
/// refused.
#[test]
fn free_label_draft_accepted_and_backwards_formatted_refused() {
    // 1. revision.create takes "Draft" as first revision (released), then a content edit opens V1.0.
    let mut e = engine(mini_model());
    e.execute(&create("Draft", NewRevisionState::Released))
        .expect("Draft accepted by revision.create");
    e.execute(&device_edit("Feed")).expect("content edit");
    let open = open_revision(&e).expect("V1.0 opened after Draft");
    assert_eq!(open.label.as_str(), "V1.0");
    // 2. fields.set can rename the open revision to a free label ("Review"), and back to a formatted label,
    // while a formatted label that goes backwards after a released formatted label is still refused.
    e.execute(&set(&[open.id], "label", json!("Review")))
        .expect("Review accepted by fields.set");
    assert_eq!(revision(&e, open.id).label.as_str(), "Review");
    let (mut e2, _, v2) = with_history();
    e2.execute(&set(&[v2], "label", json!("Draft")))
        .expect("Draft accepted by fields.set");
    assert_eq!(revision(&e2, v2).label.as_str(), "Draft");
    let (rule, finding) = prevented(e2.execute(&set(&[v2], "label", json!("V0.5"))).unwrap_err());
    assert_eq!(rule, LABEL_ORDER_RULE);
    assert!(finding.contains("does not come after revision V1.0"), "{finding}");
}

/// With V1.0 released and nothing open, a content edit opens V2.0 in the same transaction, with the ID
/// `v5(V1.0, "next")` and no author; one undo removes both, redo restores both; a further edit opens nothing more.
#[test]
fn a_content_edit_after_a_release_opens_the_next_revision() {
    let mut e = engine(mini_model());
    let v1: Id<Revision> = typed(
        e.execute(&create("V1.0", NewRevisionState::Released))
            .expect("V1.0")
            .outcome
            .primary
            .expect("primary"),
    );
    assert!(open_revision(&e).is_none(), "a revision edit is not content");
    let before = lines(e.model());
    e.execute(&device_edit("Feed")).expect("the edit");
    let open = open_revision(&e).expect("V2.0 opened");
    assert_eq!(open.label.as_str(), "V2.0");
    assert_eq!(open.id, ew_ids::v5::revision_next_id(v1));
    assert!(open.author.is_none() && open.checker.is_none() && open.page_notes.is_empty());
    let after = lines(e.model());
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(
        lines(e.model()),
        before,
        "one undo removes the edit and the revision"
    );
    e.redo(&Origin::Gui).expect("redo");
    assert_eq!(lines(e.model()), after);
    e.execute(&device_edit("Supply")).expect("a second edit");
    assert_eq!(e.model().table::<Revision>().len(), 2);
}

/// The other half: an edit of revisions only (here a withdrawal) opens nothing; comments and transmittals are not
/// content either (both reserved kinds without commands at MVP); without a released revision nothing opens; the label
/// follows the project's format.
#[test]
fn only_a_content_edit_after_a_release_opens_a_revision() {
    assert!(!ew_schema::is_content_kind(Kind::Comment) && !ew_schema::is_content_kind(Kind::Transmittal));
    assert!(ew_schema::is_content_kind(Kind::Device) && ew_schema::is_content_kind(Kind::Project));
    let mut e = engine(mini_model());
    e.execute(&device_edit("Feed")).expect("the edit");
    assert!(e.model().table::<Revision>().is_empty(), "nothing released");
    let v1: Id<Revision> = typed(
        e.execute(&create("V1.0", NewRevisionState::Released))
            .expect("V1.0")
            .outcome
            .primary
            .expect("primary"),
    );
    e.execute_with(&withdraw(v1, "Issued in error"), Submit::from(Origin::Gui))
        .expect("withdrawn");
    assert!(open_revision(&e).is_none(), "a withdrawal is not content");
    e.execute(&device_edit("Supply")).expect("the edit");
    assert_eq!(open_revision(&e).expect("opened").label.as_str(), "V2.0");
    let mut e = engine(model_with(
        Some(LabelFormat::TwoDigit),
        vec![raw(0x7101, "02", RevisionState::Released)],
    ));
    e.execute(&device_edit("Feed")).expect("the edit");
    assert_eq!(open_revision(&e).expect("opened").label.as_str(), "03");
}

/// The edge cases: a taken ID chains the formula deterministically; a label format of a newer build opens nothing
/// and leaves a notice.
#[test]
fn the_automatic_revision_chains_a_taken_id_and_skips_a_newer_format() {
    let v1 = raw(0x7101, "V1.0", RevisionState::Released);
    let taken = Revision {
        id: ew_ids::v5::revision_next_id(v1.id),
        ..raw(0, "V0.5", RevisionState::Released)
    };
    let chained = ew_ids::v5::revision_next_id(taken.id);
    let mut e = engine(model_with(None, vec![v1, taken]));
    e.execute(&device_edit("Feed")).expect("the edit");
    let open = open_revision(&e).expect("opened");
    assert_eq!((open.id, open.label.as_str()), (chained, "V2.0"));
    let mut e = engine(model_with(
        Some(LabelFormat::Unknown(json!("roman"))),
        vec![raw(0x7101, "IV", RevisionState::Released)],
    ));
    let outcome = e.execute(&device_edit("Feed")).expect("the edit").outcome;
    assert!(open_revision(&e).is_none());
    assert!(
        outcome
            .notices
            .iter()
            .any(|n| n.english().contains("no revision was opened")),
        "{:?}",
        outcome.notices
    );
}

/// `fields.set` refuses “author” and `checker` from every origin with the text; an open revision
/// takes no checker when created.
#[test]
fn the_roles_are_not_set_by_fields_set() {
    let (mut e, _, v2) = with_history();
    let before = lines(e.model());
    let confirmed = Origin::Cli {
        subcommand: "revision".into(),
        confirmed: true,
    };
    for origin in [Origin::Gui, confirmed] {
        for path in ["author", "checker"] {
            let err = e
                .execute_with(&set(&[v2], path, json!("checker")), Submit::from(origin.clone()))
                .unwrap_err();
            match err {
                CmdError::InvalidParams { path: at, text, .. } => {
                    let message = text.english();
                    assert_eq!(at, "/path");
                    assert_eq!(
                        message,
                        format!(
                            "“{path}” of a revision cannot be set here. Use Check ▸ Revision ▸ Set author, or approve the revision. \
                             Four eyes need one confirmed path per role."
                        )
                    );
                }
                other => panic!("{other:?}"),
            }
        }
    }
    assert_eq!(lines(e.model()), before);
    let mut e = engine(mini_model());
    let cmd = CreateRevision {
        checker: Some(PartyRole::Checker),
        ..create("V1.0", NewRevisionState::Open)
    };
    assert_eq!(
        invalid_at(e.execute(&cmd).unwrap_err()),
        ("revision.create".into(), "/checker".into())
    );
}

/// `revision.set_author` sets the open revision's author from the GUI; it refuses a released revision,
/// a missing one and the checker's role; from a script origin it is refused with the exposure error.
#[test]
fn set_author_sets_the_open_revision_author_from_a_person_only() {
    let (mut e, v1, v2) = with_history();
    let cmd = SetRevisionAuthor {
        revision: v2,
        role: PartyRole::Author,
    };
    for origin in scripted() {
        let err = e.execute_with(&cmd, Submit::from(origin.clone())).unwrap_err();
        assert_eq!(
            err,
            CmdError::Exposure {
                command: "revision.set_author".into(),
                exposure: Exposure::HumanOnly,
                origin,
            }
        );
    }
    assert_eq!(revision(&e, v2).author, Some(PartyRole::Engineer));
    e.execute_with(&cmd, Submit::from(Origin::Gui)).expect("set");
    assert_eq!(revision(&e, v2).author, Some(PartyRole::Author));
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(revision(&e, v2).author, Some(PartyRole::Engineer));
    let released = SetRevisionAuthor {
        revision: v1,
        ..cmd.clone()
    };
    assert_eq!(
        invalid_at(e.execute(&released).unwrap_err()),
        ("revision.set_author".into(), "/revision".into())
    );
    let missing = SetRevisionAuthor {
        revision: Id::from_uuid(uuid(0xdead)),
        ..cmd
    };
    assert_eq!(
        invalid_at(e.execute(&missing).unwrap_err()),
        ("revision.set_author".into(), "/revision".into())
    );
    // An open revision with a checker (an older file): its role is not the author's.
    let open = Revision {
        checker: Some(PartyRole::Checker),
        ..raw(0x7101, "V1.0", RevisionState::Open)
    };
    let id = open.id;
    let mut e = engine(model_with(None, vec![open]));
    let eyes = SetRevisionAuthor {
        revision: id,
        role: PartyRole::Checker,
    };
    assert_eq!(
        invalid_at(e.execute(&eyes).unwrap_err()),
        ("revision.set_author".into(), "/role".into())
    );
}

/// `revision.withdraw` adds the withdrawal record `v5(revision, "withdrawal")` with the label, `withdraws`
/// and the reason; the released record stays byte for byte; undo removes the record. Refused: an open revision, a
/// blank reason, a second withdrawal, a withdrawal record, a script origin.
#[test]
fn withdraw_adds_a_record_and_leaves_the_released_one() {
    let (mut e, v1, v2) = with_history();
    let line = |e: &Engine, id: Id<Revision>| {
        lines(e.model())
            .into_iter()
            .find(|(k, _)| *k == (Kind::Revision, id.cast()))
            .map(|(_, l)| l)
    };
    let released = line(&e, v1).expect("V1.0");
    let before = lines(e.model());
    for origin in scripted() {
        let err = e
            .execute_with(&withdraw(v1, "Issued in error"), Submit::from(origin))
            .unwrap_err();
        assert!(matches!(err, CmdError::Exposure { .. }), "{err:?}");
    }
    let outcome = e
        .execute_with(&withdraw(v1, "Issued in error"), Submit::from(Origin::Gui))
        .expect("withdrawn")
        .outcome;
    let wid: Id<Revision> = typed(outcome.primary.expect("primary"));
    assert_eq!(wid, ew_ids::v5::revision_withdrawal_id(v1));
    let w = revision(&e, wid);
    assert_eq!(w.state, RevisionState::Withdrawn);
    assert_eq!((w.label.as_str(), w.withdraws), ("V1.0", Some(v1)));
    assert_eq!(w.reason, MlText::neutral("Issued in error"));
    assert!(
        line(&e, wid)
            .expect("record")
            .contains(r#""reason":"Issued in error""#)
    );
    assert_eq!(line(&e, v1).as_deref(), Some(released.as_str()), "byte-identical");
    let err = e.execute(&withdraw(v1, "Again")).unwrap_err();
    assert!(rejected(&err), "{err:?}");
    assert_eq!(
        invalid_at(e.execute(&withdraw(wid, "Gone")).unwrap_err()),
        ("revision.withdraw".into(), "/revision".into())
    );
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), before);
    assert_eq!(
        invalid_at(e.execute(&withdraw(v2, "Open")).unwrap_err()),
        ("revision.withdraw".into(), "/revision".into())
    );
    assert_eq!(
        invalid_at(e.execute(&withdraw(v1, "  ")).unwrap_err()),
        ("revision.withdraw".into(), "/reason".into())
    );
}

// ---------------------------------------------------------------------------------------------------------
// The sign-off

fn approve(revision: Id<Revision>, checker: PartyRole) -> ApproveRevision {
    ApproveRevision {
        revision,
        checker,
        date: Date::new(2025, 6, 2).unwrap(),
        scheme: ident("pre-delivery"),
        packs: vec![ApprovedPack {
            id: ident("EW-CORE"),
            version: ident("0.0.0"),
            sha256: Sha256([7; 32]),
        }],
        waivers_ack: Vec::new(),
        content_digest: Sha256([1; 32]),
    }
}

/// At the command (D-34): `revision.approve` writes the checker and the complete sign-off of the
/// open revision from a person; undo takes both back. Refused: a script origin (exposure), the author's party as
/// checker, a released revision, an open revision without an author, a scheme that does not ship, a waiver that does
/// not exist or is listed twice.
#[test]
fn approve_writes_the_checker_and_the_sign_off_from_a_person_only() {
    let (mut e, v1, v2) = with_history();
    let cmd = approve(v2, PartyRole::Checker);
    for origin in scripted() {
        let err = e.execute_with(&cmd, Submit::from(origin.clone())).unwrap_err();
        assert_eq!(
            err,
            CmdError::Exposure {
                command: "revision.approve".into(),
                exposure: Exposure::HumanOnly,
                origin,
            }
        );
    }
    let before = lines(e.model());
    e.execute_with(&cmd, Submit::from(Origin::Gui)).expect("approved");
    let r = revision(&e, v2);
    assert_eq!(r.checker, Some(PartyRole::Checker));
    let s = r.sign_off.as_ref().expect("signed off");
    assert_eq!(s.checker, Some(PartyRole::Checker));
    assert_eq!(s.content_digest, Some(Sha256([1; 32])));
    assert_eq!(s.date, Date::new(2025, 6, 2).ok());
    assert_eq!(s.scheme.as_ref().map(|x| x.as_str()), Some("pre-delivery"));
    assert_eq!(s.waivers_ack, Some(Vec::new()));
    let packs = s.packs.as_ref().expect("packs");
    assert_eq!(packs.len(), 1);
    assert_eq!(packs[0].id.as_ref().map(|x| x.as_str()), Some("EW-CORE"));
    assert_eq!(packs[0].sha256, Some(Sha256([7; 32])));
    // The sign-off is not content: no revision opened, nothing else changed.
    assert_eq!(e.model().table::<Revision>().len(), 2);
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), before);

    let eyes = approve(v2, PartyRole::Engineer);
    assert_eq!(
        invalid_at(e.execute(&eyes).unwrap_err()),
        ("revision.approve".into(), "/checker".into())
    );
    assert_eq!(
        invalid_at(e.execute(&approve(v1, PartyRole::Checker)).unwrap_err()),
        ("revision.approve".into(), "/revision".into())
    );
    let unknown = ApproveRevision {
        scheme: ident("nightly"),
        ..cmd.clone()
    };
    assert_eq!(
        invalid_at(e.execute(&unknown).unwrap_err()),
        ("revision.approve".into(), "/scheme".into())
    );
    let ghost = ApproveRevision {
        waivers_ack: vec![Id::from_uuid(uuid(0xdead))],
        ..cmd.clone()
    };
    assert_eq!(
        invalid_at(e.execute(&ghost).unwrap_err()),
        ("revision.approve".into(), "/waivers_ack/0".into())
    );
    // A waiver acknowledged once is written; listed twice it is refused.
    let waiver: Id<ew_schema::Waiver> = typed(
        e.execute_with(
            &WaiveFinding {
                rule: ident("EW-POT-004"),
                fingerprint: "0123456789abcdef0123456789abcdef".into(),
                reason: MlText::neutral("Accepted by the customer"),
                author: Some(ident("A. Checker")),
                date: Date::new(2025, 6, 1).unwrap(),
                subject: None,
            },
            Submit::from(Origin::Gui),
        )
        .expect("waived")
        .outcome
        .primary
        .expect("primary"),
    );
    let twice = ApproveRevision {
        waivers_ack: vec![waiver, waiver],
        ..cmd.clone()
    };
    assert_eq!(
        invalid_at(e.execute(&twice).unwrap_err()),
        ("revision.approve".into(), "/waivers_ack/1".into())
    );
    let once = ApproveRevision {
        waivers_ack: vec![waiver],
        ..cmd
    };
    e.execute(&once).expect("approved with the waiver acknowledged");
    assert_eq!(
        revision(&e, v2)
            .sign_off
            .as_ref()
            .and_then(|s| s.waivers_ack.clone()),
        Some(vec![waiver])
    );

    // An open revision without an author: four eyes compare two parties.
    let open = raw(0x7101, "V1.0", RevisionState::Open);
    let id = open.id;
    let mut e = engine(model_with(None, vec![open]));
    assert_eq!(
        invalid_at(e.execute(&approve(id, PartyRole::Checker)).unwrap_err()),
        ("revision.approve".into(), "/revision".into())
    );
}

// ---------------------------------------------------------------------------------------------------------
// The release's stamp

fn release(revision: Id<Revision>) -> ReleaseRevision {
    ReleaseRevision {
        revision,
        released_on: Date::new(2025, 6, 9).unwrap(),
        generation: 7,
        content_digest: Sha256([1; 32]),
        derivation_profile: ident("2027.1"),
        rule_packs: vec![ApprovedPack {
            id: ident("EW-CORE"),
            version: ident("0.0.0"),
            sha256: Sha256([7; 32]),
        }],
        page_digests: [(PAGE_101, ew_schema::Digest128(0x0123))].into_iter().collect(),
        page_digest_recipe: Some(2),
        changed_pages: vec![PAGE_101],
        archive: ReleasedArchive {
            name: "V2.0.ewarchive".into(),
            sha256: Sha256([2; 32]),
        },
        git_tag: Some(ident("ew/rev/V2.0")),
    }
}

/// At the command: `revision.release` stamps the signed-off open revision from a person: state
/// Released, the date kept, and the release record with the sign-off as `approval`, the archive's name and hash, the
/// generation, the content digest, the profile, the packs, the page digests, the changed pages and the tag. It is not
/// undoable (a barrier: the archive and the tag are outside the history). Refused: a script origin (exposure), a
/// revision without a sign-off, a released revision, an archive name with a directory or another extension, a tag
/// that is not `ew/rev/<label>`.
#[test]
fn release_stamps_the_signed_off_revision_from_a_person_only() {
    let (mut e, v1, v2) = with_history();
    assert_eq!(
        invalid_at(e.execute(&release(v2)).unwrap_err()),
        ("revision.release".into(), "/revision".into()),
        "no sign-off yet"
    );
    e.execute(&approve(v2, PartyRole::Checker)).expect("approved");
    let cmd = release(v2);
    for origin in scripted() {
        let err = e.execute_with(&cmd, Submit::from(origin.clone())).unwrap_err();
        assert_eq!(
            err,
            CmdError::Exposure {
                command: "revision.release".into(),
                exposure: Exposure::HumanOnly,
                origin,
            }
        );
    }
    assert_eq!(
        invalid_at(e.execute(&release(v1)).unwrap_err()),
        ("revision.release".into(), "/revision".into())
    );
    for name in ["../V2.0.ewarchive", "V2.0.zip", ".ewarchive", "V 2.0.ewarchive"] {
        let bad = ReleaseRevision {
            archive: ReleasedArchive {
                name: name.into(),
                sha256: Sha256([2; 32]),
            },
            ..cmd.clone()
        };
        assert_eq!(
            invalid_at(e.execute(&bad).unwrap_err()),
            ("revision.release".into(), "/archive/name".into()),
            "{name}"
        );
    }
    let other_tag = ReleaseRevision {
        git_tag: Some(ident("ew/rev/V1.0")),
        ..cmd.clone()
    };
    assert_eq!(
        invalid_at(e.execute(&other_tag).unwrap_err()),
        ("revision.release".into(), "/git_tag".into())
    );

    let sign_off = revision(&e, v2).sign_off.clone().expect("signed off");
    e.execute_with(&cmd, Submit::from(Origin::Gui)).expect("released");
    let r = revision(&e, v2);
    assert_eq!(r.state, RevisionState::Released);
    assert_eq!(
        r.date,
        Date::new(2025, 4, 14).ok(),
        "the revision's own date is kept"
    );
    let record = r.release.clone().expect("the release record");
    assert_eq!(record.approval, Some(sign_off));
    let archive = record.archive.clone().expect("the archive");
    assert_eq!(archive.name.as_deref(), Some("V2.0.ewarchive"));
    assert_eq!(archive.sha256, Some(Sha256([2; 32])));
    assert_eq!(record.generation, Some(7));
    assert_eq!(record.content_digest, Some(Sha256([1; 32])));
    assert_eq!(
        record.derivation_profile.as_ref().map(|p| p.as_str()),
        Some("2027.1")
    );
    assert_eq!(record.git_tag.as_ref().map(|t| t.as_str()), Some("ew/rev/V2.0"));
    assert_eq!(record.released_on, Date::new(2025, 6, 9).ok());
    assert_eq!(record.changed_pages, Some(vec![PAGE_101]));
    assert_eq!(
        record
            .page_digests
            .as_ref()
            .and_then(|d| d.get(&PAGE_101).copied()),
        Some(ew_schema::Digest128(0x0123))
    );
    assert_eq!(record.page_digest_recipe, Some(2));
    assert!(record.wires.is_some(), "release records numbered wires");
    let packs = record.rule_packs.clone().expect("packs");
    assert_eq!(packs.len(), 1);
    assert_eq!(packs[0].sha256, Some(Sha256([7; 32])));
    // A barrier: the stamp is not undone.
    assert!(e.undo(&Origin::Gui).is_err());
    assert_eq!(revision(&e, v2).state, RevisionState::Released);
    assert_eq!(
        invalid_at(e.execute(&cmd).unwrap_err()),
        ("revision.release".into(), "/revision".into()),
        "released once"
    );
}
