// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules of a part laid over a held one, one test per row of doc 14 §5.2.3's table on its case; made-up parts.

use super::*;
use ew_ids::Id;
use serde_json::{Value, json};

/// The test's functions: key, category, contact kind, points; a point with `!` is not drawn (a coil inside a valve).
const FUNCTIONS: &[(&str, [&str; 3], &str, &[&str])] = &[
    ("coil", ["Coil", "Contactor", "Generic"], "coil", &["A1", "A2"]),
    ("no", ["Contact", "Auxiliary", "NO"], "no", &["13", "14"]),
    ("nc", ["Contact", "Auxiliary", "NC"], "nc", &["11", "12"]),
    (
        "cylinder",
        ["CylinderFluid", "Double", "Plain"],
        "other",
        &["A", "B"],
    ),
    (
        "cushioned",
        ["CylinderFluid", "Double", "Cushioned"],
        "other",
        &["A", "B"],
    ),
    (
        "valve",
        ["ValveDirectional", "Way52", "Mono"],
        "other",
        &["1", "2", "3", "4", "5"],
    ),
    ("valve-coil", ["Coil", "Valve", "Own"], "coil", &["x1", "x2"]),
    (
        "inside-coil",
        ["Coil", "Valve", "Inside"],
        "coil",
        &["!x1", "!x2"],
    ),
    (
        "pnp",
        ["Proximity", "ThreeWire", "Pnp"],
        "other",
        &["BN", "BK", "BU"],
    ),
    ("mark", ["SensingPosition", "CylinderSensor", "Mark"], "pole", &[]),
    ("box", ["Assembly", "BlackBox", "Generic"], "black_box", &[]),
    (
        "spring-valve",
        ["ValveDirectional", "Way52", "Spring"],
        "valve",
        &["1", "2", "3", "4", "5"],
    ),
    (
        "double-valve",
        ["ValveDirectional", "Way52", "Double"],
        "valve",
        &["1", "2", "3", "4", "5"],
    ),
];

fn number(key: &str) -> usize {
    (FUNCTIONS.iter().position(|f| f.0 == key)).unwrap_or_else(|| panic!("no function {key}"))
}

fn fndef_ref(key: &str) -> Value {
    json!({"library": "00000000-0000-4000-8000-000000000001",
        "item": format!("00000000-0000-4000-8000-1000000000{:02}", number(key)), "version_req": "^0.1"})
}

fn defs(r: &LibRef) -> Option<FnDef> {
    let (_, category, kind, points) = FUNCTIONS.iter().find(|f| {
        let named: LibRef = serde_json::from_value(fndef_ref(f.0)).expect("a reference");
        same_item(&named, r)
    })?;
    let cps: Vec<Value> = (points.iter().enumerate())
        .map(|(i, p)| json!({"idx": i, "designation": p.trim_start_matches('!'), "physical": !p.starts_with('!')}))
        .collect();
    Some(
        serde_json::from_value(json!({"category": category, "contact_kind": kind, "cps": cps}))
            .expect("a FnDef"),
    )
}

/// A part of `pieces`, each its function and its pins ("no 13 14"; "coil" alone: unnamed), and of the pins `loose`
/// that no piece has; the first piece is the main one.
fn part(pieces: &[&str], loose: &str) -> Part {
    let mut pins: Vec<Value> = Vec::new();
    let mut template: Vec<Value> = Vec::new();
    for (n, piece) in pieces.iter().enumerate() {
        let mut words = piece.split(' ');
        let key = words.next().expect("a function");
        let mut cps = Vec::new();
        for w in words {
            cps.push(pins.len());
            pins.push(json!({"idx": pins.len(), "designation": w}));
        }
        template.push(json!({"fndef": fndef_ref(key), "main": n == 0, "cps": cps}));
    }
    for w in loose.split(' ').filter(|w| !w.is_empty()) {
        pins.push(json!({"idx": pins.len(), "designation": w}));
    }
    serde_json::from_value(json!({
        "manufacturer": {"library": "00000000-0000-4000-8000-000000000001",
            "item": "00000000-0000-4000-8000-000000000003", "version_req": "^0.1"},
        "part_number": "P", "cp_pattern": pins, "function_template": template,
    }))
    .expect("a part")
}

/// [`part`] as a file's reading left it: every piece and pin of it taken.
fn from_file(pieces: &[&str], loose: &str) -> Part {
    let mut p = part(pieces, loose);
    p.as_read = taken(&p, &defs);
    p
}

/// What `p` is, in the words of [`part`]; the waiting pins last.
fn said(p: &Part) -> Vec<String> {
    let pieces = read(p, &defs);
    let key = |p: &Piece<'_>| {
        (FUNCTIONS.iter())
            .find(|f| {
                serde_json::from_value::<LibRef>(fndef_ref(f.0)).is_ok_and(|r| same_item(&r, &p.entry.fndef))
            })
            .map_or("?", |f| f.0)
    };
    let mut out: Vec<String> = (pieces.iter())
        .map(|x| {
            let named: Vec<String> = if x.is_unnamed() { Vec::new() } else { x.names() };
            [vec![key(x).to_owned()], named].concat().join(" ")
        })
        .collect();
    let waits: Vec<String> = (p.cp_pattern.iter())
        .filter(|c| !pieces.iter().any(|x| x.has(c.idx)))
        .map(|c| c.designation.to_string())
        .collect();
    if !waits.is_empty() {
        out.push(format!("waits {}", waits.join(" ")));
    }
    out
}

fn file(held: &Part, new: &Part) -> Laid {
    let laid = lay(held, new, Word::File, &[], &defs);
    // Rule 12, on every case: the same file read again changes nothing, and says what it left as it did.
    let again = lay(laid.part(), new, Word::File, &[], &defs);
    assert_eq!(again.part(), laid.part(), "the same file again changes nothing");
    let left = |l: &Laid| -> usize { l.lines().iter().filter(|l| l.stays()).count() };
    assert!(
        left(&again) >= left(&laid),
        "{:?} then {:?}",
        laid.lines(),
        again.lines()
    );
    assert!(again.lines().iter().all(LayLine::stays), "{:?}", again.lines());
    // Rule 9, on every case: a pin that stays keeps its index, and a part has one main piece.
    for (was, is) in laid.pins() {
        assert_eq!(was, is);
    }
    let mains = laid.part().function_template.iter().filter(|t| t.main).count();
    assert!(mains <= 1, "{mains} main pieces");
    laid
}

fn becomes(held: &Part, new: &Part, now: &[&str]) -> Laid {
    let laid = file(held, new);
    assert_eq!(said(laid.part()), now, "{:?}", laid.lines());
    laid
}

/// `p` with the pins at `names` named anew by a person.
fn renamed(mut p: Part, names: &[(usize, &str)]) -> Part {
    let mut pins = p.cp_pattern.clone().into_vec();
    for (at, name) in names {
        pins[*at].designation = Ident::from_input(name).expect("a name");
    }
    p.cp_pattern = pattern(pins);
    p
}

fn used(piece: usize, pin: Option<u16>, end: u16, name: &str) -> UsedPin {
    UsedPin {
        piece: Some(piece),
        pin,
        name: name.to_owned(),
        function: Id::from_uuid(ew_ids::Uuid::nil()),
        end,
    }
}

/// Rule 1: an unnamed coil beside a named contact has A1 and A2, none of the contact's pins.
#[test]
fn rule_1_an_unnamed_piece_has_its_functions_points() {
    let p = part(&["coil", "no 13 14"], "");
    let names = |n: usize| -> Vec<(u16, String)> {
        let def = defs(&p.function_template[n].fndef);
        ends(&p, n, def.as_ref())
            .into_iter()
            .map(|e| (e.idx, e.name))
            .collect()
    };
    assert_eq!(names(0), [(0, "A1".to_owned()), (1, "A2".to_owned())]);
    assert_eq!(names(1), [(0, "13".to_owned()), (1, "14".to_owned())]);
}

/// Rule 3: pieces pair one to one by names, then function, then kind.
#[test]
fn rule_3_pieces_pair_by_names_then_function_then_kind() {
    let pair = |a: &[&str], b: &[&str]| pairs(&part(a, ""), &part(b, ""), &defs);
    assert_eq!(
        pair(&["no 13 14", "no 23 24"], &["no 23 24", "no 13 14"]),
        [Some(1), Some(0)]
    );
    assert_eq!(
        pair(&["no 13 14", "no 33 34"], &["no 43 44", "no 13 14"]),
        [Some(1), Some(0)]
    );
    assert_eq!(pair(&["cushioned"], &["cylinder 1 2"]), [Some(0)]);
    assert_eq!(pair(&["inside-coil"], &["valve-coil y1 y2"]), [Some(0)]);
    // Another contact kind: only by a pin's name, which a kind corrected on 21-22 keeps; an equal index is none.
    assert_eq!(pair(&["nc 21 22"], &["no 21 22"]), [Some(0)]);
    assert_eq!(pair(&["nc 11 12"], &["no 13 14"]), [None]);
    assert_eq!(pair(&["coil"], &["no 13 14"]), [None]);
    assert_eq!(pair(&["mark", "pnp BN BK BU"], &["pnp 1 2 3"]), [None, Some(0)]);
}

/// Rule 4: a pin of the file is the held one of its name wherever it stands, at its place in a pair of other names, on
/// the point of its name of an unnamed piece, and a sensor's wires, which its file has in no piece, on the plug's pins.
#[test]
fn rule_4_a_file_s_pin_is_a_held_pin() {
    let laid = becomes(&part(&["box L+ M"], ""), &part(&["box M L+"], ""), &["box L+ M"]);
    assert!(laid.lines().is_empty());
    let named = becomes(
        &part(&["mark", "pnp"], ""),
        &part(&["mark"], "BK BN BU"),
        &["mark", "pnp BN BK BU"],
    );
    assert!(matches!(named.lines(), [LayLine::Named { pins, .. }] if *pins == ["BN", "BK", "BU"]));
    let plug = becomes(
        &part(&["mark", "pnp 1 4 3"], ""),
        &part(&["mark"], "BK BN BU"),
        &["mark", "pnp 1 4 3"],
    );
    assert_eq!(plug.name_of("BK"), Some("4"));
    assert!(matches!(plug.lines(), [LayLine::ReadPins { pins, .. }] if *pins == ["BN", "BK", "BU"]));
    // A kind's own names: a cylinder's ports are the file's 1 and 2.
    let laid = becomes(
        &part(&["cushioned"], ""),
        &part(&["cylinder 1 2"], ""),
        &["cushioned 1 2"],
    );
    assert_eq!(
        laid.lines().len(),
        2,
        "named, and read otherwise: {:?}",
        laid.lines()
    );
    // A name the file gives with its terminal block in front is the pin of its index: beside one that keeps its name,
    // before pins that come in after, and where a person named some anew, whose names stay.
    let two_blocks = from_file(&["box 1 2 1 2 PE"], "");
    let now = "box X10:1 X10:2 X11:1 X11:2 PE";
    let box_of = |pins: &str| part(&[pins], "");
    for (held, new, then) in [
        (two_blocks.clone(), box_of(now), &[now][..]),
        (
            from_file(&["box 1 2"], ""),
            box_of("box X10:1 X10:2 X11:1 X11:2"),
            &["box X10:1 X10:2 X11:1 X11:2"],
        ),
        // Pins of no piece keep their numbers, and take no index of the box's.
        (
            from_file(&["box 1 2"], "1 2"),
            part(&["box X10:1 X10:2"], "1 2"),
            &["box X10:1 X10:2", "waits 1 2"],
        ),
        (
            renamed(two_blocks.clone(), &[(2, "A"), (3, "B")]),
            box_of(now),
            &["box X10:1 X10:2 A B PE"],
        ),
        (
            renamed(from_file(&["box 1 2 1 2"], ""), &[(2, "A"), (3, "B")]),
            box_of("box X10:1 X10:2 X11:1 X11:2"),
            &["box X10:1 X10:2 A B"],
        ),
        (
            renamed(two_blocks, &[(0, "A"), (1, "B"), (2, "C"), (3, "D")]),
            box_of(now),
            &["box A B C D PE"],
        ),
        // A box he made: its names are his.
        (
            box_of("box 1 2 PE"),
            box_of("box X10:1 X10:2 PE"),
            &["box 1 2 PE"],
        ),
    ] {
        let laid = becomes(&held, &new, then);
        let indices: Vec<u16> = laid.part().cp_pattern.iter().map(|c| c.idx).collect();
        let pins: usize = then.iter().map(|words| words.split(' ').count() - 1).sum();
        let each: Vec<u16> = (0..).take(pins).collect();
        assert_eq!(indices, each, "{then:?}: the held pins keep their indices");
    }
    // The name wherever it stands comes before a block in front: a wired pin stays on its terminal.
    let swapped = lay(
        &from_file(&["no 1 2", "no A:1 A:2"], ""),
        &part(&["no A:1 2", "no 1 A:2"], ""),
        Word::File,
        &[used(0, Some(0), 0, "1"), used(1, Some(2), 0, "A:1")],
        &defs,
    );
    assert_eq!(said(swapped.part()), ["no 1 2", "no A:1 A:2"]);
    // A piece that pairs with none takes no index of another.
    let other = becomes(
        &from_file(&["nc 1 2"], ""),
        &part(&["no X1:1 X1:2"], ""),
        &["no X1:1 X1:2"],
    );
    assert!(other.part().cp_pattern.iter().map(|c| c.idx).eq(2..4));
}

/// Rule 5: a person's piece stays whole, with a line where the file reads it otherwise.
#[test]
fn rule_5_a_persons_piece_stays_whole() {
    let held = part(&["box L+ M PE"], "");
    let fewer = becomes(&held, &part(&["box L+ M"], ""), &["box L+ M PE"]);
    assert!(matches!(fewer.lines(), [LayLine::ReadPins { .. }]));
    let others = becomes(&held, &part(&["box 1 2 3"], ""), &["box L+ M PE"]);
    assert_eq!(others.name_of("2"), Some("M"));
    let inside = part(&["valve 1 2 3 4 5", "inside-coil"], "");
    let file_s = part(&["valve 1 2 3 4 5", "valve-coil x1 x2"], "");
    let laid = becomes(&inside, &file_s, &["valve 1 2 3 4 5", "inside-coil"]);
    assert!(matches!(laid.lines(), [LayLine::ReadAs { theirs, .. }] if theirs[0].pins == ["x1", "x2"]));
    let nc = becomes(&part(&["nc 11 12"], ""), &part(&["no 13 14"], ""), &["nc 11 12"]);
    assert!(matches!(nc.lines(), [LayLine::ReadAs { .. }]));
    // A file that does not know what the part is brings no piece and no pin, and says which it names.
    let laid = becomes(
        &part(&["mark", "pnp 1 4 3"], ""),
        &part(&["box 1 2 3 4"], ""),
        &["mark", "pnp 1 4 3"],
    );
    assert!(matches!(laid.lines(), [LayLine::NotKnown { pins, .. }] if *pins == ["2"]));
}

/// Rule 6: the file's own piece becomes what the file says now, and goes with it; what is typed on a pin stays with it.
#[test]
fn rule_6_the_files_own_piece_becomes_what_the_file_says_now() {
    let mut held = from_file(&["box 1 2 3 4 5"], "");
    let mut pins = held.cp_pattern.clone().into_vec();
    pins[2].max_conductors = Some(2);
    held.cp_pattern = pattern(pins);
    let laid = becomes(&held, &part(&["valve 1 2 3 4 5"], ""), &["valve 1 2 3 4 5"]);
    assert_eq!(laid.part().cp_pattern[2].max_conductors, Some(2));
    // An earlier reading's contact with the pins of two.
    let held = part(&["coil A1 A2", "no 13 14 23 24"], "");
    let two = part(&["coil A1 A2", "no 13 14", "no 23 24"], "");
    let laid = becomes(&held, &two, &["coil A1 A2", "no 13 14", "no 23 24"]);
    assert_eq!(laid.part().function_template[2].cps, [4, 5], "on the same pins");
    // Fewer pieces: its own goes with its pins, a person's stays.
    let mut held = from_file(&["coil A1 A2", "no 13 14"], "");
    let mut pins = held.cp_pattern.clone().into_vec();
    pins[3].max_conductors = Some(1);
    held.cp_pattern = pattern(pins);
    let laid = becomes(&held, &part(&["coil A1 A2"], ""), &["coil A1 A2"]);
    assert!(
        matches!(laid.lines(), [LayLine::Goes(p), LayLine::TypedPinGoes(c)]
        if p.pins == ["13", "14"] && c.designation.as_str() == "14")
    );
    assert_eq!(laid.pieces(), [Some(0), None]);
    becomes(
        &part(&["coil A1 A2", "no 13 14"], ""),
        &part(&["coil A1 A2"], ""),
        &["coil A1 A2", "no 13 14"],
    );
    // Its pins under other names: the same pins, named anew.
    let laid = becomes(
        &from_file(&["cylinder A B"], ""),
        &part(&["cylinder 1 2"], ""),
        &["cylinder 1 2"],
    );
    assert_eq!(laid.part().function_template[0].cps, [0, 1]);
}

/// Rule 7: what the part lacks comes in after what it has; what a person took out stays out.
#[test]
fn rule_7_what_the_part_lacks_comes_in() {
    let relay = part(&["coil A1 A2", "no 13 14"], "");
    let two = part(&["coil A1 A2", "no 13 14", "no 23 24"], "");
    let laid = becomes(&relay, &two, &["coil A1 A2", "no 13 14", "no 23 24"]);
    assert!(matches!(laid.lines(), [LayLine::ComesIn(p)] if p.pins == ["23", "24"]));
    becomes(
        &part(&["box L+ M PE"], ""),
        &part(&["box 1 2"], ""),
        &["box L+ M PE 1 2"],
    );
    let every = part(&["box"], "L+ M PE");
    becomes(&every, &part(&["box 1 2"], ""), &["box L+ M PE 1 2"]);
    let sensor = part(&["mark", "pnp BN BK BU"], "");
    let laid = becomes(
        &sensor,
        &part(&["mark"], "BN BK BU WH"),
        &["mark", "pnp BN BK BU", "waits WH"],
    );
    assert!(matches!(laid.lines(), [LayLine::PinWaits(p)] if p == "WH"));
    // One of whose pins a held piece has.
    let laid = becomes(
        &part(&["coil A1 A2", "nc 13 24"], ""),
        &two,
        &["coil A1 A2", "nc 13 24"],
    );
    assert_eq!(
        laid.lines()
            .iter()
            .filter(|l| matches!(l, LayLine::NotTaken { .. }))
            .count(),
        1
    );
    // Taken once and taken out.
    let mut held = from_file(&["coil A1 A2", "no 13 14"], "");
    let mut pins = held.cp_pattern.clone().into_vec();
    held.function_template.remove(1);
    pins.truncate(2);
    held.cp_pattern = pattern(pins);
    let laid = becomes(&held, &two, &["coil A1 A2", "no 23 24"]);
    assert!(
        laid.lines()
            .iter()
            .any(|l| matches!(l, LayLine::StaysOut(p) if p.pins == ["13", "14"]))
    );
    // A box with every pin of the part takes no piece beside it.
    let laid = becomes(&every, &two, &["box L+ M PE"]);
    assert!(matches!(laid.lines(), [LayLine::ReadAs { theirs, .. }] if theirs.len() == 3));
}

/// Rule 7: a piece a person made stands for what it is of: a box for the device, whatever pins it lists, a valve for its
/// solenoids. What else the file reads there is in its line and does not come in beside it.
#[test]
fn rule_7_nothing_comes_in_beside_the_piece_that_stands_for_it() {
    let laid = becomes(
        &part(&["box L+ M PE"], ""),
        &part(&["coil A1 A2", "no 13 14"], ""),
        &["box L+ M PE"],
    );
    assert!(matches!(laid.lines(), [LayLine::ReadAs { theirs, .. }] if theirs.len() == 2));
    // The one piece of a part is the file's one piece, whatever it is there.
    let laid = becomes(
        &part(&["pnp 1 4 3"], ""),
        &part(&["cylinder A B"], ""),
        &["pnp 1 4 3"],
    );
    assert!(matches!(laid.lines(), [LayLine::ReadAs { theirs, .. }] if theirs.len() == 1));
    let two_coils = part(&["double-valve 1 2 3 4 5", "coil 14 14A", "coil 12 12A"], "");
    let laid = becomes(
        &part(&["spring-valve 1 2 3 4 5", "coil 14 14A"], ""),
        &two_coils,
        &["spring-valve 1 2 3 4 5", "coil 14 14A"],
    );
    assert!(matches!(laid.lines(), [LayLine::ReadAs { theirs, .. }]
        if theirs.len() == 2 && theirs[1].pins == ["12", "12A"]));
    // The same valve with one coil lacks the other.
    becomes(
        &part(&["double-valve 1 2 3 4 5", "coil 14 14A"], ""),
        &two_coils,
        &["double-valve 1 2 3 4 5", "coil 14 14A", "coil 12 12A"],
    );
}

/// Rule 8: a piece that would lose a pin in use stays whole, for a file's word and a person's, and says so.
#[test]
fn rule_8_a_pin_in_use_never_leaves_its_piece() {
    let held = part(&["coil A1 A2", "no 13 14 23 24"], "");
    let two = part(&["coil A1 A2", "no 13 14", "no 23 24"], "");
    let at_23 = used(1, Some(4), 4, "23");
    let laid = lay(&held, &two, Word::File, std::slice::from_ref(&at_23), &defs);
    assert_eq!(said(laid.part()), ["coil A1 A2", "no 13 14 23 24"]);
    assert!(matches!(laid.lines(), [LayLine::InUse { used, .. }] if **used == at_23));
    // The next reading, once the wire is off, takes it.
    assert_eq!(
        said(lay(laid.part(), &two, Word::File, &[], &defs).part()),
        ["coil A1 A2", "no 13 14", "no 23 24"]
    );
    // His own: the contact with a wire on it that he took out of the part.
    let relay = part(&["coil A1 A2", "no 13 14", "no 23 24"], "");
    let without = part(&["coil A1 A2", "no 13 14"], "");
    let at_24 = used(2, Some(5), 1, "24");
    let laid = lay(
        &relay,
        &without,
        Word::Person,
        std::slice::from_ref(&at_24),
        &defs,
    );
    assert_eq!(said(laid.part()), ["coil A1 A2", "no 13 14", "no 23 24"]);
    assert_eq!(laid.pieces(), [Some(0), Some(1), Some(2)]);
    assert!(matches!(laid.lines(), [LayLine::InUse { .. }]));
    // An unnamed piece's own point is in use as much as a pin.
    let laid = lay(
        &part(&["coil", "no 13 14"], ""),
        &part(&["no 13 14"], ""),
        Word::Person,
        &[used(0, None, 0, "A1")],
        &defs,
    );
    assert_eq!(said(laid.part()), ["coil", "no 13 14"]);
}

/// Rule 9: a piece keeps its place, and the file's main piece is main only in a part without one.
#[test]
fn rule_9_places_hold() {
    let held = part(&["no 13 14", "coil A1 A2"], "");
    let laid = becomes(
        &held,
        &part(&["coil A1 A2", "no 13 14", "nc 21 22"], ""),
        &["no 13 14", "coil A1 A2", "nc 21 22"],
    );
    let mains: Vec<bool> = laid.part().function_template.iter().map(|t| t.main).collect();
    assert_eq!(mains, [true, false, false]);
    let laid = file(&part(&[], ""), &part(&["coil A1 A2"], ""));
    assert!(laid.part().function_template[0].main);
}

/// Rule 10: a table changes no piece, and a person's part stands whole, a renamed pin the same pin.
#[test]
fn rule_10_three_words() {
    let held = from_file(&["coil A1 A2", "no 13 14"], "");
    let row = part(&["box"], "");
    assert_eq!(*lay(&held, &row, Word::Table, &[], &defs).part(), held);
    let mut his = held.clone();
    let mut pins = his.cp_pattern.clone().into_vec();
    pins[2].designation = Ident::from_input("33").expect("a name");
    his.cp_pattern = pattern(pins);
    his.function_template.swap(0, 1);
    let laid = lay(&held, &his, Word::Person, &[used(1, Some(2), 0, "13")], &defs);
    assert_eq!(*laid.part(), his);
    assert_eq!(laid.pieces(), [Some(1), Some(0)]);
    assert_eq!(laid.pins()[&2], 2);
    assert!(laid.lines().is_empty());
}

/// A file that names no function and no pin (a macro that cannot be read) says nothing of the pieces.
#[test]
fn a_file_without_a_piece_takes_nothing_away() {
    let held = from_file(&["coil A1 A2", "no 13 14"], "");
    let laid = file(&held, &part(&[], ""));
    assert_eq!(*laid.part(), held);
}

/// A thread typed on a port that the file names anew goes with it.
#[test]
fn what_names_a_pin_follows_its_new_name() {
    let mut held = part(&["cylinder"], "");
    held.sections =
        serde_json::from_value(json!({"fluid": {"ports": [{"designation": "A", "thread": "G1/8"}]}}))
            .expect("sections");
    let laid = file(&held, &part(&["cylinder 1 2"], ""));
    let ports = &laid.part().sections.fluid.as_ref().expect("ports").ports;
    assert_eq!(ports[0].designation.as_str(), "1");
}

/// The piece of the new part each piece of the old one's functions takes, the first of them the main function (doc 07
/// §3.3.1 rule 5): a pole takes a pole, a numbered contact of the poles' look takes none, a kind is never changed.
#[test]
fn a_pole_takes_a_pole_and_a_contact_never_one() {
    use crate::part_pins::{Former, OwnFunction, pieces_after};
    let had = |old: &Part| -> Vec<Former> {
        (old.function_template.iter().enumerate())
            .map(|(was, t)| {
                let def = defs(&t.fndef).expect("a definition");
                let points = (ends(old, was, Some(&def)).iter())
                    .map(|e| (e.idx, e.name.clone(), e.name.clone()))
                    .collect();
                Former {
                    f: Id::from_uuid(ew_ids::Uuid::nil()),
                    own: OwnFunction {
                        main: was == 0,
                        piece: None,
                        def,
                        points,
                        behind: Vec::new(),
                    },
                    was,
                    used: true,
                }
            })
            .collect()
    };
    type Row = (
        &'static [&'static str],
        &'static [&'static str],
        bool,
        &'static [Option<usize>],
    );
    let rows: [Row; 6] = [
        // The auxiliary 13-14 takes no pole, though one is of its kind.
        (
            &["coil A1 A2", "no 1 2", "no 13 14"],
            &["coil A1 A2", "no 1 2", "no 3 4", "nc 21 22"],
            false,
            &[Some(0), Some(1), None],
        ),
        // A pole takes a pole, whatever it prints and wherever the new part lists its auxiliary.
        (
            &["coil A1 A2", "no 1 2", "no 3 4"],
            &["coil A1 A2", "no 13 14", "no 1/L1 2/T1", "no 3/L2 4/T2"],
            false,
            &[Some(0), Some(2), Some(3)],
        ),
        // A contact of no numbers takes any of its kind.
        (
            &["coil", "no"],
            &["coil A1 A2", "no 1 2", "no 3 4"],
            false,
            &[Some(0), Some(1)],
        ),
        // Without both 1-2 and 3-4 the pins 1-2 are no pole's.
        (
            &["coil A1 A2", "no 13 14"],
            &["coil A1 A2", "no 1 2"],
            false,
            &[Some(0), Some(1)],
        ),
        // A kind is never changed.
        (
            &["coil A1 A2", "nc 21 22"],
            &["coil A1 A2", "no 13 14", "no 23 24"],
            false,
            &[Some(0), None],
        ),
        // The same part corrected: a pair that shares no pin is of one kind.
        (
            &["coil A1 A2", "no 13 14", "nc 21 22"],
            &["coil A1 A2", "no 23 24", "no 13 14"],
            true,
            &[Some(0), Some(2), None],
        ),
    ];
    for (old, new, version, want) in rows {
        let (old, new) = (part(old, ""), part(new, ""));
        let got = pieces_after(&had(&old), &old, &new, version, &defs);
        assert_eq!(got, want, "{:?} to {:?}", said(&old), said(&new));
    }
    // Spaces around the slash ("1 / L1", "2 / T1") still count as a main pole.
    let old = part(&["coil A1 A2", "no 1 2", "no 3 4"], "");
    let mut spaced = part(&["coil A1 A2", "no 13 14", "no 1/L1 2/T1", "no 3/L2 4/T2"], "");
    let pattern: Vec<_> = (spaced.cp_pattern.iter().cloned())
        .map(|mut cp| {
            if let Some((a, b)) = cp.designation.as_str().split_once('/') {
                cp.designation = ew_mltext::Ident::from_input(&format!("{a} / {b}")).expect("ident");
            }
            cp
        })
        .collect();
    spaced.cp_pattern = ew_schema::KeyedList::from_vec(pattern).expect("pattern");
    assert_eq!(
        pieces_after(&had(&old), &old, &spaced, false, &defs),
        [Some(0), Some(2), Some(3)],
    );
}
