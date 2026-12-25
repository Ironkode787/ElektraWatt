// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The names of the starter content that code refers to: the system library `ew-starter` that ships under `content/`
//! (its symbols, function definitions and forms), the version requirement of a reference to one of its items, and
//! every key a program names. ew-library's content audit finds each of them in the shipped content. What an element
//! imported from QElectroTech is among those functions (doc 14 §4.18) is said here too: [`stands_for`] and [`filled`].

use std::collections::BTreeSet;

use ew_ids::Uuid;
use ew_mltext::Ident;

use crate::{ContactKind, CpDef, FnDef, InternalLinkDef, KeyedList, PotentialType};

/// The ID of the system library `ew-starter`: the `library_id` of every starter document under `content/symbols`,
/// `content/symbols/qet10`, `content/fndefs` and `content/forms`. A starter item's ID is `v5(LIBRARY, meta.key)`
/// ([`ew_ids::v5::library_item_id`]) and its copy ID `ew_ids::v5::lib_copy_id(LIBRARY, item)` (doc 05 §13.2).
pub const LIBRARY: Uuid = Uuid::from_u128(0x7202fd8b_1024_4bf1_9e99_670772eaa589);

/// The key of the shipped system library of starter parts, `content/libraries/ew-starter-parts.ewlib`.
pub const PARTS_KEY: &str = "ew-starter-parts";

/// The ID of the system library of starter parts: `v5(LIBRARY, PARTS_KEY)`. A starter part is never changed; a
/// person makes his own from it (doc 07 §5.8).
pub fn parts_library() -> Uuid {
    ew_ids::v5::imported_id::<()>(LIBRARY, PARTS_KEY).as_uuid()
}

/// The item ID of the manufacturer record "Generic" of the starter parts, the maker of every generic starter part
/// (`v5(parts_library(), "manufacturer:Generic")`). It names no maker: the sheet and print leave it out of a part's
/// maker slot, where the chooser and the tables keep the word.
pub const GENERIC_MANUFACTURER: Uuid = Uuid::from_u128(0xf4260253_4a2b_5c11_a3d6_b01e2aa5efe6);

/// The `version_req` of a reference to a starter function definition, which are version `0.1`.
pub const VERSION_REQ: &str = "^0.1";

/// The suffix of a starter symbol's QElectroTech edition, drawn on QElectroTech's 10 px grid
/// (`ew.gen.blackbox@qet10`).
pub const QET10_EDITION: &str = "@qet10";

/// The starter symbol `key` for a page of the connection grid `grid`: its QElectroTech edition ([`QET10_EDITION`]) on
/// the QET 10 px grid, else `key` itself.
pub fn for_grid(key: &str, grid: ew_units::Grid) -> String {
    if grid == ew_units::Grid::QET_10PX {
        format!("{key}{QET10_EDITION}")
    } else {
        key.to_owned()
    }
}

/// The starter key that the symbol key `key` is an edition of: `key` up to its first `@` (`ew.gen.wire-marker@qet10`
/// and `ew.gen.wire-marker@grid-5-1` are editions of `ew.gen.wire-marker`).
pub fn edition_of(key: &str) -> &str {
    key.split('@').next().unwrap_or(key)
}

/// The starter form `form` stands for (doc 09 §3.9): the key of the starter form it is or was made from. A copy keeps
/// its item's `meta.key` when the first change forks a starter, when a page or a frame is given a copy of its own and in a
/// template's forms made so, so a copy made from a starter stands for that starter. `None` for a form of no starter
/// (a QElectroTech diagram's frame, a key of no starter).
pub fn form_stands_for(form: &crate::FormDef) -> Option<&'static str> {
    let key = form.meta.key.as_ref()?.as_str();
    KEYS.iter().copied().find(|k| *k == key)
}

/// How the points of an element are joined inside, as a word in its collection path tells ([`PathWord`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Joined {
    /// Not at all.
    No,
    /// Its two points by a contact that opens.
    Opens,
    /// All its points are one piece of metal.
    Short,
}

/// What a word in an element's collection path says of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PathWord {
    /// The word looked for in a segment.
    word: &'static str,
    /// How its points are joined inside, where it stays what it is read as.
    pub joined: Joined,
    /// Which function it is, by its number of points (0: any). None: the path does not tell it (of a thermostat or a
    /// contact it leaves open whether it opens or closes).
    functions: &'static [(usize, &'static str)],
}

/// A row of [`PATH_WORDS`].
const fn word(word: &'static str, joined: Joined, functions: &'static [(usize, &'static str)]) -> PathWord {
    PathWord {
        word,
        joined,
        functions,
    }
}

/// The words of QElectroTech's collection paths, in the order they are looked for in a segment.
const PATH_WORDS: &[PathWord] = &[
    word("contact", Joined::Opens, &[]),
    word("thermostat", Joined::Opens, &[]),
    word("position", Joined::Opens, &[]),
    word("push_button", Joined::Opens, &[]),
    word("switch", Joined::Opens, &[(2, FN_SWITCH_1P)]),
    word(
        "breaker",
        Joined::Opens,
        &[(2, FN_MCB_1P), (4, FN_MCB_2P), (6, FN_MCB_3P)],
    ),
    word("fuse", Joined::Opens, &[(2, FN_FUSE)]),
    word("protection", Joined::Opens, &[]),
    word("lamp", Joined::No, &[(2, FN_LAMP)]),
    word("signaling", Joined::No, &[]),
    word("heater", Joined::No, &[(2, FN_HEATER)]),
    word("heating", Joined::No, &[(2, FN_HEATER)]),
    word("terminal", Joined::Short, &[]),
    word("earth", Joined::Short, &[]),
    word("ground", Joined::Short, &[]),
    word("plug", Joined::Short, &[]),
    word("connector", Joined::Short, &[]),
    word("coil", Joined::No, &[(0, FN_COIL)]),
    word("relay", Joined::No, &[(0, FN_COIL)]),
    word("contactor", Joined::No, &[(0, FN_COIL)]),
];

/// What the path `path` says of its element: the first of [`PATH_WORDS`] in the file's name, else in its category, and so
/// on outwards. "contact" is not read in "contactor".
pub fn path_word(path: &str) -> Option<&'static PathWord> {
    path_segments(path).find_map(|segment| {
        let no_contactor = segment.replace("contactor", "");
        PATH_WORDS.iter().find(|w| match w.word {
            "contact" => no_contactor.contains("contact"),
            word => segment.contains(word),
        })
    })
}

/// The segments of a QElectroTech collection path as words are looked for in them: lower-cased, a leading `nn_` order
/// prefix removed, from the last (the file's name) to the first.
pub fn path_segments(path: &str) -> impl Iterator<Item = String> + '_ {
    let path = path.strip_prefix("embed://").unwrap_or(path);
    path.split('/').rev().filter(|s| !s.is_empty()).map(|s| {
        let s = s.to_lowercase();
        let digits = s.bytes().take_while(u8::is_ascii_digit).count();
        match s[digits..].strip_prefix('_') {
            Some(rest) if digits > 0 => rest.to_owned(),
            _ => s,
        }
    })
}

/// Whether `def` is still in QElectroTech's words, as the importer reads an element before it says what it is, and as a
/// project imported by an earlier version holds it: a category of the importer's own (`…/QET/…`, `Contact/simple/NO`,
/// `Terminal/generic/PE`), which no part names. An element's own graphic and a junction element stay in them.
fn in_qet_words(def: &FnDef) -> bool {
    match (def.category.0.as_str(), def.category.1.as_str()) {
        ("Graphic" | "Junction", _) => false,
        ("Contact", _) | (_, "QET") => true,
        ("Terminal", kind) => matches!(kind, "generic" | "ground" | "fuse" | "sectional" | "diode"),
        _ => false,
    }
}

/// The starter function an element imported from QElectroTech is (doc 14 §4.18), by what QElectroTech says of it: its
/// kind and state (`qet.kind`), the path of its definition and its number of points. The one answer to what an imported
/// element is, for the importer and for a project an earlier version imported ([`as_own`] writes it). `None` for what
/// QElectroTech does not tell (the element stays a box until a person says it), for a fuse, sectional or diode terminal,
/// which the starter has not, and for a definition that says itself what it is.
pub fn stands_for(def: &FnDef) -> Option<&'static str> {
    if !in_qet_words(def) {
        return None;
    }
    let kind = def.extra.get("qet.kind");
    let word = |name: &str| kind.and_then(|k| k.get(name)).and_then(|v| v.as_str());
    let points = def.cps.len();
    match (def.category.0.as_str(), def.category.1.as_str()) {
        ("Terminal", "ground") => return Some(FN_TERMINAL_PE),
        ("Terminal", "generic") if def.category.2.as_str() == "PE" => return Some(FN_TERMINAL_PE),
        ("Terminal", "generic") => return Some(FN_TERMINAL),
        ("Terminal", kind) if kind != "QET" => return None,
        _ => {}
    }
    match word("type") {
        Some("coil") => return Some(FN_COIL),
        Some("simple" | "power" | "delayOn" | "delayOff" | "delayOnOff") => {
            let ends: Vec<Option<char>> = def
                .cps
                .iter()
                .map(|c| c.designation.as_str().chars().last())
                .collect();
            let change_over = points == 3 && ['1', '2', '4'].iter().all(|n| ends.contains(&Some(*n)));
            return match word("state") {
                Some("NO") if points == 2 => Some(FN_CONTACT_NO),
                Some("NC") if points == 2 => Some(FN_CONTACT_NC),
                Some("SW") if change_over => Some(FN_CONTACT_CO),
                _ => None,
            };
        }
        _ => {}
    }
    let path = def
        .meta
        .sources
        .iter()
        .find_map(|s| s.strip_prefix("qet.path:"))?;
    let key = (path_word(path)?.functions.iter())
        .find(|(n, _)| *n == points || *n == 0 && points > 0)
        .map(|(_, key)| *key)?;
    // A master that QElectroTech calls something else than a coil (a protection) is none by its path.
    (word("type").is_none() || key != FN_COIL).then_some(key)
}

/// Which pin of a function each connection point is, by their names (doc 07 §3.3.1). `printed` is what a part prints at
/// each of `pins`; empty where no part is known. The names of all points together decide, by the first of these that
/// tells every one of them another pin: they are the function's pins; they are what the part prints there; of a contact,
/// they end in the last figures of its pins (23 is 13's pin). Where none does, each point goes by its own name, the
/// function's and then the part's, and the points left take the pins left, in order. `None` for a point beyond the pins.
pub fn pins_of(points: &[&str], pins: &[&str], printed: &[&str], contact: bool) -> Vec<Option<usize>> {
    /// Whether a name tells the pin at an index.
    type Tells<'a> = &'a dyn Fn(&str, usize) -> bool;
    let own = |point: &str, k: usize| point.eq_ignore_ascii_case(pins[k]);
    let part = |point: &str, k: usize| printed.get(k).is_some_and(|p| point.eq_ignore_ascii_case(p));
    let last = |point: &str, k: usize| contact && figure(point, pins[k]);
    let place = |_: &str, _: usize| true;
    // The pins of the points `out` leaves, by `tells`, each taken once.
    let take = |mut out: Vec<Option<usize>>, tells: Tells<'_>| {
        for (n, point) in points.iter().enumerate() {
            if out[n].is_none() {
                out[n] = (0..pins.len()).find(|k| !out.contains(&Some(*k)) && tells(point, *k));
            }
        }
        out
    };
    let none = vec![None; points.len()];
    let readings: [Tells<'_>; 3] = [&own, &part, &last];
    (readings.into_iter().map(|tells| take(none.clone(), tells)))
        .find(|all| all.iter().all(Option::is_some))
        .unwrap_or_else(|| take(take(take(none.clone(), &own), &part), &place))
}

/// Whether contact pins `a` and `b` have one last figure, which tells the pin of a contact (23 is 13's pin).
fn figure(a: &str, b: &str) -> bool {
    a.chars().last() == b.chars().last()
}

/// Whether contact kind `kind` is a contact's: normally open, normally closed or change-over.
fn is_contact(kind: &ContactKind) -> bool {
    matches!(kind, ContactKind::No | ContactKind::Nc | ContactKind::Co)
}

/// How the source of an item begins that an import made of an element of another drawing program.
pub const IMPORTED_SOURCE: &str = "qet.file:";

/// Whether an import made `def` for an element of another drawing program: it says what that program says of it.
pub fn imported(def: &FnDef) -> bool {
    def.meta.sources.iter().any(|s| s.starts_with(IMPORTED_SOURCE))
}

/// Whether QElectroTech gives connection point `cp` of an imported element no name that can be printed: its designation
/// is then the program's.
pub fn unnamed(cp: &CpDef) -> bool {
    cp.extra.contains_key("qet.name")
}

/// The index of each point's pin of `function`, by [`pins_of`]; a point without a name of its own has none to compare.
fn paired(def: &FnDef, function: &FnDef) -> Vec<Option<u16>> {
    let points: Vec<&str> = (def.cps.iter())
        .map(|c| if unnamed(c) { "" } else { c.designation.as_str() })
        .collect();
    let pins: Vec<&str> = function.cps.iter().map(|c| c.designation.as_str()).collect();
    (pins_of(&points, &pins, &[], is_contact(&function.contact_kind)).into_iter())
        .map(|k| k.and_then(|k| function.cps.as_slice().get(k)).map(|c| c.idx))
        .collect()
}

/// The imported definition `def` written as the program's own function `function` (doc 14 §4.18), the one filling of the
/// importer, the step on open and `symbol.set_function`: it takes the function's category, contact kind, flags and inner
/// links, and each point what its pin is (side, level, clamp, role). `pins` gives the pin (its index in `function`) of
/// each point in order, as a person says it; absent, they pair by name, else in order ([`pins_of`]). A point keeps its
/// index, so that no wire moves, and the name the element gives it; one without a name takes its pin's, and so does one a
/// person gives a pin of another name, by which a part is matched to it. What an element is does not say which conductor
/// a point carries: unless a person or the point's own name says the pin, the point gets no potential role of it, and one
/// without a name is numbered where its pin has such a role (a heater's 1 and 2, never L and N). A point without a pin
/// keeps its inner links; a function without pins (the box) leaves the points and their inner links as they are.
pub fn filled(def: &FnDef, function: &FnDef, pins: Option<&[Option<u16>]>) -> FnDef {
    let mut out = def.clone();
    out.category = function.category.clone();
    out.contact_kind = function.contact_kind.clone();
    out.flags = function.flags.clone();
    let said = pins.is_some();
    let pins = pins.map_or_else(|| paired(def, function), <[Option<u16>]>::to_vec);
    let pin_at = |k: usize| {
        let idx = pins.get(k).copied().flatten()?;
        function.cps.iter().find(|p| p.idx == idx)
    };
    let cps: Vec<CpDef> = (def.cps.iter().enumerate())
        .map(|(k, cp)| {
            let pin = pin_at(k);
            let mut cp = cp.clone();
            let tells = |p: &CpDef| {
                let (own, pin) = (cp.designation.as_str(), p.designation.as_str());
                own.eq_ignore_ascii_case(pin) || is_contact(&function.contact_kind) && figure(own, pin)
            };
            let nameless = unnamed(&cp);
            let conductor = pin.filter(|p| said || !nameless && tells(p));
            if nameless || said && pin.is_some_and(|p| !tells(p)) {
                let number = || Ident::from_input(&(k + 1).to_string()).ok();
                let name = pin.filter(|p| said || p.potential_role.is_none());
                if let Some(name) = name.map(|p| p.designation.clone()).or_else(number) {
                    cp.designation = name;
                }
            }
            CpDef {
                potential_role: conductor
                    .and_then(|p| p.potential_role.clone())
                    .or_else(|| told_role(def))
                    .or_else(|| cp.potential_role.clone()),
                source_output: pin.is_some_and(|p| p.source_output),
                optional: pin.is_some_and(|p| p.optional),
                level: pin.and_then(|p| p.level),
                side: pin.and_then(|p| p.side.clone()),
                clamp: pin.and_then(|p| p.clamp.clone()),
                ..cp
            }
        })
        .collect();
    let point_of = |pin: u16| {
        let k = pins.iter().position(|p| *p == Some(pin))?;
        def.cps.as_slice().get(k).map(|c| c.idx)
    };
    let without_pin: BTreeSet<u16> = (def.cps.iter().enumerate())
        .filter(|(k, _)| pin_at(*k).is_none())
        .map(|(_, c)| c.idx)
        .collect();
    let own = |l: &&InternalLinkDef| without_pin.contains(&l.a) || without_pin.contains(&l.b);
    let given = function.internal.iter().filter_map(|l| {
        Some(InternalLinkDef {
            a: point_of(l.a)?,
            b: point_of(l.b)?,
            ..l.clone()
        })
    });
    out.internal = given.chain(def.internal.iter().filter(own).cloned()).collect();
    if let Ok(cps) = KeyedList::from_vec(cps) {
        out.cps = cps;
    }
    out
}

/// The potential role QElectroTech gives a terminal's points by its `function`.
fn told_role(def: &FnDef) -> Option<PotentialType> {
    match def.extra.get("qet.kind")?.get("function")?.as_str()? {
        "phase" => Some(PotentialType::L),
        "neutral" => Some(PotentialType::N),
        "PE" => Some(PotentialType::Pe),
        _ => None,
    }
}

/// The imported definition `def`, still in QElectroTech's words, written as what it is ([`stands_for`], [`filled`]), a
/// box where QElectroTech does not tell; `starter` gives the starter function of a key. A fuse, sectional or diode
/// terminal stays its own function, its points with a terminal's sides. `None` where nothing is to be written: a
/// definition that says what it is, or a starter that lacks the function.
pub fn as_own(def: &FnDef, starter: impl Fn(&str) -> Option<FnDef>) -> Option<FnDef> {
    if !in_qet_words(def) {
        return None;
    }
    let special = def.category.0.as_str() == "Terminal"
        && matches!(def.category.1.as_str(), "fuse" | "sectional" | "diode");
    let after = if special {
        let sides = filled(def, &starter(FN_TERMINAL)?, None);
        FnDef {
            cps: sides.cps,
            ..def.clone()
        }
    } else {
        filled(def, &starter(stands_for(def).unwrap_or(FN_BLACKBOX))?, None)
    };
    (after != *def).then_some(after)
}

/// Declares each key as a constant and [`KEYS`] as the list of them all.
macro_rules! keys {
    ($($(#[doc = $doc:literal])* $name:ident = $key:literal;)*) => {
        $($(#[doc = $doc])* pub const $name: &str = $key;)*

        /// Every key of this module, which the content audit finds in the shipped content.
        pub const KEYS: &[&str] = &[$($name),*];
    };
}

keys! {
    /// The function definition of a terminal.
    FN_TERMINAL = "ew.fn.terminal";
    /// The function definition of a PE terminal.
    FN_TERMINAL_PE = "ew.fn.terminal-pe";
    /// The function definition of a normally open contact: what a main pole of a contactor or a switch is drawn as.
    FN_CONTACT_NO = "ew.fn.contact-no";
    /// The function definition of a normally closed contact.
    FN_CONTACT_NC = "ew.fn.contact-nc";
    /// The function definition of a change-over contact.
    FN_CONTACT_CO = "ew.fn.contact-co";
    /// The function definition of a relay's or a contactor's coil.
    FN_COIL = "ew.fn.coil";
    /// The function definition of a lamp.
    FN_LAMP = "ew.fn.lamp";
    /// The function definition of a heater.
    FN_HEATER = "ew.fn.heater";
    /// The function definition of a fuse.
    FN_FUSE = "ew.fn.fuse";
    /// The function definition of a switch of one pole.
    FN_SWITCH_1P = "ew.fn.switch-1p";
    /// The function definition of a miniature circuit breaker of one pole.
    FN_MCB_1P = "ew.fn.mcb-1p";
    /// The function definition of a miniature circuit breaker of two poles.
    FN_MCB_2P = "ew.fn.mcb-2p";
    /// The function definition of a miniature circuit breaker of three poles.
    FN_MCB_3P = "ew.fn.mcb-3p";
    /// EW's generic black box: the function of a part's pins that no other definition maps.
    FN_BLACKBOX = "ew.fn.blackbox";
    /// The interruption point's function definition, which QElectroTech's `next_report` and `previous_report`
    /// elements reference instead of a generated one (doc 07 §2.3, doc 14 §4.3). `ew.gen.ip` is the key of the
    /// interruption point's *symbol*, never of a function definition.
    FN_IP = "ew.fn.ip";
    /// The function definition of the program's own graphics (a junction, a cable mark, the bus symbol).
    FN_GRAPHIC = "ew.fn.graphic";
    /// The coil of a valve on its own, its pins wired (A1, A2): what a new valve's coil piece is (doc 07 §5.14 rule 4).
    FN_VALVE_COIL = "ew.fn.valve-coil";
    /// The solenoid inside a valve on a valve terminal, driven through the terminal (its point not physical).
    FN_VALVE_SOLENOID = "ew.fn.valve-solenoid";
    /// The black box's symbol.
    GEN_BLACKBOX = "ew.gen.blackbox";
    /// The black box's symbol, QElectroTech edition (what [`for_grid`] names on that grid).
    GEN_BLACKBOX_QET10 = "ew.gen.blackbox@qet10";
    /// The bus symbol: a device on a bus-topology page, whose body and sockets are derived from its part's network
    /// ports (`ew_derive::bus_symbol`, doc 10 §2.7); the copy holds no graphics.
    GEN_BUS = "ew.gen.bus";
    /// The bus symbol, QElectroTech edition (what [`for_grid`] names on that grid).
    GEN_BUS_QET10 = "ew.gen.bus@qet10";
    /// The wide module of an overview.
    OVW_MODULE_WIDE = "ew.ovw.module-wide";
    /// The wide module of an overview, QElectroTech edition (what [`for_grid`] names on that grid).
    OVW_MODULE_WIDE_QET10 = "ew.ovw.module-wide@qet10";
    /// The wire marker's symbol, which the marker tool places.
    GEN_WIRE_MARKER = "ew.gen.wire-marker";
    /// The interruption point's source form: the outgoing arrow.
    GEN_IP = "ew.gen.ip";
    /// The interruption point's target form: the incoming arrow.
    GEN_IP_TARGET = "ew.gen.ip-target";
    /// [`GEN_IP`], QElectroTech edition.
    GEN_IP_QET10 = "ew.gen.ip@qet10";
    /// [`GEN_IP_TARGET`], QElectroTech edition.
    GEN_IP_TARGET_QET10 = "ew.gen.ip-target@qet10";
    /// The fluid line's interruption point, source form (FR-FLU-030).
    ISO_IP = "ew.iso.ip";
    /// The fluid line's interruption point, target form.
    ISO_IP_TARGET = "ew.iso.ip-target";
    /// [`ISO_IP`], QElectroTech edition.
    ISO_IP_QET10 = "ew.iso.ip@qet10";
    /// [`ISO_IP_TARGET`], QElectroTech edition.
    ISO_IP_TARGET_QET10 = "ew.iso.ip-target@qet10";
    /// The frame form of dividers, and of pages without a form.
    NOGRID_FRAME = "ew.frame.qet-a4-landscape-nogrid";
    /// The shipped frame with the column and row grid.
    GRID_FRAME = "ew.frame.qet-a4-landscape-grid";
    /// The shipped cover frame.
    COVER_FRAME = "ew.frame.qet-a4-landscape-cover";
    /// The shipped title block, which the shipped A4 frames name and which reproduces QElectroTech's default
    /// template.
    TITLE_BLOCK = "ew.titleblock.qet-a4";
    /// The shipped A3 frame with the grid, which names the A3 title block.
    A3_GRID_FRAME = "ew.frame.qet-a3-landscape-grid";
}

#[cfg(test)]
mod tests {
    use super::*;

    /// L1-5: the library ID is the decided value. That every starter document carries it, and that every key names
    /// one, is checked by ew-library's content audit, outside this permissive crate.
    #[test]
    fn the_library_is_the_decided_value() {
        assert_eq!(LIBRARY.to_string(), "7202fd8b-1024-4bf1-9e99-670772eaa589");
    }

    /// An imported definition of category `category` with QElectroTech's `kind`, the path `path` and a point per name.
    fn imported(category: [&str; 3], kind: serde_json::Value, path: Option<&str>, points: &[&str]) -> FnDef {
        let cps: Vec<_> = (points.iter().enumerate())
            .map(|(i, name)| {
                if name.is_empty() {
                    serde_json::json!({"idx": i, "designation": (i + 1).to_string(), "qet.name": ""})
                } else {
                    serde_json::json!({"idx": i, "designation": name})
                }
            })
            .collect();
        let sources: Vec<String> = path.iter().map(|p| format!("qet.path:{p}")).collect();
        serde_json::from_value(serde_json::json!({
            "meta": {"sources": sources}, "category": category, "contact_kind": "black_box", "cps": cps,
            "qet.kind": kind,
        }))
        .expect("a definition")
    }

    /// Doc 14 §4.18, the table: what QElectroTech's kind, state, path and number of points tell, and what they do not.
    #[test]
    fn what_qelectrotech_says_names_a_function_of_the_program() {
        let raw = ["BlackBox", "QET", "Generic"];
        let by_kind =
            |kind: serde_json::Value, points: &[&str]| stands_for(&imported(raw, kind, None, points));
        let contact = |state: &str| serde_json::json!({"type": "simple", "state": state});
        assert_eq!(
            by_kind(serde_json::json!({"type": "coil"}), &["A1", "A2"]),
            Some(FN_COIL)
        );
        assert_eq!(by_kind(contact("NO"), &["", ""]), Some(FN_CONTACT_NO));
        assert_eq!(by_kind(contact("NC"), &["21", "22"]), Some(FN_CONTACT_NC));
        assert_eq!(by_kind(contact("SW"), &["12", "11", "14"]), Some(FN_CONTACT_CO));
        assert_eq!(
            by_kind(contact("SW"), &["", "", ""]),
            None,
            "which point is common is not told"
        );
        assert_eq!(by_kind(contact("NO"), &["1", "2", "3"]), None);
        assert_eq!(
            by_kind(serde_json::json!({"type": "protection"}), &["1", "2"]),
            None
        );

        let none = || serde_json::json!({});
        let by_path = |path: &str, n: usize| stands_for(&imported(raw, none(), Some(path), &vec![""; n]));
        assert_eq!(
            by_path("embed://import/10_electric/40_signaling/lamp_red.elmt", 2),
            Some(FN_LAMP)
        );
        assert_eq!(
            by_path("10_electric/11_circuit_breakers/q.elmt", 4),
            Some(FN_MCB_2P)
        );
        assert_eq!(by_path("10_electric/11_circuit_breakers/q.elmt", 3), None);
        assert_eq!(
            by_path("20_switches/30_thermostat_nc.elmt", 2),
            None,
            "NO or NC is not told"
        );
        assert_eq!(
            by_path("310_relays_contactors_contacts/01_coils/k.elmt", 2),
            Some(FN_COIL)
        );
        assert_eq!(
            by_path("310_relays_contactors_contacts/02_contacts/k.elmt", 2),
            None
        );
        assert_eq!(by_path("310_contactors/k.elmt", 2), Some(FN_COIL));
        assert_eq!(by_path("misc/thing.elmt", 2), None);

        let terminal = |kind: &str, function: &str| {
            stands_for(&imported(["Terminal", kind, function], none(), None, &["", ""]))
        };
        assert_eq!(terminal("generic", "phase"), Some(FN_TERMINAL));
        assert_eq!(terminal("generic", "PE"), Some(FN_TERMINAL_PE));
        assert_eq!(terminal("ground", "generic"), Some(FN_TERMINAL_PE));
        assert_eq!(terminal("fuse", "generic"), None);
        // What says itself what it is, is not asked again: a person's word stays.
        let said = imported(
            ["Lighting", "Lamp", "Cabinet"],
            serde_json::json!({"type": "coil"}),
            None,
            &["1", "2"],
        );
        assert_eq!(stands_for(&said), None);
        assert_eq!(as_own(&said, |_| Some(said.clone())), None);
    }

    /// The points pair with the pins by what tells them all: the function's names, a part's, a contact's last figures;
    /// else each by its name and the rest in order.
    #[test]
    fn points_pair_with_pins_by_name_then_in_order() {
        let pair = |points: &[&str], pins: &[&str], printed: &[&str], contact| {
            pins_of(points, pins, printed, contact)
        };
        let turned = [Some(1), Some(0)];
        let in_order = [Some(0), Some(1)];
        assert_eq!(pair(&["A2", "a1"], &["A1", "A2"], &[], false), turned);
        assert_eq!(pair(&["24", "23"], &["13", "14"], &[], true), turned);
        assert_eq!(pair(&["", ""], &["X1", "X2"], &[], false), in_order);
        assert_eq!(
            pair(&["9", "N", "7", "8"], &["L", "N", "PE"], &[], false),
            [Some(0), Some(1), Some(2), None]
        );
        // 3 alone reads as 13; with 1 beside it, it is no last figure.
        assert_eq!(pair(&["1", "3"], &["13", "14"], &[], true), in_order);
        assert_eq!(pair(&["1", "3"], &["13", "14"], &["3", "1"], true), turned);
        // The function's names come before the part's.
        assert_eq!(pair(&["14", "13"], &["13", "14"], &["14", "13"], true), turned);
        assert_eq!(pair(&["+", "A2"], &["A2", "A1"], &["A1", "A2"], false), turned);
    }

    /// The filling keeps a point's index and name, gives an unnamed point its pin's, and keeps the inner link of a point
    /// the function has no pin for.
    #[test]
    fn the_filling_keeps_the_points_and_takes_the_functions_words() {
        let terminal: FnDef = serde_json::from_value(serde_json::json!({
            "category": ["Terminal", "FeedThrough", "1Level"], "contact_kind": "terminal",
            "cps": [{"idx": 0, "designation": "1", "level": 1, "side": "side1"},
                    {"idx": 1, "designation": "2", "level": 1, "side": "side2"}],
            "internal": [{"a": 0, "b": 1, "kind": "short"}],
        }))
        .expect("a definition");
        let mut three = imported(
            ["Terminal", "generic", "generic"],
            serde_json::json!({}),
            None,
            &["T", "", ""],
        );
        three.internal = serde_json::from_value(serde_json::json!([
            {"a": 0, "b": 1, "kind": "short"}, {"a": 1, "b": 2, "kind": "short"}
        ]))
        .expect("links");
        let own = as_own(&three, |key| (key == FN_TERMINAL).then(|| terminal.clone())).expect("written");
        assert_eq!(own.category, terminal.category);
        let names: Vec<&str> = own.cps.iter().map(|c| c.designation.as_str()).collect();
        assert_eq!(names, ["T", "2", "3"]);
        let sides: Vec<bool> = own.cps.iter().map(|c| c.side.is_some()).collect();
        assert_eq!(sides, [true, true, false]);
        assert_eq!(own.internal, three.internal);
        assert_eq!(as_own(&own, |_| Some(terminal.clone())), None, "written once");
    }
}
