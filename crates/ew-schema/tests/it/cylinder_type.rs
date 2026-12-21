// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A cylinder's piston diameter and stroke read from its type (doc 07 §5.14.3 rule 2): one rule, which reads a type
//! written series-piston-stroke and misreads no other. The codes are made up.

use ew_schema::CylinderData;

#[test]
fn a_type_written_series_piston_stroke_reads_its_piston_and_stroke() {
    assert_eq!(CylinderData::sizes_of_type("CY-32-100-PPV-A"), Some((32, 100)));
    // A letter group after the series is passed; leading zeros read.
    assert_eq!(CylinderData::sizes_of_type("CY-S-10-25-P"), Some((10, 25)));
    assert_eq!(CylinderData::sizes_of_type("CY-040-0250"), Some((40, 250)));
}

#[test]
fn a_type_with_no_such_pair_reads_nothing() {
    for code in [
        "ABC32-100Z",
        "XY-S032-0100",
        "CY-32-X-100",
        "32-100",
        "CY-0-100",
        "CY-32",
        "",
        "AB40-250",
        // A third number: which two are the piston and the stroke cannot be told.
        "XY-40-16-160-A",
        "XY-32-100-A-2",
    ] {
        assert_eq!(CylinderData::sizes_of_type(code), None, "{code}");
    }
}
