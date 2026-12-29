// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The members of the format, walked: every example line of `common::lines` is read whole, nothing of it left unread or
//! kept as an unknown word, and is written back byte for byte, also when its members come in another order. What a newer
//! format may add is a table of its own; so are the members a reader refuses to miss and the forms that are written
//! shorter than they were read. A new member is a line of `MEMBERS` or `MEMBERS_LIB`, not a test.

use std::collections::BTreeMap;

use crate::common;

use common::fill;
use common::lines::{DOC05_LINES, DOC05_PART, GOLDEN, GOLDEN_LIB, MEMBERS, MEMBERS_LIB};
use ew_mltext::MlText;
use ew_schema::{AnchorRef, KeyedList, LibDocument, Part, PlcSection, Record, SupplyFeeds};
use serde_json::{Value, json};

/// A record or a library document read from `line`, as its debug text and as it is written.
fn read(line: &str) -> Result<(String, String), ew_schema::SchemaError> {
    let library = ew_schema::Kind::ALL
        .iter()
        .any(|k| k.is_library() && line.starts_with(&format!(r#"{{"$k":"{}""#, k.name())));
    Ok(if library {
        let doc = LibDocument::from_json(line)?;
        (format!("{doc:?}"), serde_json::to_string(&doc).unwrap())
    } else {
        let record = Record::from_json(line)?;
        (format!("{record:?}"), serde_json::to_string(&record).unwrap())
    })
}

fn lines() -> impl Iterator<Item = String> {
    let all = [
        DOC05_LINES,
        GOLDEN,
        MEMBERS,
        GOLDEN_LIB,
        MEMBERS_LIB,
        &[DOC05_PART],
    ];
    all.into_iter().flatten().map(|l| fill(l))
}

/// What a value keeps without knowing it, from its debug text: the members of every `extra`, and `Unknown` for every word
/// it does not know.
fn unread(debug: &str) -> Vec<String> {
    let mut out = vec!["Unknown".to_owned(); debug.matches("Unknown(").count()];
    for extra in debug.split("extra: {").skip(1) {
        // a name of the map itself follows its `{` or a `, ` at its own depth
        let (mut depth, mut name) = (0, true);
        let mut texts = extra.split('"');
        while let Some(plain) = texts.next() {
            for c in plain.chars() {
                match c {
                    '{' | '[' | '(' => depth += 1,
                    '}' | ']' | ')' => depth -= 1,
                    ',' if depth == 0 => name = true,
                    _ => {}
                }
                if depth < 0 {
                    break;
                }
            }
            let Some(text) = texts.next().filter(|_| depth >= 0) else {
                break;
            };
            if depth == 0 && name {
                out.push(text.to_owned());
                name = false;
            }
        }
    }
    out
}

/// The members of the example lines that no type reads, kept as they stand.
const KEPT: [&str; 9] = [
    "acknowledged",
    "expires",
    "finger_w",
    "install",
    "install_type",
    "max_depth",
    "perforated",
    "segment",
    "variant",
];

#[test]
fn every_member_of_every_line_is_read_typed_and_written_back() {
    let mut kept = BTreeMap::new();
    for line in lines() {
        let (debug, written) = read(&line).unwrap_or_else(|e| panic!("{e}: {line}"));
        assert_eq!(written, line, "not canonical");
        for member in unread(&debug) {
            kept.insert(member, line.clone());
        }
    }
    let names: Vec<&str> = kept.keys().map(String::as_str).collect();
    assert_eq!(names, KEPT, "the members no type reads, each in {kept:#?}");
}

/// A line of an older build, which kept a member it did not know in byte order after its own, reads as the same record:
/// members in byte order at every depth write back the line.
#[test]
fn members_in_another_order_write_back_the_line() {
    for line in lines() {
        let value: Value = serde_json::from_str(&line).unwrap();
        let sorted = value.to_string();
        let (_, written) = read(&sorted).unwrap_or_else(|e| panic!("{e}: {sorted}"));
        assert_eq!(written, line, "read from {sorted}");
    }
}

/// The part line with `members` after its part number.
fn part(members: &str) -> String {
    fill(&format!(
        r#"{{"$k":"part","id":"@PART_MECH","library_id":"@LIB","item_id":"@ITEM_PSU","version":"1.3.0","sha256":"@HASH","manufacturer":{{"library":"@LIB","item":"@ITEM_MFR","version_req":"^1"}},"part_number":"X",{members}}}"#
    ))
}

/// The function line with `members` after its definition.
fn function(members: &str) -> String {
    fill(&format!(
        r#"{{"$k":"function","id":"@FN_S51","device":"@DEV_S51","def":"@FNDEF_MCB",{members}}}"#
    ))
}

/// The project line with `settings`.
fn project(settings: &str) -> String {
    fill(&format!(
        r#"{{"$k":"project","id":"@PRJ","settings":{settings},"derivation_profile":"2027.1"}}"#
    ))
}

/// The connection line of `kind`.
fn connection(kind: &str) -> String {
    fill(&format!(
        r#"{{"$k":"connection","id":"@CON_W7","a":{{"cp":["@FN_S51",0]}},"b":{{"cp":["@FN_F1",1]}},"kind":{kind}}}"#
    ))
}

const POSE: &str = r#"{"t":[0,0,0],"q":[1000000000,0,0,0]}"#;

/// A word or a member of a newer format is kept where it stood, byte for byte. A row: the line, and how many things of it
/// no type reads.
#[test]
fn what_a_newer_format_adds_is_kept_as_it_stands() {
    let surface = |kind: &str, rest: &str| {
        fill(&format!(
            r#"{{"$k":"mounting_surface","id":"@SURF_PLATE","enclosure":"@ENCL_UC1","kind":"{kind}","frame":{POSE}{rest}}}"#
        ))
    };
    let carrier = |kind: &str, params: &str, rest: &str| {
        fill(&format!(
            r#"{{"$k":"carrier","id":"@CAR_D1","surface":"@SURF_PLATE","kind":"{kind}","path":[[0,0],[0,100000000]],"params":{params}{rest}}}"#
        ))
    };
    let run = |mode: &str, severity: &str, stat: &str, rest: &str| {
        fill(&format!(
            r#"{{"$k":"import_run","id":"019a4f00-0000-7000-8000-000000000001","lineage":"@LIN","importer":"qet","importer_version":"0.1.0","source":{{"name":"plant.qet","sha256":"@HASH","size":12,"format":"qet-project"}},"mode":"{mode}","entries":[{{"code":"EW-IMP-006","severity":"{severity}","message":"m"}}],"stats":{{"per_kind":{{"device":1}}{stat}}}{rest}}}"#
        ))
    };
    let rows = [
        // fluid
        (
            connection(
                r#"{"fluid":{"line_kind":"capillary","tube":{"od":6000000,"material":"pu","hose_class":"x"},"length":{"manual":1200000000},"route_hint":1}}"#,
            ),
            3,
        ),
        (
            function(r#""cp_overrides":[{"idx":4,"unused":true,"closure":{"kind":"welded","note":"x"}}]"#),
            2,
        ),
        (
            fill(
                r#"{"$k":"fndef","id":"@FNDEF_MCB","library_id":"@LIB","item_id":"@ITEM_FN","version":"1.0.0","sha256":"@HASH","category":["Valve","Directional","5/2"],"contact_kind":"valve","cps":[{"idx":0,"designation":"0","discipline":"pneumatic","port_role":"leak"}]}"#,
            ),
            1,
        ),
        (
            part(r#""sections":{"fluid":{"solenoids":["14","12"],"valve_model":{"positions":2}}}"#),
            1,
        ),
        (part(r#""sections":{"fluid":{"fitting":{"form":"tee"}}}"#), 1),
        (
            part(r#""sections":{"fluid":{"ports":[{"designation":"2","connection":"flange"}]}}"#),
            1,
        ),
        (
            fill(
                r#"{"$k":"symbol","id":"@SYM_MCB","library_id":"@LIB","item_id":"@ITEM_SYM","version":"1.0.0","sha256":"@HASH","fndef":{"library":"@LIB","item":"@ITEM_FN","version_req":"^1"},"grid":{"num":4000000,"den":1},"text_slots":[{"kind":"function_text","pos":[0,0],"align":"top_left","fallback":"loop_tag"}]}"#,
            ),
            1,
        ),
        // parts and the workshop
        (
            part(
                r#""sections":{"marker":{"marks":"hose"}},"accessories":[{"part":{"library":"@LIB","item":"@ITEM_PSU2","version_req":"^0.1"},"qty":"2","per":"cabinet"}]"#,
            ),
            2,
        ),
        (
            part(r#""cp_pattern":[{"idx":0,"designation":"N","clamp_type":"lever","face":"left"}]"#),
            2,
        ),
        (
            part(
                r#""mech":{"mount_kind":"ts75"},"alternatives":[{"part":{"library":"@LIB","item":"@ITEM_PSU2","version_req":"^1"},"kind":"customer_approved"}]"#,
            ),
            2,
        ),
        (
            part(
                r#""as_read":{"documents":[{"name":"doc.pdf","sha256":"@HASH","zz_meta":1}]},"documents":[{"title":"Guide","kind":"wiring_diagram","url":"https://example.invalid/g","zz_lang":"de"}]"#,
            ),
            3,
        ),
        // the bus: the section is written after the typed ones and before the unknown ones
        (
            part(
                r#""sections":{"mounting_plate":{"width":500000000},"bus":{"ports":[{"interface":"DP","bus":"sercos","role":"observer","termination":"auto"}],"rates":[9600,12000000]},"zz_vendor":{"a":1}}"#,
            ),
            5,
        ),
        (
            part(
                r#""sections":{"plc":{"role":"module","pin_of":"{n+1}","supply_groups":[{"kind":"sensor","cps":{"l_plus":"7","m":"6","x_pin":"8"},"feeds":"odd","current":"2 A"}],"earth":{"pin":"3"}}}"#,
            ),
            5,
        ),
        (
            function(
                r#""bus_port":{"interface":"X1","bus":"profinet","role":"device","address":{"value":{"profinet":{"name":"io-device-1","ip":"192.168.0.10"}}},"logical_net":"@LNET_DP","mrp_role":"client"}"#,
            ),
            1,
        ),
        (
            function(
                r#""bus_port":{"interface":"X1","bus":"profinet","role":"device","address":{"value":{"modbus_tcp":{"ip":"192.168.0.10","unit":1}}}}"#,
            ),
            1,
        ),
        (
            function(
                r#""bus_port":{"interface":"X","bus":"sercos","role":"observer","address":{"pending":{"since":"2026-10-30"}},"termination":"auto"}"#,
            ),
            4,
        ),
        (
            fill(
                r#"{"$k":"logical_net","id":"@LNET_DP","bus":"profibus_dp","name":"DP","rate":1500000,"space":{"max":125,"min":0}}"#,
            ),
            1,
        ),
        (
            fill(
                r#"{"$k":"physical_net","id":"@PNET_DP","name":"DP","medium":{"wireless":{"band":"2.4 GHz"}}}"#,
            ),
            1,
        ),
        // the layout
        (
            fill(
                r#"{"$k":"surface_feature","id":"@FEAT_E1","surface":"@SURF_PLATE","at":[1,2],"hole":{"slot":{"l":12000000,"w":6000000}}}"#,
            ),
            1,
        ),
        (
            fill(
                r#"{"$k":"surface_feature","id":"@FEAT_E1","surface":"@SURF_PLATE","at":[1,2],"hole":{"fixing":"m10"}}"#,
            ),
            1,
        ),
        (surface("gland_plate", r#","hinge":"top","datum":"centre""#), 3),
        (surface("door_inside", r#","max_depth":250000000"#), 2),
        (
            carrier(
                "busbar",
                r#"{"busbar":{"phases":["L1","L2","L3"],"pitch":60000000}}"#,
                "",
            ),
            2,
        ),
        (
            carrier(
                "duct",
                r#"{"duct":{"width":40000000,"height":60000000,"joints":["butt"]}}"#,
                r#","class_set":["power"]"#,
            ),
            2,
        ),
        (
            fill(&format!(
                r#"{{"$k":"placement","id":"@PL_S51","device":"@DEV_S51","carrier":{{"placement":"@PL_G1"}},"pose":{POSE},"segment":{{"from_seq":1,"to_seq":4}}}}"#
            )),
            2,
        ),
        (
            fill(
                r#"{"$k":"committed_route","id":"@ROUTE_W7","space":"@SPACE_JE2416","wire":"@CON_W7","ends":[{"cp":["@FN_F1",1],"surface":"@SURF_PLATE","at":[1,2],"h":3},{"cp":["@FN_G1",0],"surface":"@SURF_PLATE","at":[3,4],"h":5}],"way":[{"hole":{"at":[1,2]}}],"run":1,"bundle":3}"#,
            ),
            2,
        ),
        // the project and an import
        (
            project(
                r#"{"text_styles":{"marker":{"size":1852083,"weight":"black","family":"mono"},"note.big":{"size":6000000,"weight":"bold","zz_newer":{"a":1}}}}"#,
            ),
            3,
        ),
        (
            fill(
                r#"{"$k":"project","id":"@PRJ","derivation_profile":"2027.1","basic_project":{"id":"@BASIC_PRJ","generation":7,"zz_newer":true}}"#,
            ),
            1,
        ),
        (
            run("forensic", "notice", r#","zz_stat":1"#, r#","zz_new":[1]"#),
            4,
        ),
    ];
    for (line, newer) in rows {
        let (debug, written) = read(&line).unwrap_or_else(|e| panic!("{e}: {line}"));
        assert_eq!(written, line, "not kept as it stands");
        assert_eq!(unread(&debug).len(), newer, "{:?} in {line}", unread(&debug));
    }
}

/// A default or an empty member is read and not written. A row: the line read, the line written.
#[test]
fn a_default_and_an_empty_member_are_not_written() {
    let bus = r#"{"interface":"DP","bus":"profibus_dp","role":"slave"}"#;
    for (read_as, written_as) in [
        (
            connection(r#"{"fluid":{"line_kind":"working"}}"#),
            connection(r#"{"fluid":{}}"#),
        ),
        (
            part(r#""sections":{"bus":{"ports":[]}}"#),
            part(r#""sections":{"bus":{}}"#),
        ),
        (
            part(&format!(
                r#""sections":{{"bus":{{"ports":[{bus}]}},"fluid":{{"solenoids":[]}}}}"#
            )),
            part(&format!(
                r#""sections":{{"bus":{{"ports":[{bus}]}},"fluid":{{}}}}"#
            )),
        ),
        (
            part(r#""sections":{"plc":{"role":"module","supply_groups":[]}}"#),
            part(r#""sections":{"plc":{"role":"module"}}"#),
        ),
        (
            part(r#""as_read":{"documents":[]},"documents":[]"#),
            part(r#""as_read":{}"#),
        ),
        (
            part(r#""documents":[{"title":"Note","kind":"document","url":"https://example.invalid/n"}]"#),
            part(r#""documents":[{"title":"Note","url":"https://example.invalid/n"}]"#),
        ),
        (
            project(
                r#"{"text_styles":{},"workshop":{"fixing":"tapped","stock":[],"cut_increment":5000000}}"#,
            ),
            project(r#"{"workshop":{"cut_increment":5000000}}"#),
        ),
    ] {
        let (_, written) = read(&read_as).unwrap_or_else(|e| panic!("{e}: {read_as}"));
        assert_eq!(written, written_as);
    }
}

/// A line without a member it cannot do without is refused, the member named, and so is a value no reader can hold.
/// A row: the line, its fault, what the refusal says.
#[test]
fn a_line_without_a_required_member_is_refused() {
    let port = |p: &str| part(&format!(r#""sections":{{"bus":{{"ports":[{p}]}}}}"#));
    let group = |g: &str| {
        part(&format!(
            r#""sections":{{"plc":{{"role":"module","supply_groups":[{g}]}}}}"#
        ))
    };
    let placement = |rest: &str| {
        fill(&format!(
            r#"{{"$k":"placement","id":"@PL_G1","device":"@DEV_G1",{rest}}}"#
        ))
    };
    let styles = |s: &str| project(&format!(r#"{{"text_styles":{s}}}"#));
    let missing = |m: &str| format!("missing field `{m}`");
    for (line, says) in [
        (
            port(r#"{"bus":"profibus_dp","role":"master"}"#),
            missing("interface"),
        ),
        (port(r#"{"interface":"DP","role":"master"}"#), missing("bus")),
        (port(r#"{"interface":"DP","bus":"profibus_dp"}"#), missing("role")),
        (group(r#"{"kind":"load","cps":{"m":"1"}}"#), missing("l_plus")),
        (group(r#"{"kind":"load","cps":{"l_plus":"5"}}"#), missing("m")),
        (group(r#"{"kind":"load"}"#), missing("cps")),
        (group(r#"{"cps":{"l_plus":"5","m":"1"}}"#), missing("kind")),
        (
            fill(r#"{"$k":"logical_net","id":"@LNET_DP","name":"DP"}"#),
            missing("bus"),
        ),
        (
            fill(r#"{"$k":"physical_net","id":"@PNET_DP","name":"DP"}"#),
            missing("medium"),
        ),
        (
            function(r#""bus_port":{"interface":"DP","bus":"profibus_dp","role":"slave"}"#),
            missing("address"),
        ),
        (
            fill(r#"{"$k":"layout_space","id":"@SPACE_JE2416"}"#),
            missing("location"),
        ),
        (
            fill(r#"{"$k":"enclosure","id":"@ENCL_UC1","space":"@SPACE_JE2416","device":"@DEV_UC1"}"#),
            missing("pose"),
        ),
        (
            fill(
                r#"{"$k":"carrier","id":"@CAR_R1","surface":"@SURF_PLATE","kind":"rail","path":[[0,0],[1,0]]}"#,
            ),
            missing("params"),
        ),
        (placement(&format!(r#""pose":{POSE}"#)), missing("carrier")),
        (
            placement(r#""carrier":{"carrier":"@CAR_R1"},"pose":{"t":[0,0,0],"q":[0,0,0,-1000000000]}"#),
            "/pose".to_owned(),
        ),
        (
            placement(r#""carrier":{"carrier":"@CAR_R1"},"pose":{"t":[0,0],"q":[1000000000,0,0,0]}"#),
            "/pose".to_owned(),
        ),
        (styles(r#"{"marker":{}}"#), missing("size")),
        (
            styles(r#"{" marker":{"size":1852083}}"#),
            "text_styles".to_owned(),
        ),
        (styles(r#"{"marker":{"size":1.5}}"#), "float".to_owned()),
        (
            part(r#""documents":[{"url":"https://example.invalid/x"}]"#),
            missing("title"),
        ),
        (
            part(r#""documents":[{"title":"Empty"}]"#),
            "either a file or a web address, not both".to_owned(),
        ),
        (
            part(
                r#""documents":[{"title":"Both","file":{"sha256":"@HASH","format":"pdf"},"url":"https://example.invalid/x"}]"#,
            ),
            "either a file or a web address, not both".to_owned(),
        ),
    ] {
        let refusal = read(&line).expect_err(&line).to_string();
        assert!(refusal.contains(&says), "{refusal}: {line}");
    }
}

// ---------------------------------------------------------------------------------------------------------
// What the types say of what they read

/// Each layout record names where its file's space comes from (doc 05 §2.2): a space is its own anchor, an enclosure and
/// a stored way name their space, a surface its enclosure, a carrier and a hole their surface, a placement its carrier or
/// surface; one on a carrier of a newer format names none.
#[test]
fn layout_records_name_their_anchor() {
    let id = |token: &str| fill(token).parse::<ew_ids::Uuid>().unwrap();
    let anchor = |kind: &str, members: &str| {
        let line = fill(&format!(r#"{{"$k":"{kind}","id":"@PL_G1",{members}}}"#));
        Record::from_json(&line)
            .unwrap_or_else(|e| panic!("{e}: {line}"))
            .anchor_ref()
    };
    let placed = |on: &str| {
        anchor(
            "placement",
            &format!(r#""device":"@DEV_G1","carrier":{on},"pose":{POSE}"#),
        )
    };
    assert_eq!(
        anchor("layout_space", r#""location":"@LOC_JE2416""#),
        AnchorRef::Direct(id("@PL_G1"))
    );
    assert_eq!(
        anchor(
            "enclosure",
            &format!(r#""space":"@SPACE_JE2416","device":"@DEV_UC1","pose":{POSE}"#)
        ),
        AnchorRef::Direct(id("@SPACE_JE2416"))
    );
    assert_eq!(
        anchor(
            "committed_route",
            r#""space":"@SPACE_JE2416","wire":"@CON_W7","ends":[{"cp":["@FN_F1",1],"surface":"@SURF_PLATE","at":[1,2],"h":3},{"cp":["@FN_G1",0],"surface":"@SURF_PLATE","at":[3,4],"h":5}],"way":[],"run":1"#
        ),
        AnchorRef::Direct(id("@SPACE_JE2416"))
    );
    assert!(matches!(
        anchor("mounting_surface", &format!(r#""enclosure":"@ENCL_UC1","kind":"plate","frame":{POSE}"#)),
        AnchorRef::SpaceOfEnclosure(e) if e.as_uuid() == id("@ENCL_UC1")
    ));
    for (kind, members) in [
        (
            "carrier",
            r#""surface":"@SURF_PLATE","kind":"rail","path":[[0,0],[1,0]],"params":{"rail":{"profile":"ts32"}}"#,
        ),
        (
            "surface_feature",
            r#""surface":"@SURF_PLATE","at":[1,2],"hole":{"fixing":"m6"}"#,
        ),
    ] {
        assert!(
            matches!(anchor(kind, members), AnchorRef::SpaceOfSurface(s) if s.as_uuid() == id("@SURF_PLATE")),
            "{kind}"
        );
    }
    assert!(matches!(
        placed(r#"{"carrier":"@CAR_R1"}"#),
        AnchorRef::SpaceOfCarrier(c) if c.as_uuid() == id("@CAR_R1")
    ));
    assert!(matches!(
        placed(r#"{"surface":"@SURF_PLATE"}"#),
        AnchorRef::SpaceOfSurface(s) if s.as_uuid() == id("@SURF_PLATE")
    ));
    assert_eq!(placed(r#"{"placement":"@PL_S51"}"#), AnchorRef::Unknown);
}

/// The first part of `MEMBERS_LIB` that holds `needle`.
fn member_part(needle: &str) -> Part {
    let line = MEMBERS_LIB.iter().find(|l| l.contains(needle)).expect("a line");
    match LibDocument::from_json(&fill(line)).unwrap() {
        LibDocument::Part(copy) => copy.item,
        _ => panic!("a part"),
    }
}

/// A variant is described in its own words, else in the part's with its name after them, in every language of either; the
/// name alone where the part has no words. A key the part does not hold finds nothing.
#[test]
fn a_variant_without_a_description_prints_the_parts_words_and_its_name() {
    let mut p = member_part(r#""variants":"#);
    assert!(p.variant("RD").is_none());
    let mut v = p.variant("BU").expect("the variant BU").clone();
    assert!(!v.description.is_empty());
    assert_eq!(p.with_variant(Some("BU")).description, v.description);
    v.description = MlText::new();
    p.variants = KeyedList::from_vec(vec![v]).unwrap();
    p.description = MlText::neutral("Terminal 10 mm²");
    let said = serde_json::to_value(&p.with_variant(Some("BU")).description).unwrap();
    let both = json!({"en": "Terminal 10 mm², Blue", "nl": "Terminal 10 mm², Blauw"});
    assert_eq!(said, both);
    p.description = MlText::new();
    let name = &p.variants.as_slice()[0].name;
    assert_eq!(&p.with_variant(Some("BU")).description, name);
}

/// A supply group that does not say what it feeds feeds all; a gland is no part a wire consumes, a ferrule is.
#[test]
fn a_supply_group_feeds_all_unless_it_says_so_and_a_gland_is_no_consumable() {
    let plc: PlcSection = member_part(r#""supply_groups":"#)
        .sections
        .plc
        .expect("a PLC section");
    let feeds: Vec<SupplyFeeds> = plc.supply_groups.iter().map(|g| g.feeds()).collect();
    assert_eq!(feeds, [SupplyFeeds::All, SupplyFeeds::Outputs]);
    assert!(!member_part(r#""kind":"gland""#).kind.is_consumable());
    assert!(member_part(r#""kind":"ferrule""#).kind.is_consumable());
}
