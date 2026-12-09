// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A type of the workspace that refuses a value inside its own `Deserialize` keeps its own error through the strict
//! reader: serde's `custom` takes a message, and the reader names the type's error ([`SchemaError::Cause`]), so a
//! person is told the cause in the words of the program and not in the reader's English. One test per type.

use ew_ids::Id;
use ew_mltext::{Ident, LangTag, MlText, TextError};
use ew_rds::{Aspect, LetterCode, RdsError, UnknownAspect};
use ew_schema::{
    Arrangement, Bounds, Cause, ColourCode, ColourSpec, Csa, Date, LibDocument, MalformedVariant,
    SchemaError, Sha256, Slot, TechVal, from_value_tracked,
};
use ew_units::{Dec3, Grid, Nm, Quat9, UnitsError};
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

#[test]
fn an_identifier_keeps_the_reason_it_is_refused_for() {
    for (value, why) in [
        (json!(""), TextError::EmptyIdent),
        (json!(" x"), TextError::SurroundingWhitespace),
        (json!("a\tb"), TextError::ControlCharacter),
        (json!("e\u{301}"), TextError::NotNfc),
    ] {
        assert_eq!(refused::<Ident>(value), cause(Cause::Text(why)));
    }
}

#[test]
fn a_multilingual_text_keeps_the_reason_it_is_refused_for() {
    for (value, why) in [
        (json!("e\u{301}"), TextError::NotNfc),
        (json!({"nl": ""}), TextError::EmptyLanguageText),
        (json!({"nl": "e\u{301}"}), TextError::NotNfc),
        (json!({}), TextError::NoLanguages),
        (json!({"!": "x"}), TextError::InvalidLangTag),
        (json!({"nl_NL": "x"}), TextError::NonCanonicalLangTag),
    ] {
        assert_eq!(refused::<MlText>(value), cause(Cause::Text(why)));
    }
}

#[test]
fn a_language_tag_keeps_the_reason_it_is_refused_for() {
    assert_eq!(
        refused::<LangTag>(json!("!")),
        cause(Cause::Text(TextError::InvalidLangTag))
    );
    assert_eq!(
        refused::<LangTag>(json!("NL-nl")),
        cause(Cause::Text(TextError::NonCanonicalLangTag))
    );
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

#[test]
fn an_id_keeps_its_error() {
    assert_eq!(
        refused::<Id<()>>(json!("not-an-id")),
        cause(Cause::Id(ew_ids::ParseIdError))
    );
}

#[test]
fn an_aspect_keeps_its_error() {
    assert_eq!(
        refused::<Aspect>(json!("nope")),
        cause(Cause::Aspect(UnknownAspect))
    );
}

#[test]
fn a_letter_code_keeps_its_error() {
    assert_eq!(
        refused::<LetterCode>(json!("a1")),
        cause(Cause::Rds(RdsError::InvalidLetterCode))
    );
}

#[test]
fn a_length_keeps_its_error() {
    assert_eq!(
        refused::<Nm>(json!(9_007_199_254_740_993_u64)),
        cause(Cause::Units(UnitsError::IntegerOutOfRange))
    );
}

#[test]
fn a_decimal_keeps_its_error() {
    assert_eq!(
        refused::<Dec3>(json!("1.2.3")),
        cause(Cause::Units(UnitsError::InvalidDecimal))
    );
    assert_eq!(
        refused::<Dec3>(json!("1.50")),
        cause(Cause::Units(UnitsError::NonCanonicalDecimal))
    );
}

#[test]
fn a_grid_step_keeps_its_error() {
    assert_eq!(
        refused::<Grid>(json!({"num": 0, "den": 1})),
        cause(Cause::Units(UnitsError::ZeroGrid))
    );
    assert_eq!(
        refused::<Grid>(json!({"num": 1, "den": 2})),
        cause(Cause::Units(UnitsError::GridTooFine))
    );
}

#[test]
fn a_rotation_keeps_its_error() {
    assert_eq!(
        refused::<Quat9>(json!([0, 0, 0, 0])),
        cause(Cause::Units(UnitsError::NotUnitQuaternion))
    );
}

/// The value types of the schema that refuse in their own `Deserialize` are typed errors of the schema, not the
/// reader's message.
#[test]
fn a_date_a_hash_a_colour_and_a_rectangle_keep_their_errors() {
    assert_eq!(refused::<Date>(json!("2026-13-45")), SchemaError::InvalidDate);
    assert_eq!(refused::<Sha256>(json!("x")), SchemaError::InvalidHash);
    assert_eq!(refused::<ColourSpec>(json!([])), SchemaError::ColourCount);
    assert_eq!(
        refused::<Bounds>(json!([[5, 5], [0, 0]])),
        SchemaError::ReversedRect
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

/// The typed error is taken by the message it is the error of: one left behind by a reader that does not ask for it
/// (serde_json's) never names a later refusal that is another's.
#[test]
fn a_typed_error_is_taken_only_by_its_own_message() {
    assert!(serde_json::from_value::<Ident>(json!(" x")).is_err());
    assert!(matches!(refused::<u8>(json!(300)), SchemaError::Invalid { .. }));
    // The English message of every other reader stays what it was.
    assert_eq!(
        serde_json::from_value::<MlText>(json!("e\u{301}"))
            .unwrap_err()
            .to_string(),
        "text is not in Unicode Normalization Form C"
    );
}

/// A hand-written arrangement whose slots are not in the stored order (the order of their text: 10 before 2) names the
/// arrangement and the slot, and the one that is stored so reads.
#[test]
fn an_arrangement_names_itself_and_the_slot_that_stands_out_of_order() {
    assert_eq!(
        refused::<Arrangement>(json!({"name": "some", "slots": [2, 10]})),
        SchemaError::SlotOutOfOrder {
            path: "/slots/1".into(),
            arrangement: "some".into(),
            slot: 10,
            after: 2,
        }
    );
    assert_eq!(
        refused::<Arrangement>(json!({"name": "some", "slots": [0, 1, 1]})),
        SchemaError::SlotListedTwice {
            path: "/slots/2".into(),
            arrangement: "some".into(),
            slot: 1,
        }
    );
    let stored: Arrangement =
        from_value_tracked(&json!({"name": "some", "slots": [0, 1, 10, 2]})).expect("stored order");
    assert_eq!(stored.slots.as_slice(), [0, 1, 10, 2]);
    // The reader that keeps no place (serde_json's) says both in its message.
    let message = serde_json::from_value::<Arrangement>(json!({"name": "some", "slots": [2, 10]}))
        .unwrap_err()
        .to_string();
    assert!(
        message.contains("\"some\"") && message.contains("slot 10") && message.contains("after slot 2"),
        "{message}"
    );
}

/// A library document that holds such an arrangement is refused with the same words, at its place in the document: the
/// finding of a library's check.
#[test]
fn a_library_document_names_the_arrangement_and_its_place() {
    let symbol = fill(GOLDEN_LIB[1]).replace(r#""slots":[0,1]"#, r#""slots":[2,10]"#);
    let message = LibDocument::from_json(&symbol).unwrap_err().to_string();
    assert!(
        message.contains("text arrangement \"full\": slot 10 stands out of order, after slot 2")
            && message.contains("\"/arrangements/0/slots/1\""),
        "{message}"
    );
}
