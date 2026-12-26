// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! An open refused card words its refusal when it is shown, so it follows a language switch.

use super::*;
use crate::properties::{Card, MacroInsert, PendingEdit};
use crate::shell::CardOrigin;
use crate::shell::ShellModel;

/// A card of `origin` whose preview of `name` was refused with `refusal`.
fn refused(name: &str, refusal: PreviewRefusal, origin: CardOrigin) -> Card {
    Card {
        preview: PreviewState {
            base_rev: 0,
            command: Value::Null,
            name: name.to_owned(),
            result: Err(refusal),
            derived: Default::default(),
        },
        edit: PendingEdit::for_command(AnyCommand {
            name: name.to_owned(),
            params: Value::Null,
        }),
        targets: 0,
        changes: 0,
        reason: key!("reason-macro-insert"),
        origin,
        page_delete: None,
    }
}

/// An open refused card words its refusal when it is shown, so a language switch words it again, whole, with no
/// new preview: a macro card refused by a prevent rule in its lead line and in its refusal, which the rule's code
/// leads; the grid's refusal of a target it has no section for, "target 2" in English and "doel 2" in Dutch.
#[test]
fn a_refused_card_follows_a_language_switch() {
    let mut shell = ShellModel::for_tests();
    let prevented = CmdError::Prevented {
        rule: "EW-CORE-052".to_owned(),
        keys: Vec::new(),
        text: Box::new(ew_commands::text!("refusal-params-no-target")),
    };
    let insert = MacroInsert {
        key: String::new(),
        name: "PSU".to_owned(),
        page: ew_api::output::Uuid::nil(),
        at: (0, 0),
        instance: ew_api::output::Uuid::nil(),
        value_set: None,
        value_sets: Vec::new(),
        fields: Vec::new(),
        conflicts: Vec::new(),
    };
    let macro_card = refused(
        "macro.insert",
        PreviewRefusal::command_rule_first(prevented),
        CardOrigin::Parts(crate::shell::parts::dialogs::PartsCardOrigin::Macro(Box::new(
            insert,
        ))),
    );
    let target_twice = CmdError::invalid_params(
        "fields.set",
        "/targets/1",
        ew_commands::text!("refusal-params-target-twice"),
    );
    let grid = refused(
        "fields.set",
        shell.refusal(&target_twice, None),
        CardOrigin::Properties(crate::shell::properties::dialogs::PropertiesCardOrigin::Properties),
    );
    // Each card's lead line with its rule, and its refusal (its Apply's reason, its status, the transcript).
    let read = |c: &Card| {
        let lead = c.failed_lead().expect("a refused card's lead");
        (lead.text, lead.rule, c.preview.refusal_words())
    };
    let english = [read(&macro_card), read(&grid)];
    assert!(strings::set_locale("nl"));
    let dutch = [read(&macro_card), read(&grid)];
    assert!(strings::set_locale("en"));
    let rule = Some("EW-CORE-052".to_owned());
    let some = |s: &str| Some(s.to_owned());
    assert_eq!(
        english,
        [
            (
                "The macro cannot be inserted here: specify at least one target".to_owned(),
                rule.clone(),
                some("EW-CORE-052: specify at least one target"),
            ),
            (
                "failed: on target 2: the target is listed twice".to_owned(),
                None,
                some("on target 2: the target is listed twice"),
            ),
        ]
    );
    assert_eq!(
        dutch,
        [
            (
                "De macro kan hier niet worden ingevoegd: geef ten minste één doel op".to_owned(),
                rule,
                some("EW-CORE-052: geef ten minste één doel op"),
            ),
            (
                "mislukt: op doel 2: het doel staat twee keer in de lijst".to_owned(),
                None,
                some("op doel 2: het doel staat twee keer in de lijst"),
            ),
        ]
    );
    shell.shutdown();
}
