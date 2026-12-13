// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The symbol map (doc 14 §4.17): the person's table that binds element definitions of a QElectroTech set to starter
//! functions (coils, contacts, terminals and interruption points), their terminals to the function's connection points
//! and their own texts to the tag, the number and the cross-reference, the element's drawing, place and texts kept.
//!
//! The host reads `symbol-map.csv` beside the `.qet` ([`MAP_FILE`]) and hands its rows over as [`MapRow`]s (the
//! importer reads no file); [`SymbolMap::new`] checks them against the starter FnDefs, so that a wrong row refuses the
//! import in words before anything is read, and the project importer applies a definition's row
//! ([`crate::QetProjectImporter::with_map`]).

use ew_schema::{ContactKind, FnDef, LibCopy, LibDocument};

use crate::project::builtins::Builtins;

/// The file name of the symbol map, in the folder of the `.qet` it maps.
pub const MAP_FILE: &str = "symbol-map.csv";

/// The columns of the map, in their order; `element` and `function` are required.
pub const COLUMNS: [&str; 6] = ["element", "function", "cps", "tag", "number", "xref"];

/// One row of the map as the host read it: its line and its cells verbatim, empty for a column the table has not.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct MapRow {
    /// The 1-based line of the row.
    pub line: u32,
    /// The element definition: a collection path or its end, or the definition's UUID.
    pub element: String,
    /// The key of the starter FnDef.
    pub function: String,
    /// The FnDef's CP designations, one per terminal, separated by spaces.
    pub cps: String,
    /// The text that prints the tag (a coil's, a contact's; an interruption point's name).
    pub tag: String,
    /// The text that prints a terminal's number.
    pub number: String,
    /// The text that prints an interruption point's cross-reference.
    pub xref: String,
}

/// Why a map is refused: the line, the column at fault, and what is wrong ([`MapWhy`]), which the program words in the
/// reader's language. It has no `Display`: no English of the reader reaches a person.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MapError {
    /// The 1-based line; 1 for the header.
    pub line: u32,
    /// The column at fault.
    pub column: &'static str,
    /// What is wrong.
    pub why: MapWhy,
}

/// What is wrong with a row of the map.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MapWhy {
    /// The row names no element definition.
    NoElement,
    /// The element `element`, as the row names it, is mapped by the row at line `earlier` already.
    MappedAlready {
        /// The element as the row names it.
        element: String,
        /// The line of the earlier row.
        earlier: u32,
    },
    /// The row names no function definition.
    NoFunction,
    /// No starter function definition has the key `key`.
    UnknownFunction {
        /// The key as the row names it.
        key: String,
    },
    /// The function definition `key` is no coil, contact, terminal or interruption point.
    NotBound {
        /// Its key.
        key: String,
    },
    /// The function definition `key` has no connection point `cp`; it has `has`.
    NoCp {
        /// Its key.
        key: String,
        /// The designation the row names.
        cp: String,
        /// The designations it has.
        has: Vec<String>,
    },
    /// The connection point `cp` is named twice.
    CpTwice {
        /// Its designation.
        cp: String,
    },
    /// The cell `cell` of a text column names no text.
    NoText {
        /// The cell as typed.
        cell: String,
    },
    /// What the row binds takes nothing in the column (a coil's `number`).
    NotTaken {
        /// What the row binds.
        kind: BindKind,
    },
}

/// What a row binds an element to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BindKind {
    /// A device's main function (contact kind coil).
    Coil,
    /// A contact (NO, NC, change-over): an auxiliary function of its master's device, else a device of its own.
    Contact,
    /// A terminal of a strip.
    Terminal,
    /// An interruption point.
    Ip,
}

/// Which of a placed element's own texts a row names (doc 14 §4.17).
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum TextRef {
    /// The label information (also a composite text of it alone).
    Label,
    /// The first user text.
    User,
    /// Another element information, by name.
    Info(String),
    /// No text.
    None,
}

/// Which definitions a row names.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Element {
    /// A collection path, or its end after a `/`, without `embed://` and `import/`.
    Path(String),
    /// A definition UUID, lower case without braces.
    Uuid(String),
}

/// One checked row.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Binding {
    pub(crate) line: u32,
    element: Element,
    /// The starter FnDef.
    pub(crate) fndef: LibCopy<FnDef>,
    /// Its key.
    pub(crate) key: String,
    pub(crate) kind: BindKind,
    /// The FnDef CP index of each terminal, in definition order; `None`: terminal `i` is CP `i`.
    pub(crate) cps: Option<Vec<u16>>,
    pub(crate) tag: TextRef,
    pub(crate) number: TextRef,
    pub(crate) xref: TextRef,
}

/// The checked rows of a symbol map.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct SymbolMap {
    rows: Vec<Binding>,
}

/// A collection path without `embed://` and a leading `import/`, the form rows and definitions are compared in.
fn bare_path(p: &str) -> &str {
    let p = p.trim();
    let p = p.strip_prefix("embed://").unwrap_or(p);
    p.strip_prefix("import/").unwrap_or(p)
}

/// A UUID text lower case without braces, when `s` is one.
pub(crate) fn bare_uuid(s: &str) -> Option<String> {
    let t = s.trim().trim_start_matches('{').trim_end_matches('}');
    ew_ids::Uuid::parse_str(t).ok().map(|u| u.to_string())
}

/// The kind of FnDef `def` the map binds, or why it binds none.
fn kind_of(key: &str, def: &FnDef) -> Result<BindKind, MapWhy> {
    match (def.category.0.as_str(), &def.contact_kind) {
        ("InterruptionPoint", _) => Ok(BindKind::Ip),
        ("Terminal" | "TerminalEarth", _) => Ok(BindKind::Terminal),
        (_, ContactKind::Coil) => Ok(BindKind::Coil),
        (_, ContactKind::No | ContactKind::Nc | ContactKind::Co) => Ok(BindKind::Contact),
        _ => Err(MapWhy::NotBound { key: key.to_owned() }),
    }
}

/// A text column's cell: empty for the kind's default, `label`, `user`, `-` or an information name.
fn text_ref(cell: &str, default: TextRef) -> Result<TextRef, MapWhy> {
    match cell.trim() {
        "" => Ok(default),
        "label" => Ok(TextRef::Label),
        "user" => Ok(TextRef::User),
        "-" => Ok(TextRef::None),
        name if name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') =>
        {
            Ok(TextRef::Info(name.to_owned()))
        }
        other => Err(MapWhy::NoText {
            cell: other.to_owned(),
        }),
    }
}

impl SymbolMap {
    /// The map of `rows`, their functions resolved in the starter documents `docs`.
    ///
    /// # Errors
    ///
    /// [`MapError`] for the first wrong row (doc 14 §4.17): an empty element or function, a function no starter FnDef
    /// has or one the map binds none of (no coil, contact, terminal or interruption point), a CP designation the
    /// FnDef has not or one named twice, a text cell that names no text or a column the row's kind does not take, and
    /// an element named by an earlier row.
    pub fn new(
        rows: Vec<MapRow>,
        docs: impl IntoIterator<Item = LibDocument>,
    ) -> Result<SymbolMap, MapError> {
        let builtins = Builtins::new(docs);
        let mut out: Vec<Binding> = Vec::with_capacity(rows.len());
        for row in rows {
            let err = |column: &'static str, why: MapWhy| MapError {
                line: row.line,
                column,
                why,
            };
            let named = row.element.trim();
            if named.is_empty() {
                return Err(err("element", MapWhy::NoElement));
            }
            let element = match bare_uuid(named) {
                Some(u) => Element::Uuid(u),
                None => Element::Path(bare_path(named).to_owned()),
            };
            if let Some(earlier) = out.iter().find(|b| b.element == element) {
                return Err(err(
                    "element",
                    MapWhy::MappedAlready {
                        element: named.to_owned(),
                        earlier: earlier.line,
                    },
                ));
            }
            let key = row.function.trim();
            if key.is_empty() {
                return Err(err("function", MapWhy::NoFunction));
            }
            let Some(fndef) = builtins.fndef(key) else {
                return Err(err("function", MapWhy::UnknownFunction { key: key.to_owned() }));
            };
            let kind = kind_of(key, &fndef.item).map_err(|m| err("function", m))?;
            let cps = match row.cps.split_whitespace().collect::<Vec<_>>() {
                list if list.is_empty() => None,
                list => {
                    let mut idx = Vec::with_capacity(list.len());
                    for d in list {
                        let Some(cp) = fndef.item.cps.iter().find(|c| c.designation.as_str() == d) else {
                            return Err(err(
                                "cps",
                                MapWhy::NoCp {
                                    key: key.to_owned(),
                                    cp: d.to_owned(),
                                    has: fndef
                                        .item
                                        .cps
                                        .iter()
                                        .map(|c| c.designation.as_str().to_owned())
                                        .collect(),
                                },
                            ));
                        };
                        if idx.contains(&cp.idx) {
                            return Err(err("cps", MapWhy::CpTwice { cp: d.to_owned() }));
                        }
                        idx.push(cp.idx);
                    }
                    Some(idx)
                }
            };
            let unused = |column: &'static str, cell: &str| {
                if cell.trim().is_empty() {
                    Ok(TextRef::None)
                } else {
                    Err(err(column, MapWhy::NotTaken { kind }))
                }
            };
            let (tag, number, xref) = match kind {
                BindKind::Coil | BindKind::Contact => (
                    text_ref(&row.tag, TextRef::Label).map_err(|m| err("tag", m))?,
                    unused("number", &row.number)?,
                    unused("xref", &row.xref)?,
                ),
                // A terminal prints its number as its tag.
                BindKind::Terminal => (
                    unused("tag", &row.tag)?,
                    text_ref(&row.number, TextRef::User).map_err(|m| err("number", m))?,
                    unused("xref", &row.xref)?,
                ),
                BindKind::Ip => (
                    text_ref(&row.tag, TextRef::User).map_err(|m| err("tag", m))?,
                    unused("number", &row.number)?,
                    text_ref(&row.xref, TextRef::Label).map_err(|m| err("xref", m))?,
                ),
            };
            out.push(Binding {
                line: row.line,
                element,
                fndef: fndef.clone(),
                key: key.to_owned(),
                kind,
                cps,
                tag,
                number,
                xref,
            });
        }
        Ok(SymbolMap { rows: out })
    }

    /// The number of rows.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether the map has no row.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The rows, in table order.
    pub(crate) fn rows(&self) -> &[Binding] {
        &self.rows
    }

    /// The row of the definition at collection path `path` with the UUID `uuid`: the row of its UUID, else the row whose
    /// path is the longest end of its path.
    pub(crate) fn binding(&self, path: &str, uuid: Option<&str>) -> Option<&Binding> {
        let uuid = uuid.and_then(bare_uuid);
        if let Some(b) = self
            .rows
            .iter()
            .find(|b| matches!(&b.element, Element::Uuid(u) if Some(u) == uuid.as_ref()))
        {
            return Some(b);
        }
        let path = bare_path(path);
        self.rows
            .iter()
            .filter_map(|b| match &b.element {
                Element::Path(p) if path == p || path.ends_with(&format!("/{p}")) => Some((p.len(), b)),
                _ => None,
            })
            .max_by_key(|(n, _)| *n)
            .map(|(_, b)| b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(line: u32, element: &str, function: &str, cps: &str) -> MapRow {
        MapRow {
            line,
            element: element.into(),
            function: function.into(),
            cps: cps.into(),
            ..MapRow::default()
        }
    }

    fn starter() -> Vec<LibDocument> {
        [
            "ew.fn.coil",
            "ew.fn.contact-no",
            "ew.fn.terminal",
            "ew.fn.ip",
            "ew.fn.lamp",
        ]
        .iter()
        .map(|k| {
            let path = format!("{}/../../content/fndefs/{k}.json", env!("CARGO_MANIFEST_DIR"));
            LibDocument::from_json(&std::fs::read_to_string(path).expect("a starter FnDef")).expect("a FnDef")
        })
        .collect()
    }

    #[test]
    fn rows_resolve_their_kind_and_connection_points() {
        let map = SymbolMap::new(
            vec![
                row(2, "01_coils/coil.elmt", "ew.fn.coil", "A2 A1"),
                row(
                    3,
                    "{6F9619FF-8B86-D011-B42D-00C04FC964FF}",
                    "ew.fn.contact-no",
                    "",
                ),
                row(4, "coil.elmt", "ew.fn.terminal", ""),
            ],
            starter(),
        )
        .expect("a map");
        let b = map
            .binding("embed://import/a/01_coils/coil.elmt", None)
            .expect("bound");
        assert_eq!(
            (b.kind, b.cps.clone(), b.line),
            (BindKind::Coil, Some(vec![1, 0]), 2)
        );
        assert_eq!(
            map.binding("embed://import/b/coil.elmt", None).map(|b| b.line),
            Some(4)
        );
        let u = map.binding("x.elmt", Some("6f9619ff-8b86-d011-b42d-00c04fc964ff"));
        assert_eq!(
            u.map(|b| (b.kind, b.tag.clone())),
            Some((BindKind::Contact, TextRef::Label))
        );
        assert!(map.binding("embed://import/a/coil2.elmt", None).is_none());
    }

    /// A wrong row is refused with its line, its column and what is wrong, as data the program words.
    #[test]
    fn a_wrong_row_is_refused_at_its_place() {
        let refused = |r: MapRow| {
            let e = SymbolMap::new(vec![r], starter()).expect_err("refused");
            (e.line, e.column, e.why)
        };
        assert_eq!(
            refused(row(2, "", "ew.fn.coil", "")),
            (2, "element", MapWhy::NoElement)
        );
        assert_eq!(
            refused(row(2, "a.elmt", "ew.fn.nowhere", "")),
            (
                2,
                "function",
                MapWhy::UnknownFunction {
                    key: "ew.fn.nowhere".into()
                }
            )
        );
        assert_eq!(
            refused(row(2, "a.elmt", "ew.fn.lamp", "")),
            (
                2,
                "function",
                MapWhy::NotBound {
                    key: "ew.fn.lamp".into()
                }
            )
        );
        assert!(matches!(
            refused(row(2, "a.elmt", "ew.fn.coil", "A1 X9")),
            (2, "cps", MapWhy::NoCp { cp, has, .. }) if cp == "X9" && has.contains(&"A1".to_owned())
        ));
        assert_eq!(
            refused(row(2, "a.elmt", "ew.fn.coil", "A1 A1")),
            (2, "cps", MapWhy::CpTwice { cp: "A1".into() })
        );
        let mut r = row(5, "a.elmt", "ew.fn.coil", "");
        r.number = "user".into();
        assert_eq!(
            refused(r),
            (5, "number", MapWhy::NotTaken { kind: BindKind::Coil })
        );
        let mut r = row(6, "a.elmt", "ew.fn.coil", "");
        r.tag = "a b".into();
        assert_eq!(refused(r), (6, "tag", MapWhy::NoText { cell: "a b".into() }));
        let twice = SymbolMap::new(
            vec![
                row(2, "a.elmt", "ew.fn.coil", ""),
                row(3, "a.elmt", "ew.fn.coil", ""),
            ],
            starter(),
        )
        .expect_err("refused");
        assert_eq!(
            twice.why,
            MapWhy::MappedAlready {
                element: "a.elmt".into(),
                earlier: 2
            }
        );
    }
}
