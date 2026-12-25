// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A type of the workspace that refuses a value inside its own `Deserialize` keeps its own error through every reader:
//! serde's `custom` takes a message, and the one place that asks ([`refused_cause`]) names the type's error, so a person
//! is told the cause in the words of the program and not in the reader's English. One row per type, for the strict
//! reader ([`SchemaError::Cause`]) and for a reader that has no place (`serde_json`'s).

use ew_ids::Id;
use ew_mltext::{Ident, LangTag, MlText, TextError};
use ew_rds::{Aspect, LetterCode, RdsError, UnknownAspect};
use ew_schema::{
    Arrangement, Bounds, Cause, ColourCode, ColourSpec, Conflict, Csa, Date, Digest128, LibDocument,
    MalformedVariant, Rgb, SchemaError, Sha256, Slot, TechVal, ValueCause, from_value_tracked, refused_cause,
};
use ew_units::{Dec3, Grid, Nm, Pose3, Quat9, UnitsError};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::common::fill;
use crate::common::lines::GOLDEN_LIB;

/// The error the strict reader gives for `value` read as a `T`.
fn refused<T: DeserializeOwned>(value: Value) -> SchemaError {
    match from_value_tracked::<T>(&value) {
        Ok(_) => panic!("{value} was read"),
        Err(e) => e,
    }
}

/// The typed cause of a value at the root, which is what a type of ours refuses with.
fn cause(cause: Cause) -> SchemaError {
    SchemaError::Cause {
        path: String::new(),
        cause,
    }
}

/// A known variant whose payload a type of ours refuses: the variant's own finding, with the type's error kept.
fn malformed(variant: &str, why: Cause) -> SchemaError {
    SchemaError::MalformedVariant(MalformedVariant {
        path: String::new(),
        variant: variant.to_owned(),
        message: why.to_string(),
        cause: Some(why),
    })
}

/// What a reader that keeps no place (`serde_json`'s) finds as the cause of a failed read of `text` as a `T`: what
/// every conversion of a serde error into words asks, by the message of the error.
fn untracked<T: DeserializeOwned>(text: &str) -> Option<Cause> {
    let message = match serde_json::from_str::<T>(text) {
        Ok(_) => panic!("{text} was read"),
        Err(e) => e.to_string(),
    };
    let body = message
        .rsplit_once(" at line ")
        .map_or(message.as_str(), |(body, _)| body);
    refused_cause(body)
}

/// One row of the table below: `text` is refused as a `T` for `why`, by the reader that keeps no place and, where the
/// reader of values can hold it (`as_value`), by the strict one.
fn refuses<T: DeserializeOwned>(name: &str, text: &str, as_value: bool, why: Cause) {
    if as_value {
        let value = serde_json::from_str(text).expect("a JSON text");
        assert_eq!(refused::<T>(value), cause(why.clone()), "{name}: {text}");
    }
    assert_eq!(untracked::<T>(text), Some(why), "{name}, without a place: {text}");
}

/// Every type of the workspace that refuses in its own `Deserialize` keeps its typed error. A new one is a row.
#[test]
fn every_type_keeps_the_reason_it_refuses_for() {
    macro_rules! rows {
        ($as_value:literal: $($t:ty, $text:expr => $why:expr;)+) => {
            $(refuses::<$t>(stringify!($t), $text, $as_value, $why);)+
        };
    }
    use Cause::{Rds, Text, Units};
    let value = Cause::Value;
    rows! { true:
        Ident, r#""""# => Text(TextError::EmptyIdent);
        Ident, r#"" x""# => Text(TextError::SurroundingWhitespace);
        Ident, r#""a\tb""# => Text(TextError::ControlCharacter);
        Ident, "\"e\u{301}\"" => Text(TextError::NotNfc);
        MlText, "\"e\u{301}\"" => Text(TextError::NotNfc);
        MlText, r#"{"nl":""}"# => Text(TextError::EmptyLanguageText);
        MlText, "{\"nl\":\"e\u{301}\"}" => Text(TextError::NotNfc);
        MlText, "{}" => Text(TextError::NoLanguages);
        MlText, r#"{"!":"x"}"# => Text(TextError::InvalidLangTag);
        MlText, r#"{"nl_NL":"x"}"# => Text(TextError::NonCanonicalLangTag);
        LangTag, r#""!""# => Text(TextError::InvalidLangTag);
        LangTag, r#""NL-nl""# => Text(TextError::NonCanonicalLangTag);
        Id<()>, r#""not-an-id""# => Cause::Id(ew_ids::ParseIdError);
        Aspect, r#""nope""# => Cause::Aspect(UnknownAspect);
        LetterCode, r#""a1""# => Rds(RdsError::InvalidLetterCode);
        Nm, "9007199254740993" => Units(UnitsError::IntegerOutOfRange);
        Dec3, r#""1.2.3""# => Units(UnitsError::InvalidDecimal);
        Dec3, r#""1.50""# => Units(UnitsError::NonCanonicalDecimal);
        Grid, r#"{"num":0,"den":1}"# => Units(UnitsError::ZeroGrid);
        Grid, r#"{"num":1,"den":2}"# => Units(UnitsError::GridTooFine);
        Quat9, "[0,0,0,0]" => Units(UnitsError::NotUnitQuaternion);
        Date, r#""2026-13-45""# => value(ValueCause::Date);
        Sha256, r#""x""# => value(ValueCause::Hash);
        ColourSpec, "[]" => value(ValueCause::ColourCount);
        Bounds, "[[5,5],[0,0]]" => value(ValueCause::ReversedRect);
        Rgb, r#""red""# => value(ValueCause::Rgb("red".into()));
        Digest128, r#""xyz""# => value(ValueCause::Digest("xyz".into()));
        Conflict, r#"{"id":"00000000-0000-7000-8000-000000000001","kind":"page"}"# => value(ValueCause::ConflictShape);
    }
    // A member twice, or languages out of order, can be written but not held in a value.
    rows! { false:
        MlText, r#"{"nl":"x","en":"y"}"# => Text(TextError::UnsortedLanguages);
        Grid, r#"{"num":4,"num":2,"den":1}"# => Units(UnitsError::DuplicateGridMember);
        Pose3, r#"{"t":[0,0,0],"t":[0,0,0],"q":[1000000000,0,0,0]}"# => Units(UnitsError::DuplicatePoseMember);
    }
}

/// The place of a refused member is the place in the document, as for every error of the strict reader.
#[test]
fn a_refused_member_names_its_place() {
    assert_eq!(
        refused::<Arrangement>(json!({"name": " x"})),
        SchemaError::Cause {
            path: "/name".into(),
            cause: Cause::Text(TextError::SurroundingWhitespace),
        }
    );
}

/// A known variant whose payload one of these types refuses keeps the type's error in the variant's finding.
#[test]
fn a_malformed_variant_keeps_the_error_of_the_type_that_refused_its_payload() {
    assert_eq!(
        refused::<Csa>(json!("1x")),
        malformed("mm2", Cause::Units(UnitsError::InvalidDecimal))
    );
    assert_eq!(
        refused::<ColourCode>(json!(" X")),
        malformed("company", Cause::Text(TextError::SurroundingWhitespace))
    );
    assert_eq!(
        refused::<Slot>(json!("6BA7B810-9DAD-11D1-80B4-00C04FD430C8")),
        malformed("node", Cause::Id(ew_ids::ParseIdError))
    );
    assert_eq!(
        refused::<TechVal>(json!(" x")),
        malformed("ident", Cause::Text(TextError::SurroundingWhitespace))
    );
}

/// A structured error of the schema's own readers that a reader without a place passes on as its message is told as what
/// it is: a slot twice.
#[test]
fn a_structured_error_a_reader_without_a_place_passes_on_is_recovered() {
    let message = serde_json::from_value::<Arrangement>(json!({"name": "some", "slots": [1, 1]}))
        .expect_err("refused")
        .to_string();
    assert_eq!(
        refused_cause(&message),
        Some(Cause::Schema(Box::new(SchemaError::SlotListedTwice {
            path: "/slots/1".into(),
            arrangement: "some".into(),
            slot: 1,
        })))
    );
}

/// An error a read left cannot be taken by a later one: it is taken once, whether it fits or not, and only by the
/// message it is the error of. A read that recovers from a refusal (the program drops the error and goes on) and one
/// that fails for another reason never answer with the cause the first left.
#[test]
fn a_cause_cannot_outlive_its_read() {
    // A read that recovers: the error is dropped, and the cause stays behind.
    assert!(serde_json::from_value::<Aspect>(json!("nope")).ok().is_none());
    // A second read fails for a reason that is not ours: its answer is the reader's own, not the cause left behind.
    let foreign = serde_json::from_value::<u8>(json!(300))
        .expect_err("out of range")
        .to_string();
    assert_eq!(refused_cause(&foreign), None);
    // Taken once, whether it fitted or not: the cause the recovering read left went with that answer.
    assert_eq!(refused_cause(&UnknownAspect.to_string()), None);
    // A cause is taken once, by the message that is its own.
    assert!(serde_json::from_value::<Ident>(json!(" x")).is_err());
    let own = TextError::SurroundingWhitespace.to_string();
    assert_eq!(
        refused_cause(&own),
        Some(Cause::Text(TextError::SurroundingWhitespace))
    );
    assert_eq!(refused_cause(&own), None);
    // A read of a type of ours begins by clearing what an earlier read of its crate left.
    assert!(serde_json::from_value::<Ident>(json!(" x")).is_err());
    assert!(serde_json::from_value::<Ident>(json!("fine")).is_ok());
    assert_eq!(refused_cause(&own), None);
    // The strict reader begins clean too, and a refusal that is not a type's is the reader's own.
    assert!(serde_json::from_value::<Ident>(json!(" x")).is_err());
    assert!(matches!(refused::<u8>(json!(300)), SchemaError::Invalid { .. }));
    assert_eq!(refused_cause(&own), None);
    // The English message of every other reader stays what it was.
    assert_eq!(
        serde_json::from_value::<MlText>(json!("e\u{301}"))
            .unwrap_err()
            .to_string(),
        "text is not in Unicode Normalization Form C"
    );
}

/// An arrangement's slots are a set: a file lists them in any order, the program holds them in the stored order (the
/// order of the numbers' text, 10 before 2), and a file out of order reads to the record the same file in order reads
/// to. A slot listed twice is a slip that is refused, with the arrangement and the slot named.
#[test]
fn an_arrangement_reads_its_slots_in_any_order() {
    let some = |slots: Value| from_value_tracked::<Arrangement>(&json!({"name": "some", "slots": slots}));
    let ordered = some(json!([0, 1, 10, 2])).expect("stored order");
    assert_eq!(ordered.slots.as_slice(), [0, 1, 10, 2]);
    for listed in [json!([2, 10, 0, 1]), json!([0, 1, 2, 10]), json!([10, 2, 1, 0])] {
        assert_eq!(some(listed).expect("any order"), ordered);
    }
    assert_eq!(
        refused::<Arrangement>(json!({"name": "some", "slots": [0, 1, 1]})),
        SchemaError::SlotListedTwice {
            path: "/slots/2".into(),
            arrangement: "some".into(),
            slot: 1,
        }
    );
    assert_eq!(
        refused::<Arrangement>(json!({"name": "some", "slots": [3, 4, 5, 3]})),
        SchemaError::SlotListedTwice {
            path: "/slots/3".into(),
            arrangement: "some".into(),
            slot: 3,
        }
    );
    // The reader that keeps no place (serde_json's) says the arrangement and the slot in its message.
    let message = serde_json::from_value::<Arrangement>(json!({"name": "some", "slots": [2, 2]}))
        .unwrap_err()
        .to_string();
    assert_eq!(message, "text arrangement \"some\" lists slot 2 twice");
}

/// A library document whose arrangement is out of the stored order reads to the same record as the same document in
/// order; one that lists a slot twice is refused, naming the arrangement and the slot: what a library's check shows.
#[test]
fn a_library_document_out_of_the_stored_order_reads_to_the_same_record() {
    let in_order = fill(GOLDEN_LIB[1]).replace(r#""slots":[0,1]"#, r#""slots":[0,1,10,2]"#);
    let out_of_order = in_order.replace(r#""slots":[0,1,10,2]"#, r#""slots":[2,10,1,0]"#);
    let held = LibDocument::from_json(&in_order).expect("stored order");
    assert_eq!(LibDocument::from_json(&out_of_order).expect("any order"), held);
    // What is written is the stored order: no byte of a file already in it changes.
    let LibDocument::Symbol(symbol) = &held else {
        panic!("a symbol")
    };
    assert_eq!(symbol.item.arrangements[0].slots.as_slice(), [0, 1, 10, 2]);
    let twice = in_order.replace(r#""slots":[0,1,10,2]"#, r#""slots":[2,10,2]"#);
    let message = LibDocument::from_json(&twice).unwrap_err().to_string();
    assert_eq!(message, "text arrangement \"full\" lists slot 2 twice");
}
