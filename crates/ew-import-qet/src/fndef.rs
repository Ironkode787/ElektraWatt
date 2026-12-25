// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What QElectroTech says an element definition is (doc 14 §4.3 "Function semantics"), read into the generated FnDef in
//! its own words. Which of the program's functions that is, is not said here: [`ew_schema::starter::stands_for`] is the
//! one answer (doc 14 §4.18), and [`ew_schema::starter::as_own`] writes it. A row of the person's `symbol-map.csv`
//! ([`crate::symbol_map`]) comes before both and binds a definition to a starter FnDef instead.
//!
//! [`read`] tells apart:
//!
//! - `next_report` and `previous_report`: the built-in interruption-point FnDef ([`ew_schema::starter::FN_IP`]);
//!   nothing is generated.
//! - `thumbnail`: a graphic, `Graphic / QET / Thumbnail`.
//! - A `terminal` that is no terminal of a strip: in a connections category (`114_connections`, QET's T junctions)
//!   `Junction / QET / Connection`, which the project importer makes a junction; with one terminal and an earth name in
//!   its path (`terre`, `earth`, `ground`) an earth point `EarthingBar / ProtectiveEarth / Point`, its CP of potential
//!   role PE, a device of its own (doc 14 §4.7, §4.11).
//! - Any other `terminal`: `Terminal / <type> / <function or generic>`. A fuse, sectional or diode terminal keeps it.
//! - Everything else: `BlackBox / QET / Generic`.
//!
//! The inner links are those of an element that stays as it was read; one that is a function of the program takes that
//! function's. A pair that opens links the **two** points of a master `protection` or `commutator` and of a path of
//! switches, breakers, fuses, thermostats or protections; with another count none is made and EW-IMP-119 (warning) says
//! so. The points of a terminal and of a plug are one piece of metal.

use std::collections::BTreeMap;

use ew_interop_api::QetSay;
use ew_mltext::Ident;
use ew_schema::{
    CategoryKey, ContactKind, InternalKind, InternalLinkDef, PassThroughSpec, PotentialType, starter,
};
use starter::Joined;

/// How the points of an element that stays as it was read are joined inside.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Inside {
    /// Not at all, or not told.
    None,
    /// `PassThrough{opens}` between the two points; nothing (and EW-IMP-119) for another count.
    Pair {
        /// The contact can open.
        opens: bool,
    },
    /// `Short` between consecutive points.
    Short,
}

/// What an element definition is, as QElectroTech says it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Told {
    /// Reference the built-in FnDef with this key; generate nothing.
    Builtin(&'static str),
    /// Generate a FnDef.
    Generated(Box<Generated>),
}

/// The members of a generated FnDef that QElectroTech's words decide.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Generated {
    /// Category.
    pub category: CategoryKey,
    /// Contact kind.
    pub contact_kind: ContactKind,
    /// Internal links.
    pub internal: Vec<InternalLinkDef>,
    /// The potential role of every CP, if any.
    pub potential_role: Option<PotentialType>,
    /// What the report says of an element that stays a box (EW-IMP-119, warning), if anything.
    pub box_say: Option<QetSay>,
}

/// Reads what a definition with `link_type`, its `kindInformations` entries `kind` (name → trimmed text), its collection
/// `path` and `points` terminals is, by the module documentation.
pub fn read(link_type: &str, kind: &BTreeMap<String, String>, path: Option<&str>, points: usize) -> Told {
    let made = |category: [&str; 3], contact_kind, inside, potential_role| {
        let (internal, box_say) = links(inside, points);
        Told::Generated(Box::new(Generated {
            category: key(category),
            contact_kind,
            internal,
            potential_role,
            box_say,
        }))
    };
    let ty = kind.get("type").map(String::as_str);
    let names = |words: &[&str]| path.is_some_and(|p| path_names(p, words));
    match link_type {
        "next_report" | "previous_report" => return Told::Builtin(starter::FN_IP),
        "thumbnail" => {
            return made(
                ["Graphic", "QET", "Thumbnail"],
                ContactKind::BlackBox,
                Inside::None,
                None,
            );
        }
        "terminal" if names(&["connections"]) => {
            return made(
                ["Junction", "QET", "Connection"],
                ContactKind::Terminal,
                Inside::Short,
                None,
            );
        }
        "terminal" if points == 1 && names(&["terre", "earth", "ground"]) => {
            // The category of an earth point (`EarthingBar / <kind> / Point`, as the starter's `ew.fn.pe`).
            return made(
                ["EarthingBar", "ProtectiveEarth", "Point"],
                ContactKind::Terminal,
                Inside::None,
                Some(PotentialType::Pe),
            );
        }
        "terminal" => {
            let ty = ty.unwrap_or("generic");
            let inside = match ty {
                "generic" | "ground" => Some(Inside::Short),
                "fuse" | "sectional" => Some(Inside::Pair { opens: true }),
                "diode" => Some(Inside::Pair { opens: false }),
                _ => None,
            };
            let function = kind.get("function").map(String::as_str);
            let role = match function {
                Some("phase") => Some(PotentialType::L),
                Some("neutral") => Some(PotentialType::N),
                Some("PE") => Some(PotentialType::Pe),
                _ if ty == "ground" => Some(PotentialType::Pe),
                _ => None,
            };
            let function = function.filter(|f| Ident::from_input(f).is_ok());
            if let Some(inside) = inside {
                return made(
                    ["Terminal", ty, function.unwrap_or("generic")],
                    ContactKind::Terminal,
                    inside,
                    role,
                );
            }
        }
        _ => {}
    }
    let state = kind.get("state").map(String::as_str);
    let contact = link_type == "slave" && matches!(state, Some("NO" | "NC" | "SW"));
    let master = (link_type == "master").then_some(ty).flatten();
    let inside = match master {
        Some("protection" | "commutator") => Some(Inside::Pair { opens: true }),
        Some("coil" | "plc") => Some(Inside::None),
        _ if contact => Some(Inside::Pair { opens: true }),
        _ => path.and_then(starter::path_word).map(|w| match w.joined {
            Joined::No => Inside::None,
            Joined::Opens => Inside::Pair { opens: true },
            Joined::Short => Inside::Short,
        }),
    };
    let category = ["BlackBox", "QET", "Generic"];
    let mut told = made(
        category,
        ContactKind::BlackBox,
        inside.unwrap_or(Inside::None),
        None,
    );
    if let (None, Told::Generated(g)) = (inside, &mut told) {
        g.box_say = Some(QetSay::BlackBox);
    }
    told
}

/// Whether a segment of `path` contains one of `words`.
fn path_names(path: &str, words: &[&str]) -> bool {
    starter::path_segments(path).any(|s| words.iter().any(|w| s.contains(w)))
}

/// The category of three words, which are identifiers.
fn key(words: [&str; 3]) -> CategoryKey {
    let ident =
        |s: &str| Ident::from_input(s).unwrap_or_else(|_| unreachable!("a category's word is an identifier"));
    (ident(words[0]), ident(words[1]), ident(words[2]))
}

/// The inner links of `points` points joined as `inside` says, and what the report says where a pair is expected and
/// the element has another number of points.
fn links(inside: Inside, points: usize) -> (Vec<InternalLinkDef>, Option<QetSay>) {
    let link = |a: usize, kind: InternalKind| InternalLinkDef {
        a: a as u16,
        b: a as u16 + 1,
        kind,
        extra: Default::default(),
    };
    match inside {
        Inside::None => (Vec::new(), None),
        Inside::Pair { opens } if points == 2 => {
            let pass = PassThroughSpec {
                opens,
                extra: Default::default(),
            };
            (vec![link(0, InternalKind::PassThrough(pass))], None)
        }
        Inside::Pair { .. } => {
            let count = points.into();
            (Vec::new(), Some(QetSay::PassThroughTerminals { count }))
        }
        Inside::Short => {
            let last = points.min(usize::from(u16::MAX));
            (
                (1..last).map(|i| link(i - 1, InternalKind::Short)).collect(),
                None,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generated(link: &str, kind: &[(&str, &str)], path: Option<&str>, points: usize) -> Generated {
        let kind = (kind.iter())
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        match read(link, &kind, path, points) {
            Told::Generated(g) => *g,
            Told::Builtin(k) => panic!("builtin {k}"),
        }
    }

    fn words(g: &Generated) -> [&str; 3] {
        [
            g.category.0.as_str(),
            g.category.1.as_str(),
            g.category.2.as_str(),
        ]
    }

    fn opens(g: &Generated) -> Option<bool> {
        match g.internal.as_slice() {
            [link] => match &link.kind {
                InternalKind::PassThrough(p) => Some(p.opens),
                _ => None,
            },
            _ => None,
        }
    }

    #[test]
    fn interruption_points_are_builtin() {
        for link in ["next_report", "previous_report"] {
            assert_eq!(
                read(link, &BTreeMap::new(), None, 1),
                Told::Builtin(starter::FN_IP)
            );
        }
    }

    #[test]
    fn a_pair_opens_or_the_report_says_that_it_is_none() {
        let g = generated("slave", &[("type", "simple"), ("state", "NO")], None, 2);
        assert_eq!((opens(&g), g.box_say), (Some(true), None));
        let g = generated("slave", &[("type", "power"), ("state", "SW")], None, 3);
        assert!(g.internal.is_empty());
        assert!(matches!(g.box_say, Some(QetSay::PassThroughTerminals { .. })));
        assert_eq!(
            opens(&generated("master", &[("type", "protection")], None, 2)),
            Some(true)
        );
        assert_eq!(
            opens(&generated(
                "simple",
                &[],
                Some("20_switches/30_thermostat_nc.elmt"),
                2
            )),
            Some(true)
        );
        let g = generated("simple", &[], None, 4);
        assert_eq!(
            (words(&g), &g.box_say),
            (["BlackBox", "QET", "Generic"], &Some(QetSay::BlackBox))
        );
    }

    #[test]
    fn terminals_and_what_is_filed_as_one() {
        let g = generated("terminal", &[("type", "generic"), ("function", "PE")], None, 3);
        assert_eq!(words(&g), ["Terminal", "generic", "PE"]);
        assert_eq!(g.potential_role, Some(PotentialType::Pe));
        assert_eq!(g.internal.len(), 2);
        assert!(g.internal.iter().all(|l| l.kind == InternalKind::Short));
        assert_eq!(
            words(&generated("terminal", &[], None, 2)),
            ["Terminal", "generic", "generic"]
        );
        assert_eq!(
            opens(&generated("terminal", &[("type", "diode")], None, 2)),
            Some(false)
        );
        let g = generated("terminal", &[("type", "ground")], None, 1);
        assert_eq!(g.potential_role, Some(PotentialType::Pe));
        let g = generated("terminal", &[], Some("114_connections/thru.elmt"), 3);
        assert_eq!(words(&g), ["Junction", "QET", "Connection"]);
        let g = generated("terminal", &[], Some("110_network_supplies/terre.elmt"), 1);
        assert_eq!(words(&g), ["EarthingBar", "ProtectiveEarth", "Point"]);
        assert_eq!(
            words(&generated("thumbnail", &[], None, 0)),
            ["Graphic", "QET", "Thumbnail"]
        );
    }
}
