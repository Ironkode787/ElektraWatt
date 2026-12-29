// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The generic unknown-member test (doc 05 §3.1: every JSON object of the format keeps members it does not
//! know, written last in byte order): `"zz_unknown":1` is injected into every object of every example line
//! and document, one object at a time. A result that parses must write back byte for byte; one that does
//! not may only refuse at the injected object, and only the objects named in `REFUSES` may refuse.

use crate::common;

use std::collections::BTreeSet;

use common::fill;
use common::lines::{DOC05_LINES, DOC05_PART, GOLDEN, GOLDEN_LIB, MEMBERS, MEMBERS_LIB};
use ew_schema::{LibDocument, Record};

/// One JSON object found in a text.
struct Obj {
    /// Byte offset of its closing `}`.
    close: usize,
    /// Whether it has no members.
    empty: bool,
    /// Its JSON Pointer, relative to the text.
    pointer: String,
}

/// Scans `text` (one JSON value) and returns every object in it, in document order.
fn objects(text: &str) -> Vec<Obj> {
    struct Scanner<'a> {
        text: &'a [u8],
        pos: usize,
        out: Vec<Obj>,
    }
    impl Scanner<'_> {
        fn skip_ws(&mut self) {
            while self.text[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
        }

        /// Reads a string starting at the opening quote; returns its unescaped content.
        fn string(&mut self) -> String {
            let start = self.pos;
            assert_eq!(self.text[self.pos], b'"');
            self.pos += 1;
            let mut escaped = false;
            loop {
                let b = self.text[self.pos];
                self.pos += 1;
                match (escaped, b) {
                    (true, _) => escaped = false,
                    (false, b'\\') => escaped = true,
                    (false, b'"') => break,
                    _ => {}
                }
            }
            serde_json::from_slice(&self.text[start..self.pos]).unwrap()
        }

        fn value(&mut self, pointer: &str) {
            self.skip_ws();
            match self.text[self.pos] {
                b'{' => {
                    self.pos += 1;
                    let slot = self.out.len();
                    self.out.push(Obj {
                        close: 0,
                        empty: true,
                        pointer: pointer.to_owned(),
                    });
                    loop {
                        self.skip_ws();
                        if self.text[self.pos] == b'}' {
                            self.out[slot].close = self.pos;
                            self.pos += 1;
                            return;
                        }
                        if self.text[self.pos] == b',' {
                            self.pos += 1;
                            self.skip_ws();
                        }
                        self.out[slot].empty = false;
                        let key = self.string();
                        self.skip_ws();
                        assert_eq!(self.text[self.pos], b':');
                        self.pos += 1;
                        let child = format!("{pointer}/{}", key.replace('~', "~0").replace('/', "~1"));
                        self.value(&child);
                    }
                }
                b'[' => {
                    self.pos += 1;
                    let mut index = 0;
                    loop {
                        self.skip_ws();
                        if self.text[self.pos] == b']' {
                            self.pos += 1;
                            return;
                        }
                        if self.text[self.pos] == b',' {
                            self.pos += 1;
                        }
                        self.value(&format!("{pointer}/{index}"));
                        index += 1;
                    }
                }
                b'"' => {
                    self.string();
                }
                _ => {
                    while !matches!(self.text[self.pos], b',' | b']' | b'}')
                        && !self.text[self.pos].is_ascii_whitespace()
                    {
                        self.pos += 1;
                    }
                }
            }
        }
    }
    let mut scanner = Scanner {
        text: text.as_bytes(),
        pos: 0,
        out: Vec::new(),
    };
    scanner.value("");
    assert_eq!(scanner.pos, text.len(), "trailing text after the value");
    scanner.out
}

/// `line` with `"zz_unknown":1` as the last member of `object`.
fn inject(line: &str, object: &Obj) -> String {
    let member = if object.empty {
        r#""zz_unknown":1"#
    } else {
        r#","zz_unknown":1"#
    };
    format!("{}{member}{}", &line[..object.close], &line[object.close..])
}

/// The place of `object` in a text of kind `kind`: its pointer without the numbers of a list, an ID as `*`.
fn place(kind: &str, object: &Obj) -> String {
    let named = object.pointer.split('/').filter(|p| p.parse::<u32>().is_err());
    let named = named.map(|p| if p.parse::<ew_ids::Uuid>().is_ok() { "*" } else { p });
    format!("{kind}{}", named.collect::<Vec<_>>().join("/"))
}

/// The objects that take no unknown member: the wrapper of a choice (`{"cp": ...}`), the texts of a language map, a map
/// keyed by names or IDs, and the values that are written whole (a grid, a pose, a pen). Every other object of the
/// format keeps one; a type that must refuse it is named here.
const REFUSES: &str = "\
    bond/a bond/b carrier/params channel/address channel/binding channel/comment committed_route/way \
    connection/a connection/b connection/kind connection/kind/fluid/length connection/number \
    device/assembly/configs/label device/cable/length device/function_text device/plc_module/slot \
    device/plc_module/start/output device/strip/groups/label enclosure/pose exchange_record/fields \
    fndef/internal/kind fndef/meta/confidence fndef/valve_model/sections/actuation/actuator \
    fndef/valve_model/sections/positions/paths form/cells/label form/cells/overflow \
    form/data/grid/header_fill form/data/grid/line/pen form/grid/columns/width form/grid/header_band \
    form/grid/rows/height function/bus_port/address function/bus_port/address/value function/kind \
    import_lineage/anchor import_run/record_hashes junction/style logical_net/master macro/description \
    macro/name medium/name medium_def/at mounting_surface/frame page/description_override page/grid \
    page/scale page/title page_item/kind page_item/kind/graphic/shape part/description \
    part/mech/holes/hole part/meta/status part/sections/bus/ports/signals part/sections/cable_cores/csa \
    part/sections/fluid/transform \
    part/variants/description part/variants/name placement/carrier placement/pose potential_def/at \
    project/master/description project/settings/text_styles report_block/empty \
    report_block/empty/one_page report_block/source report_block/title revision/description \
    revision/page_notes/description revision/release/page_digests revision/release/wires/number section/title \
    structure_node/description surface_feature/hole \
    surface_feature/purpose symbol/anchor symbol/graphics symbol/graphics/rect/stroke/colour \
    symbol/graphics/rect/stroke/pen symbol/grid symbol/name symbol/text_slots/kind waiver/reason";

/// The objects that take an unknown member and lose it: the forms of a choice written with their members in place (a
/// hole, a valve's path, an actuator, a change of the medium), a `Copy` asset reference (`part/documents/file`), and a
/// message kind inside another have no place for one. An entry goes when its form has.
const LOSES: &str = "\
    fndef/valve_model/sections/actuation/actuator/manual_override \
    fndef/valve_model/sections/actuation/actuator/pilot \
    fndef/valve_model/sections/actuation/actuator/solenoid \
    fndef/valve_model/sections/positions/paths/flow fndef/valve_model/sections/positions/paths/open \
    import_run/entries/args/reason part/documents/file part/sections/fluid/transform/ejector \
    part/sections/fluid/transform/regulator surface_feature/hole/rect surface_feature/hole/round";

fn examples() -> Vec<(String, bool)> {
    let mut all: Vec<(String, bool)> = DOC05_LINES.iter().map(|l| (fill(l), false)).collect();
    all.extend(GOLDEN.iter().chain(MEMBERS).map(|l| (fill(l), false)));
    all.extend(GOLDEN_LIB.iter().chain(MEMBERS_LIB).map(|l| (fill(l), true)));
    all.push((fill(DOC05_PART), true));
    all
}

#[test]
fn the_scanner_finds_every_object_with_its_pointer() {
    let text = r#"{"a":{"b":[{"c":{}},1,"x{}",{"d\"":[]}]},"e/f":{}}"#;
    let found = objects(text);
    let got: Vec<(&str, bool)> = found.iter().map(|o| (o.pointer.as_str(), o.empty)).collect();
    assert_eq!(
        got,
        [
            ("", false),
            ("/a", false),
            ("/a/b/0", false),
            ("/a/b/0/c", true),
            ("/a/b/3", false),
            ("/e~1f", true)
        ]
    );
    let injected = inject(text, &found[3]);
    assert!(injected.contains(r#""c":{"zz_unknown":1}"#), "{injected}");
    assert!(serde_json::from_str::<serde_json::Value>(&inject(text, &found[0])).is_ok());
}

#[test]
fn an_unknown_member_survives_in_every_extensible_object() {
    let (mut refuses, mut loses) = (BTreeSet::new(), BTreeSet::new());
    for (text, library) in examples() {
        let kind = &text[7..7 + text[7..].find('"').unwrap()];
        for object in objects(&text) {
            let modified = inject(&text, &object);
            let result: Result<String, ew_schema::SchemaError> = if library {
                LibDocument::from_json(&modified).map(|d| serde_json::to_string(&d).unwrap())
            } else {
                Record::from_json(&modified).map(|r| serde_json::to_string(&r).unwrap())
            };
            let at = &object.pointer;
            match result {
                Ok(written) if written == modified => {}
                Ok(written) => {
                    assert_eq!(
                        written, text,
                        "more than the member at \"{at}\" was lost, or it moved"
                    );
                    loses.insert(place(kind, &object));
                }
                Err(err) => {
                    let path = err.path().unwrap_or_else(|| {
                        panic!("error without a path for the object at \"{at}\": {err}\n{modified}")
                    });
                    // An object inside the payload of a known variant (`{"one_page": {"en-GB": …}}`, or a
                    // non-extensible enum value such as `pen` below `rect`) that cannot take the member makes
                    // the variant malformed; the error is reported at the enum value that wraps the payload.
                    let payload_of_variant = matches!(
                        &err,
                        ew_schema::SchemaError::MalformedVariant(m)
                            if at.starts_with(&format!("{}/{}", m.path, m.variant))
                    );
                    assert!(
                        path == *at || path == format!("{at}/zz_unknown") || payload_of_variant,
                        "the error for the object at \"{at}\" points at \"{path}\": {err}\n{modified}"
                    );
                    refuses.insert(place(kind, &object));
                }
            }
        }
    }
    let named = |places: &'static str| places.split_whitespace().map(str::to_owned).collect();
    assert_eq!(loses, named(LOSES), "the objects that lose an unknown member");
    let listed: BTreeSet<String> = named(REFUSES);
    let news: Vec<_> = refuses.difference(&listed).collect();
    let gone: Vec<_> = listed.difference(&refuses).collect();
    assert!(
        news.is_empty() && gone.is_empty(),
        "refuse it, not listed: {news:?}; listed, keep it: {gone:?}"
    );
}
