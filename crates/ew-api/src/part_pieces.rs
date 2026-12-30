// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! On the schematic, as tables of the sheet (doc 07 §5.4): a part drawn with symbols is drawn as its **pieces** (a
//! coil, a main contact), each what it is (a starter function) with its pins, and a terminal as its **levels**, each
//! with its left and right clamp. The tables make the part's pins (the Connections table follows them) and, on Save,
//! its function template: a piece's row is a template entry of its starter function, a terminal's levels one entry of
//! the starter terminal with every pin, each pin at its level. What a part is drawn with is read by placing it
//! (`Feature::Placing`); a piece is drawn by the symbol it names (`TemplateFn.symbol`, his own or another of its
//! function), else by the first symbol of its function, the starter's.

use crate::part_pneumatic::fluid_ports;
use ew_l10n::Text;
use ew_mltext::Ident;
use ew_schema::{Part, PartKind, TemplateFn};

use crate::Session;
use crate::part_box::PinRow;
use crate::part_editor::{PartDraftError, PartSheet, message};

/// A piece of a part drawn with symbols: what it is, as a starter function's key (`ew.fn.coil`), its pins' names one
/// per pin of the piece (`A1`, `A2`), and the symbol it is drawn with.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PieceRow {
    /// The starter function's key; empty until chosen.
    pub what: String,
    /// The pins' names, one per pin in the symbol's order ([`piece_pins`]), empty where not named yet; more than the
    /// function has where a text named more (a main contact of three poles typed as one piece).
    pub pins: Vec<String>,
    /// The symbol that draws it, by its library address (`library:<library>:<item>`); empty: the first symbol of what
    /// it is, the starter's.
    pub symbol: String,
}

impl PieceRow {
    /// The pins it names, in its order, the empty cells left out.
    pub fn named(&self) -> impl Iterator<Item = &str> {
        self.pins.iter().map(|n| n.trim()).filter(|n| !n.is_empty())
    }

    /// The pins it names as one text (`A1, A2`), as a list or a picture shows them.
    pub fn pins_text(&self) -> String {
        self.named().collect::<Vec<_>>().join(", ")
    }
}

/// One pin of a piece as the function draws it (doc 07 §5.4, Pins): the standard's number, greyed in its empty cell, and
/// the earlier pin of the piece it is joined to inside (the two pins of a contact), which the line between the cells
/// shows.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PinSlot {
    /// The standard's number (`13`, `A1`).
    pub standard: String,
    /// The index of the earlier slot of the piece it is joined to inside, if any.
    pub joined_with: Option<usize>,
}

/// The pins a piece of what `key` is (a starter function's key) has, in the symbol's order: the function's connection
/// points by their designations, each joined to the earlier one an internal link of the function joins it to (a
/// contact's two pins, a pole's; a changeover's common pin first, joined to both). Empty for an unknown key.
pub fn piece_pins(key: &str) -> Vec<PinSlot> {
    let Some(def) = crate::output::starter_fndef_by_key(key) else {
        return Vec::new();
    };
    let idx: Vec<u16> = def.item.cps.iter().map(|c| c.idx).collect();
    def.item
        .cps
        .iter()
        .enumerate()
        .map(|(k, c)| PinSlot {
            standard: c.designation.as_str().to_owned(),
            joined_with: def.item.internal.iter().find_map(|l| {
                let other = if l.a == c.idx {
                    l.b
                } else if l.b == c.idx {
                    l.a
                } else {
                    return None;
                };
                idx.iter().position(|i| *i == other).filter(|j| *j < k)
            }),
        })
        .collect()
}

/// What a group of Connection points' rows belongs to ([`PartSheet::connection_groups`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ConnOf {
    /// A piece, by what it is (a starter function's key).
    Piece(String),
    /// A terminal's level, from 1.
    Level(usize),
    /// One pin of a box, or a pin no piece names.
    Pin,
    /// A PLC card's channels' pins.
    Channels,
    /// A PLC card's supply pins.
    Supply,
}

/// A group of Connection points' rows: what it belongs to, its pins as its head shows them (joined by an en dash where
/// the piece joins them inside: `1/L1 – 2/T1`), and its rows of the pins' table.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ConnGroup {
    /// What it belongs to.
    pub of: ConnOf,
    /// Its pins as its head shows them.
    pub pins: String,
    /// Its rows of the table `cp_pattern`, from 0.
    pub rows: Vec<usize>,
    /// The name each of its rows reads, as the head names its pin.
    pub names: Vec<String>,
}

/// A terminal's level: the names of its left and its right clamp's pins, the program's (doc 08 §6.3: they print
/// nowhere; a person reads a level's clamps by their letters, [`LevelRow::clamps`]).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct LevelRow {
    /// The left clamp's pin.
    pub left: String,
    /// The right clamp's pin.
    pub right: String,
}

impl LevelRow {
    /// Each pin of the level with its clamp's letter, side 1's first, as the saved part names them (`next_clamp`): a
    /// on side 1, b on side 2, a twin's further clamp the next free letter; `true` on side 2.
    pub fn clamps(&self) -> Vec<(&str, char, bool)> {
        let mut used = Vec::new();
        let mut out = Vec::new();
        for (side, pins) in [
            (ew_schema::Side::Side1, &self.left),
            (ew_schema::Side::Side2, &self.right),
        ] {
            for n in split(pins) {
                if let ew_schema::ClampKey::Clamp(letter) = next_clamp(&side, &used) {
                    used.push(letter);
                    out.push((n, letter, side == ew_schema::Side::Side2));
                }
            }
        }
        out
    }

    /// The letters of one side's clamps, joined by commas (`a`; a twin's side 2 `b, c`).
    pub fn letters(&self, side2: bool) -> String {
        let letters: Vec<String> = (self.clamps().into_iter())
            .filter(|(_, _, s)| *s == side2)
            .map(|(_, l, _)| l.to_string())
            .collect();
        letters.join(", ")
    }
}

/// What a piece can be: a starter function by its key, in words, with what a search for a piece reads beside them.
#[derive(Clone, Debug)]
pub struct PieceKind {
    /// The starter function's key.
    pub key: &'static str,
    /// Its words without pins (`Check valve`, `Coil`).
    pub words: Text,
    /// Its function's category, its first level (`Relay`), as the part dialog's purposes name it.
    pub category: String,
    /// Its function's kind of contact as the file spells it (`no`), as the part dialog's purposes name it.
    pub contact_kind: String,
    /// The keywords of the starter symbols that draw it (`make`).
    pub keywords: Vec<String>,
}

/// What a main pole of a contactor or a switch is drawn as: a normally open contact, its pins telling it from an
/// auxiliary contact. The piece a search that finds nothing offers (doc 07 §5.4).
pub const MAIN_POLE: &str = ew_schema::starter::FN_CONTACT_NO;

/// The most levels a terminal is made with here.
pub const MOST_LEVELS: usize = 3;

/// Cached result of [`piece_kinds_ref`].
static PIECE_KINDS: std::sync::OnceLock<Vec<PieceKind>> = std::sync::OnceLock::new();
/// Cached result of [`symbol_kinds_ref`].
static SYMBOL_KINDS: std::sync::OnceLock<Vec<PieceKind>> = std::sync::OnceLock::new();

/// Borrowed cached slice of [`piece_kinds`], built once on first call.
pub fn piece_kinds_ref() -> &'static [PieceKind] {
    PIECE_KINDS.get_or_init(|| {
        crate::output::starter_piece_fndefs()
            .filter_map(kind_of)
            .collect()
    })
}

/// Borrowed cached slice of [`symbol_kinds`], built once on first call.
pub fn symbol_kinds_ref() -> &'static [PieceKind] {
    SYMBOL_KINDS.get_or_init(|| {
        crate::output::starter_pinned_fndefs()
            .filter_map(kind_of)
            .collect()
    })
}

/// What a piece of a part can be: every starter function a piece is drawn with, in the starter's order, each by what a
/// person calls it: the name of the starter symbol that draws the function, in each language ("Check valve",
/// "Terugslagklep"), else the word its function has without pins ("Coil"). A word in the table never carries another
/// piece's pins. Where the starter draws two pieces with one function (a main and an auxiliary contact), that
/// function's one word: their pins tell them apart.
pub fn piece_kinds() -> Vec<PieceKind> {
    piece_kinds_ref().to_vec()
}

/// What a symbol can stand for (its What it is, doc 07 §5.6): every starter function with pins, the pieces' and also
/// the power supply, the terminals, the bus ports and the other functions that are not pieces, in the words of
/// [`piece_kinds`].
pub fn symbol_kinds() -> Vec<PieceKind> {
    symbol_kinds_ref().to_vec()
}

/// Starter function `c` of key `key` in a person's words ([`piece_kinds`]).
fn kind_of((key, c): (&'static str, &'static ew_schema::LibCopy<ew_schema::FnDef>)) -> Option<PieceKind> {
    use ew_l10n::TextArg;
    let kind = |words: Text| PieceKind {
        key,
        words,
        category: c.item.category.0.as_str().to_owned(),
        contact_kind: serde_json::to_value(&c.item.contact_kind)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default(),
        keywords: crate::output::starter_function_keywords(c.id),
    };
    if let Some(name) = crate::output::starter_function_name(c.id) {
        return Some(kind(symbol_words(&name)));
    }
    let cps: Vec<String> = c
        .item
        .cps
        .iter()
        .map(|cp| cp.designation.as_str().to_owned())
        .collect();
    let words = crate::output::navigators::kind_text(&c.item, &cps)?;
    // The function's words end in its own pins (`Coil A1-A2`); the piece's pins are the row's.
    let pins = cps.join("-");
    let words = match words.args() {
        [TextArg::Ml(m)] => Text::bare(TextArg::Ml(ew_mltext::MlText::from_langs(
            m.languages()
                .filter_map(|l| {
                    m.get(l)
                        .map(|t| (l.clone(), t.trim_end_matches(pins.as_str()).trim_end().to_owned()))
                })
                .collect::<Vec<_>>(),
        ))),
        _ => words,
    };
    Some(kind(words))
}

/// What changes in the pieces of a part that was `held` and becomes `new`, as one line ("What it is: … → …"); `None`
/// where they are the same ([`drawn_as`]).
pub(crate) fn redrawn(session: Option<&Session>, held: &Part, new: &Part) -> Option<Text> {
    let drawn = |p: &Part| {
        let template = serde_json::to_value(&p.function_template).ok();
        drawn_as(session, template.as_ref()).unwrap_or_else(|| text!("library-diff-value-none"))
    };
    let (was, is) = (drawn(held), drawn(new));
    let what = ew_derive::part_fields::field("function_template[].fndef")?.word;
    (was != is).then(|| text!("library-diff-field", ew_derive::part_fields::word(what), was, is))
}

/// The starter function that is item `item` in words, a mark's too, which has no pin; `None` for a function the starter
/// has not.
pub(crate) fn function_words(item: ew_ids::Uuid) -> Option<Text> {
    let key = crate::output::starter_fndef_key(item)?;
    if key == ew_schema::starter::FN_BLACKBOX {
        return Some(text!("kind-words-black-box"));
    }
    kind_of((key, crate::output::starter_fndef_by_key(key)?)).map(|k| k.words)
}

/// What a part with the template `template` (its JSON form) is drawn as, in words: each piece by what it is, a black box
/// as one, a piece with a symbol of its own choice with that symbol's name; `None` where it is drawn as nothing. The one
/// wording of a part's pieces where what changes in it is told; the pins are told apart from it.
pub fn drawn_as(session: Option<&Session>, template: Option<&serde_json::Value>) -> Option<Text> {
    let template: Vec<TemplateFn> = serde_json::from_value(template?.clone()).ok()?;
    let words = |t: &TemplateFn| -> Text {
        let what =
            function_words(t.fndef.item.as_uuid()).unwrap_or_else(|| text!("library-diff-piece-other"));
        let Some(symbol) = &t.symbol else {
            return what;
        };
        match session.and_then(|s| s.libraries().resolve(symbol).ok()) {
            Some(ew_schema::LibDocument::Symbol(s)) => {
                text!("library-diff-piece-symbol", what, symbol_words(&s.item.name))
            }
            _ => text!("library-diff-piece-own-symbol", what),
        }
    };
    let pieces: Vec<ew_l10n::TextArg> = template.iter().map(|t| words(t).into()).collect();
    let between = || Text::bare("; ");
    (!pieces.is_empty()).then(|| Text::bare(ew_l10n::List::new(pieces, between(), between())))
}

/// A symbol by its name as Parts shows it ("Miniature circuit breaker, 1 pole"), in each of the window's languages as
/// the name reads in it (its base language where the name has no string of the region's), else as it is written: the
/// one form a person reads a symbol by, never its file's key.
pub(crate) fn symbol_words(name: &ew_mltext::MlText) -> Text {
    let named: Vec<(ew_mltext::LangTag, String)> = (crate::catalogue().tags().into_iter())
        .filter_map(|tag| {
            let lang: ew_mltext::LangTag = tag.parse().ok()?;
            let base: ew_mltext::LangTag = tag.split('-').next()?.parse().ok()?;
            let text = name.text_for(&lang).or_else(|| name.text_for(&base))?.to_owned();
            Some((lang, text))
        })
        .collect();
    if named.is_empty() {
        return Text::bare(name.neutral_or_first().unwrap_or_default().to_owned());
    }
    Text::bare(ew_l10n::TextArg::Ml(ew_mltext::MlText::from_langs(named)))
}

impl PartSheet {
    /// The main function of the part as the sheet last read it: its category as Listed under takes it (`a/b/c`), and its
    /// words, the name of the starter symbol that draws it ("Cylinder, double-acting"); `None` for a part without a
    /// function and for a function the starter has not.
    pub fn main_function(&self) -> Option<(String, Text)> {
        let template = &self.read.function_template;
        let entry = template.iter().find(|t| t.main).or(template.first())?;
        let def = ew_ids::v5::lib_copy_id(entry.fndef.library.as_uuid(), entry.fndef.item.as_uuid());
        let key = crate::output::starter_fndef_key(entry.fndef.item.as_uuid())?;
        let (a, b, c) = &crate::output::starter_fndef_by_key(key)?.item.category;
        let name = crate::output::starter_function_name(def).filter(|n| !n.is_empty())?;
        Some((format!("{a}/{b}/{c}"), symbol_words(&name)))
    }
}

/// The library address of library copy `c` (`library:<library>:<item>`), as a piece names its symbol.
pub fn library_address<T>(c: &ew_schema::LibCopy<T>) -> String {
    format!("library:{}:{}", c.library_id.as_uuid(), c.item_id.as_uuid())
}

/// Whether a piece of what `key` is (a starter function's key) is one the card of pneumatic kind `kind` is for (doc
/// 07 §5.14 rule 2): its function's category is one the card names ([`PneuKind::categories`]), which What it is lists
/// first.
pub fn piece_is_for(key: &str, kind: ew_derive::part_fields::PneuKind) -> bool {
    crate::output::starter_fndef_by_key(key)
        .is_some_and(|d| kind.is_for(d.item.category.0.as_str(), d.item.category.1.as_str()))
}

/// Where What it is lists the function `key` for the wires `waiting` of a sensor (doc 07 §5.14.5 rule 1), the least
/// first: the function with the most points named as the wires, then a sensor's or a switch's by its category, then a
/// contact, then every other (a coil, a motor).
pub fn wires_piece_order(key: &str, waiting: &[String]) -> (std::cmp::Reverse<usize>, u8) {
    let Some(def) = crate::output::starter_fndef_by_key(key) else {
        return (std::cmp::Reverse(0), u8::MAX);
    };
    let named = (def.item.cps.iter())
        .filter(|c| waiting.iter().any(|w| w == c.designation.as_str()))
        .count();
    let kind = match (def.item.category.0.as_str(), def.item.category.1.as_str()) {
        (c, _) if c.starts_with("Sensing") => 0,
        (_, "Contact") => 1,
        _ => 2,
    };
    (std::cmp::Reverse(named), kind)
}

/// Whether part `part` has a piece with electrical pins ([`has_electrical_pins`]).
pub(crate) fn has_electrical_piece(part: &ew_schema::Part) -> bool {
    (part.function_template.iter())
        .filter_map(|t| crate::output::starter_fndef_key(t.fndef.item.as_uuid()))
        .any(has_electrical_pins)
}

/// Whether the starter function of key `key` has electrical pins: a point of the electrical discipline a wire is drawn
/// to, as a sensor's electrical piece has (doc 07 §5.14.5 rule 1); a mark, a piece of ports alone or a coil inside its
/// valve has none.
pub fn has_electrical_pins(key: &str) -> bool {
    crate::output::starter_fndef_by_key(key).is_some_and(|d| {
        (d.item.cps.iter()).any(|c| c.physical && c.discipline == ew_schema::Discipline::Electrical)
    })
}

/// The solenoids the valve function of starter key `key` names ([`ew_derive::part_fields::solenoids_of`]); none for a
/// function of no valve.
fn solenoids_of_key(key: &str) -> Vec<String> {
    crate::output::starter_fndef_by_key(key)
        .map(|d| ew_derive::part_fields::solenoids_of(&d.item))
        .unwrap_or_default()
}

/// Whether starter key `key` is a valve function.
fn is_valve(key: &str) -> bool {
    crate::output::starter_fndef_by_key(key)
        .is_some_and(|d| d.item.contact_kind == ew_schema::ContactKind::Valve)
}

/// Whether starter key `key` is a valve's coil piece: its own coil or the solenoid inside it (doc 07 §5.14 rule 4).
pub(crate) fn is_coil(key: &str) -> bool {
    [
        ew_schema::starter::FN_VALVE_COIL,
        ew_schema::starter::FN_VALVE_SOLENOID,
    ]
    .contains(&key)
}

/// The names of `p`'s pins with the indexes `cps`, in their order.
fn names(p: &Part, cps: &[u16]) -> Vec<String> {
    cps.iter()
        .filter_map(|i| p.cp_pattern.iter().find(|c| c.idx == *i))
        .map(|c| c.designation.as_str().to_owned())
        .collect()
}

/// The pieces part `p` is drawn as: each entry of its template but a box's, by its function's key.
pub(crate) fn pieces_of(p: &Part) -> Vec<PieceRow> {
    piece_entries(p).into_iter().map(|(row, _)| row).collect()
}

/// The pieces of part `p`, each with the index of the template entry it is.
fn piece_entries(p: &Part) -> Vec<(PieceRow, usize)> {
    p.function_template
        .iter()
        .enumerate()
        .filter_map(|(k, t)| {
            let key = t.fndef.extra.get("key").and_then(|v| v.as_str())?;
            (key != ew_schema::starter::FN_BLACKBOX).then(|| {
                let row = PieceRow {
                    what: key.to_owned(),
                    pins: names(p, &t.cps),
                    symbol: t
                        .symbol
                        .as_ref()
                        .map(|s| format!("library:{}:{}", s.library.as_uuid(), s.item.as_uuid()))
                        .unwrap_or_default(),
                };
                (row, k)
            })
        })
        .collect()
}

/// The levels of terminal `p`: its wire clamps by their level (a pin without one at the first), each level's pins of
/// side 1 on its left and of side 2 on its right, every one of them (a twin's two right clamps); a pin without a side
/// stands left where the level has none there yet, else right. A rail foot and a bridge shaft are no wire clamp of a
/// level and are not listed.
pub(crate) fn levels_of(p: &Part) -> Vec<LevelRow> {
    if p.kind != PartKind::Terminal {
        return Vec::new();
    }
    let mut by_level: std::collections::BTreeMap<u8, (Vec<String>, Vec<String>)> =
        std::collections::BTreeMap::new();
    for c in p.cp_pattern.iter() {
        if matches!(
            c.clamp,
            Some(ew_schema::ClampKey::RailFoot | ew_schema::ClampKey::Shaft(_))
        ) {
            continue;
        }
        let (left, right) = by_level.entry(c.level.unwrap_or(1)).or_default();
        let name = c.designation.as_str().to_owned();
        match c.side {
            Some(ew_schema::Side::Side1) => left.push(name),
            Some(ew_schema::Side::Side2) => right.push(name),
            _ if left.is_empty() => left.push(name),
            _ => right.push(name),
        }
    }
    by_level
        .into_values()
        .map(|(left, right)| LevelRow {
            left: left.join(", "),
            right: right.join(", "),
        })
        .collect()
}

/// The clamp a pin of side `side` takes at a level whose pins hold the clamps `used`: `a` on side 1 and `b` on side 2
/// where free, else the next letter no pin of the level holds (a twin's second right clamp `c`).
fn next_clamp(side: &ew_schema::Side, used: &[char]) -> ew_schema::ClampKey {
    let first = if *side == ew_schema::Side::Side1 { 'a' } else { 'b' };
    let letter = std::iter::once(first)
        .chain('a'..='z')
        .find(|l| !used.contains(l))
        .unwrap_or(first);
    ew_schema::ClampKey::Clamp(letter)
}

/// The cells of a piece whose points are `slots` for the pins that wait, `pins` (doc 07 §5.14.5 rule 2): each pin on the
/// point of its name (each point taken once); where no pin has one, the pins in their order; never more than the piece
/// has points. A pin in no cell waits on.
fn waiting_cells(pins: &[String], slots: &[String]) -> Vec<String> {
    let mut cells = vec![String::new(); slots.len()];
    let by_name = pins.iter().any(|p| slots.contains(p));
    for (n, p) in pins.iter().enumerate() {
        let k = if by_name {
            (0..slots.len()).find(|&k| cells[k].is_empty() && slots[k] == *p)
        } else {
            (n < slots.len()).then_some(n)
        };
        if let Some(k) = k {
            p.clone_into(&mut cells[k]);
        }
    }
    cells
}

/// The names a pins' text gives (`A1, A2`): each trimmed, the empty ones left out.
fn split(text: &str) -> impl Iterator<Item = &str> {
    text.split([',', ' ']).map(str::trim).filter(|n| !n.is_empty())
}

impl PartSheet {
    /// Whether On the schematic asks for the part's pieces: a device drawn with symbols (its start, or the pieces it
    /// has), its pins not given by its channels or its ports.
    pub fn drawn_as_pieces(&self) -> bool {
        use crate::part_box::PinsFrom;
        self.text("kind") == "device"
            && !matches!(self.pins_from(), Some(PinsFrom::Channels))
            && self.start.map_or(!self.pieces.is_empty(), |s| s.pieces)
    }

    /// Whether On the schematic asks for a terminal's levels.
    pub fn drawn_as_levels(&self) -> bool {
        self.text("kind") == "terminal"
    }

    /// The pins the pieces or the levels name, in their order, each once.
    fn named_pins(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut take = |n: &str| {
            if !out.iter().any(|o| o == n) {
                out.push(n.to_owned());
            }
        };
        if self.drawn_as_levels() {
            for l in &self.levels {
                for n in split(&l.left).chain(split(&l.right)) {
                    take(n);
                }
            }
        } else {
            for p in &self.pieces {
                for n in p.named() {
                    take(n);
                }
            }
        }
        out
    }

    /// The pins that wait for a piece (doc 07 §5.14.5): those of the part as it opened that no piece of it had
    /// ([`TemplateFn::pins`]: an imported sensor's wires beside its mark), which no row names yet, in their order.
    pub fn waiting_pins(&self) -> Vec<String> {
        let had = |idx: u16| {
            self.original.function_template.iter().any(|t| {
                let key = t.fndef.extra.get("key").and_then(|v| v.as_str()).unwrap_or("");
                let def = crate::output::starter_fndef_by_key(key).map(|d| &d.item);
                t.pins(def).has(idx)
            })
        };
        if !self.drawn_as_pieces() {
            return Vec::new();
        }
        let named = self.named_pins();
        (self.original.cp_pattern.iter())
            .filter(|c| !had(c.idx))
            .map(|c| c.designation.as_str())
            .filter(|n| !named.iter().any(|m| m == n) && self.pins.iter().any(|p| p.name == *n))
            .map(str::to_owned)
            .collect()
    }

    /// Whether the card offers Its electrical piece: choose… (doc 07 §5.14.5 rule 1): pins wait for a piece and no row
    /// is yet being chosen ([`PartSheet::piece_takes_wires`]).
    pub fn asks_electrical_piece(&self) -> bool {
        !self.waiting_pins().is_empty() && !self.pieces.iter().any(|p| p.what.is_empty())
    }

    /// Whether the part has an electrical piece already, so that a pin that waits is not its wires' but one of no piece.
    pub fn has_electrical_piece(&self) -> bool {
        self.pieces.iter().any(|p| has_electrical_pins(&p.what))
    }

    /// Whether piece `i` (from 0) is the one chosen for the waiting pins: a row with nothing chosen while pins wait. Its
    /// What it is offers the functions with electrical pins alone ([`has_electrical_pins`]).
    pub fn piece_takes_wires(&self, i: usize) -> bool {
        self.pieces.get(i).is_some_and(|p| p.what.is_empty()) && !self.waiting_pins().is_empty()
    }

    /// The pins follow the pieces or the levels: a pin a row names is kept with its index and what it says, a new
    /// name is a new pin, a pin no row names any more goes, a pin that waits for a piece stays
    /// ([`PartSheet::waiting_pins`]); the Connections table follows the pins, a new level's clamps with the values the
    /// other levels' agree on ([`PartSheet::take_from_like`]).
    fn pins_from_rows(&mut self) {
        let named = self.named_pins();
        let waiting = self.waiting_pins();
        // A new pin takes no index the part had: a row removed and another added is not a pin renamed, which the
        // devices' contacts would follow.
        let had = self.original.cp_pattern.iter().map(|c| c.idx);
        let mut next = (self.pins.iter().map(|p| p.idx))
            .chain(had)
            .map(|idx| idx.saturating_add(1))
            .max()
            .unwrap_or(0);
        // A new name takes the place of a pin no row names any more: a pin renamed in its cell keeps its index, so a
        // device's wires stay on it.
        let mut gone: std::collections::VecDeque<PinRow> = self
            .pins
            .iter()
            .filter(|p| !named.contains(&p.name) && !waiting.contains(&p.name))
            .cloned()
            .collect();
        let mut renamed: Vec<(String, String)> = Vec::new();
        let pins = named
            .into_iter()
            .map(|name| match self.pins.iter().find(|p| p.name == name) {
                Some(p) => p.clone(),
                None => match gone.pop_front() {
                    Some(p) => {
                        renamed.push((p.name.clone(), name.clone()));
                        PinRow { name, ..p }
                    }
                    None => {
                        let idx = next;
                        next = next.saturating_add(1);
                        PinRow {
                            idx,
                            name,
                            role: String::new(),
                            gives: String::new(),
                        }
                    }
                },
            })
            .chain(self.pins.iter().filter(|p| waiting.contains(&p.name)).cloned())
            .collect();
        self.pins = pins;
        // A pin renamed takes its row of Connections with it, as one renamed in the pins' list does
        // ([`PartSheet::set_pin`]): a row of a part never saved knows its pin by its name alone.
        if let Some(t) = self.tables.iter_mut().find(|t| t.key.is_some()) {
            for (old, new) in &renamed {
                for k in t.keys.iter_mut().filter(|k| *k == old) {
                    new.clone_into(k);
                }
            }
        }
        let new = self.pins_to_table();
        self.take_from_like(&new);
    }

    /// The rows of Connection points by what they belong to (doc 07 §5.4), in On the schematic's order: per piece its
    /// pins, per level of a terminal its clamps, per pin of a box that pin, a PLC card's channels' pins and its supply
    /// pins; a pin no group names stands alone after them. The rows are the pieces', not the values': nothing typed
    /// into a cell moves a pin to another group.
    pub fn connection_groups(&self) -> Vec<ConnGroup> {
        use crate::part_box::PinsFrom;
        let Some(table) = self.table("cp_pattern") else {
            return Vec::new();
        };
        let row_of = |name: &str| table.keys.iter().position(|k| k == name);
        let mut out: Vec<ConnGroup> = Vec::new();
        // Each pin's name as the row shows it (a level's pins by their clamp's letter, doc 08 §6.3) and whether it is
        // joined to the one before.
        let mut group = |of: ConnOf, names: Vec<(&str, String, bool)>| {
            let (rows, read): (Vec<usize>, Vec<String>) = (names.iter())
                .filter_map(|(n, shown, _)| Some((row_of(n)?, shown.clone())))
                .unzip();
            if rows.is_empty() {
                return;
            }
            let mut pins = String::new();
            for (k, (_, shown, joined)) in names.iter().enumerate() {
                if k > 0 {
                    pins.push_str(if *joined { " \u{2013} " } else { ", " });
                }
                pins.push_str(shown);
            }
            out.push(ConnGroup {
                of,
                pins,
                rows,
                names: read,
            });
        };
        fn named(n: &str, joined: bool) -> (&str, String, bool) {
            (n, n.to_owned(), joined)
        }
        // A port is no clamp (doc 07 §5.14.2): its pin stands in no row of Connection points; the table Ports holds it.
        let mut ports: Vec<&str> = Vec::new();
        if self.drawn_as_levels() {
            // A level's clamps are named by their letters; the pins' own names show nowhere.
            for (i, l) in self.levels.iter().enumerate() {
                let names = (l.clamps().into_iter())
                    .map(|(n, letter, side2)| (n, letter.to_string(), side2))
                    .collect();
                group(ConnOf::Level(i + 1), names);
            }
        } else if self.drawn_as_pieces() {
            for p in &self.pieces {
                let slots = piece_pins(&p.what);
                let port = |k: usize| {
                    (crate::output::starter_fndef_by_key(&p.what))
                        .and_then(|d| d.item.cps.as_slice().get(k))
                        .is_some_and(|c| ew_derive::part_fields::is_fluid(&c.discipline))
                };
                ports.extend(
                    (p.pins.iter().enumerate())
                        .filter(|(k, _)| port(*k))
                        .map(|(_, n)| n.trim()),
                );
                let names = p
                    .pins
                    .iter()
                    .enumerate()
                    .filter(|(k, n)| !n.trim().is_empty() && !port(*k))
                    .map(|(k, n)| named(n.trim(), slots.get(k).is_some_and(|s| s.joined_with.is_some())))
                    .collect();
                group(ConnOf::Piece(p.what.clone()), names);
            }
        } else if self.pins_from() == Some(PinsFrom::Channels) {
            // A pin of the channels or the supply of the form; any other a person gave stands alone, as a box's does.
            let supply = self.plc.supply_pins();
            let channel_pins: Vec<String> = (self.plc.pins().unwrap_or_default().into_iter())
                .map(|(_, pin)| pin)
                .collect();
            let power: Vec<&String> = table
                .keys
                .iter()
                .filter(|k| supply.contains(&k.as_str()))
                .collect();
            let channels: Vec<&String> = table.keys.iter().filter(|k| channel_pins.contains(*k)).collect();
            group(
                ConnOf::Channels,
                channels.iter().map(|k| named(k, false)).collect(),
            );
            group(ConnOf::Supply, power.iter().map(|k| named(k, false)).collect());
        }
        let taken: Vec<usize> = out.iter().flat_map(|g| g.rows.clone()).collect();
        for (i, k) in table.keys.iter().enumerate() {
            if !taken.contains(&i) && !ports.contains(&k.as_str()) {
                out.push(ConnGroup {
                    of: ConnOf::Pin,
                    pins: k.clone(),
                    rows: vec![i],
                    names: vec![k.clone()],
                });
            }
        }
        out
    }

    /// Adds an empty piece.
    pub fn add_piece(&mut self) {
        self.pieces.push(PieceRow::default());
    }

    /// Removes piece `i` (0-based) and the pins only it named; whether it had one.
    pub fn remove_piece(&mut self, i: usize) -> bool {
        if i >= self.pieces.len() {
            return false;
        }
        self.pieces.remove(i);
        self.pins_from_rows();
        self.ports_follow();
        true
    }

    /// A valve's coil pieces follow the valve function piece `i` was given (doc 07 §5.14 rule 4), whose function before
    /// named the solenoids `before`: one coil piece per solenoid of the new function after the valve piece, those it
    /// has kept in their order, one too many removed from the end (a named one said on the table's line, its pins with
    /// it), one lacking added of the kind the others are (the solenoid inside a valve for a terminal, else a valve's
    /// own coil). A valve worked by a lever or a pilot keeps no coil piece.
    fn coils_follow(&mut self, i: usize, before: &[String]) {
        let Some(valve) = self.pieces.get(i).map(|p| p.what.clone()) else {
            return;
        };
        let solenoids = solenoids_of_key(&valve);
        let coils = |pieces: &[PieceRow]| -> Vec<usize> {
            (0..pieces.len()).filter(|k| is_coil(&pieces[*k].what)).collect()
        };
        let held = coils(&self.pieces);
        let kind = match held.first() {
            Some(k) if self.pieces[*k].what == ew_schema::starter::FN_VALVE_SOLENOID => {
                ew_schema::starter::FN_VALVE_SOLENOID
            }
            _ => ew_schema::starter::FN_VALVE_COIL,
        };
        for (n, k) in held.iter().enumerate().skip(solenoids.len()).rev() {
            let gone = self.pieces.remove(*k);
            if gone.named().next().is_some() {
                let solenoid = before.get(n).cloned().unwrap_or_else(|| (n + 1).to_string());
                self.coils_gone
                    .push((solenoid, gone.named().map(str::to_owned).collect()));
            }
        }
        let mut at = coils(&self.pieces)
            .last()
            .copied()
            .or_else(|| self.pieces.iter().position(|p| p.what == valve))
            .unwrap_or(i);
        for _ in held.len()..solenoids.len() {
            at = (at + 1).min(self.pieces.len());
            let row = PieceRow {
                what: kind.to_owned(),
                ..PieceRow::default()
            };
            self.pieces.insert(at, row);
        }
        self.coils_gone.retain(|(s, _)| !solenoids.contains(s));
    }

    /// The names piece `i`'s empty pin cells wait with, greyed (doc 07 §5.4, §5.14 rule 4): its function's pins, a
    /// valve's second coil's B1 and B2 (as the starter valves name them), a solenoid inside a valve its solenoid (14,
    /// 12).
    pub fn piece_standards(&self, i: usize) -> Vec<String> {
        let Some(row) = self.pieces.get(i) else {
            return Vec::new();
        };
        let standards = piece_pins(&row.what).into_iter().map(|s| s.standard);
        let nth = (0..i).filter(|k| is_coil(&self.pieces[*k].what)).count();
        if !is_coil(&row.what) || nth == 0 && row.what == ew_schema::starter::FN_VALVE_COIL {
            return standards.collect();
        }
        if row.what == ew_schema::starter::FN_VALVE_SOLENOID {
            let named = (self.pieces.iter())
                .find(|p| is_valve(&p.what))
                .map(|p| solenoids_of_key(&p.what))
                .and_then(|s| s.get(nth).cloned());
            return standards.map(|s| named.clone().unwrap_or(s)).collect();
        }
        let letter = char::from(b'A' + u8::try_from(nth).unwrap_or(25).min(25));
        standards
            .map(|s| match s.strip_prefix('A') {
                Some(rest) => format!("{letter}{rest}"),
                None => s,
            })
            .collect()
    }

    /// A terminal of `n` levels (1 to [`MOST_LEVELS`]): a new level's clamps take the numbers after the highest the
    /// other levels have ([`ew_schema::next_terminal_number`]).
    fn set_levels(&mut self, n: usize) {
        self.levels.truncate(n);
        while self.levels.len() < n {
            let mut taken = self.named_pins();
            let left = ew_schema::next_terminal_number(taken.iter().map(String::as_str));
            taken.push(left.clone());
            let right = ew_schema::next_terminal_number(taken.iter().map(String::as_str));
            self.levels.push(LevelRow { left, right });
        }
        self.pins_from_rows();
    }
}

impl Session {
    /// The symbols a piece of what `key` is (a starter function's key) can be drawn with (doc 07 §5.6): first the
    /// starter's, which the empty address means, then every symbol of another installed library that draws a piece of the
    /// same function ([`RepType::PIECE`](ew_schema::RepType::PIECE)), his own among them; each by its address and its name in language `lang` (`en`).
    pub fn piece_symbols(&self, key: &str, lang: &str) -> Vec<(String, String)> {
        use ew_schema::{Kind, LibDocument, RepType};
        let Some(def) = crate::output::starter_fndef_by_key(key) else {
            return Vec::new();
        };
        let tag: Option<ew_mltext::LangTag> = lang.parse().ok();
        let name = |s: &ew_schema::SymbolDef| {
            tag.as_ref()
                .and_then(|l| s.name.text_for(l))
                .or_else(|| s.name.neutral_or_first())
                .unwrap_or_default()
                .to_owned()
        };
        let mut out = vec![(
            String::new(),
            crate::output::starter_symbol_name(def.id, lang).unwrap_or_default(),
        )];
        let registry = self.libraries();
        for library in registry.libraries() {
            if library.id == ew_schema::starter::LIBRARY {
                continue;
            }
            for doc in registry.documents(library.id, Kind::Symbol) {
                let LibDocument::Symbol(s) = doc else { continue };
                let draws: ew_ids::Id<ew_schema::FnDef> =
                    ew_ids::v5::lib_copy_id(s.item.fndef.library.as_uuid(), s.item.fndef.item.as_uuid());
                if RepType::PIECE.contains(&s.item.rep_type) && draws == def.id {
                    out.push((library_address(&s), name(&s.item)));
                }
            }
        }
        out
    }

    /// A field of the pieces or the levels typed into the sheet: `pieces[i].what` (a starter function's key),
    /// `pieces[i].pins[k]` (one pin's cell), `pieces[i].pins` (names joined by commas), `pieces[i].symbol` (an address of [`Session::piece_symbols`], empty
    /// for the starter's), `levels` (how many); a field below `levels[` is refused (a level's clamps are a and b, by
    /// their side). `None` for another field.
    pub(crate) fn set_piece_field(
        &self,
        draft: &mut PartSheet,
        field: &str,
        text: &str,
    ) -> Option<Result<(), PartDraftError>> {
        let t = text.trim();
        // A level's clamps are named by their side's letter (doc 08 §6.3): there is nothing to type, so a script that
        // types one is refused whole. Their pins keep the program's names, which nothing prints.
        if field.starts_with("levels[") {
            return Some(Err(PartDraftError::Refused(key!("error-part-level-clamp"))));
        }
        if !(draft.new || draft.own) && (field == "levels" || field.starts_with("pieces[")) {
            return Some(Err(PartDraftError::Refused(key!("error-part-field"))));
        }
        let bad = |why: crate::Text| PartDraftError::Field(crate::part_editor::said(field, why));
        let names_ok = |s: &str| -> Result<(), crate::Text> {
            split(s).try_for_each(|n| {
                Ident::from_input(n)
                    .map(|_| ())
                    .map_err(|e| crate::ident_error_text(&e))
            })
        };
        let result = if field == "levels" {
            match t.parse::<usize>() {
                Ok(n @ 1..=MOST_LEVELS) => {
                    draft.set_levels(n);
                    Ok(())
                }
                _ => Err(bad(text!(
                    "error-part-levels",
                    t.to_owned(),
                    MOST_LEVELS.to_string()
                ))),
            }
        } else {
            let rest = field.strip_prefix("pieces[")?;
            let (i, member) = rest.split_once("].")?;
            let i: usize = i.parse().ok()?;
            let symbols = (member == "symbol")
                .then(|| draft.pieces.get(i).map(|r| self.piece_symbols(&r.what, "en")))
                .flatten()
                .unwrap_or_default();
            let waiting = draft.waiting_pins();
            let row = draft.pieces.get_mut(i)?;
            // One pin's cell (`pins[1]`): a name with no space or comma, the cells before it kept, empty ones too.
            if let Some(k) = member.strip_prefix("pins[").and_then(|r| r.strip_suffix(']')) {
                let k: usize = k.parse().ok()?;
                let result = if t.contains([' ', ',']) {
                    Err(PartDraftError::Field(message(
                        field,
                        key!("error-part-pin-cell"),
                        &[t],
                    )))
                } else if let Err(why) = names_ok(t) {
                    Err(bad(why))
                } else {
                    let drawn = fluid_ports(row);
                    if row.pins.len() <= k {
                        row.pins.resize(k + 1, String::new());
                    }
                    t.clone_into(&mut row.pins[k]);
                    while row.pins.last().is_some_and(String::is_empty) {
                        row.pins.pop();
                    }
                    draft.ports_renamed(i, &drawn);
                    draft.pins_from_rows();
                    Ok(())
                };
                draft.messages.retain(|m| m.field != field);
                if let Err(PartDraftError::Field(m)) = &result {
                    draft.messages.push(m.clone());
                }
                return Some(result);
            }
            match member {
                "what" if t.is_empty() || piece_kinds_ref().iter().any(|k| k.key == t) => {
                    let before = solenoids_of_key(&row.what);
                    // Another kind of piece is drawn by a symbol of its own function, with its pins.
                    if row.what != t {
                        row.symbol.clear();
                        let slots = piece_pins(t).len();
                        if slots > 0 && row.pins.len() > slots {
                            row.pins.truncate(slots);
                        }
                    }
                    t.clone_into(&mut row.what);
                    // A piece chosen with no pin named takes the pins that wait (doc 07 §5.14.5 rule 2), as many as it
                    // has points; the others wait on.
                    let slots: Vec<String> = piece_pins(t).into_iter().map(|s| s.standard).collect();
                    if row.named().next().is_none() && !waiting.is_empty() && !slots.is_empty() {
                        row.pins = waiting_cells(&waiting, &slots);
                    }
                    if is_valve(t) {
                        draft.coils_follow(i, &before);
                    }
                    draft.pins_from_rows();
                    Ok(())
                }
                "what" => Err(bad(text!("error-part-piece-what", t.to_owned()))),
                "symbol" if symbols.iter().any(|(a, _)| a == t) => {
                    t.clone_into(&mut row.symbol);
                    Ok(())
                }
                "symbol" => Err(bad(text!("error-part-piece-symbol", t.to_owned()))),
                // The pins as one text, joined by commas (scripts, tutorials): one name per cell.
                "pins" => match names_ok(t) {
                    Ok(()) => {
                        let drawn = fluid_ports(row);
                        row.pins = split(text).map(str::to_owned).collect();
                        draft.ports_renamed(i, &drawn);
                        draft.pins_from_rows();
                        Ok(())
                    }
                    Err(why) => Err(bad(why)),
                },
                _ => return None,
            }
        };
        draft.messages.retain(|m| m.field != field);
        if let Err(PartDraftError::Field(m)) = &result {
            draft.messages.push(m.clone());
        }
        Some(result)
    }

    /// The reference a template entry names its symbol by: of the library symbol at `address`; `None` for the empty
    /// address (the starter's) or one no installed library holds.
    pub(crate) fn library_symbol_ref(&self, address: &str) -> Option<ew_schema::LibRef> {
        let (library, item) = address.strip_prefix("library:")?.split_once(':')?;
        let (library, item): (ew_ids::Uuid, ew_ids::Uuid) = (library.parse().ok()?, item.parse().ok()?);
        self.libraries()
            .documents(library, ew_schema::Kind::Symbol)
            .into_iter()
            .find_map(|d| match d {
                ew_schema::LibDocument::Symbol(s) if s.item_id.as_uuid() == item => {
                    Some(crate::part_new::copy_ref(&s, s.item.meta.key.as_ref()))
                }
                _ => None,
            })
    }

    /// The template the pieces or the levels make, on Save: a piece's row is an entry of its starter function with
    /// its pins (the first the main one), a terminal's levels one entry of the starter terminal with every pin, each
    /// pin at its level. A sheet whose rows are as opened leaves the template as it was.
    pub(crate) fn apply_pieces(&self, draft: &PartSheet, p: &mut Part) -> Result<(), PartDraftError> {
        // A piece with some of its pins named and not all is refused: its function would fall back silently. One the
        // part holds so (a file named fewer) is no mistake of this sheet.
        if draft.drawn_as_pieces() {
            let held = pieces_of(&draft.original);
            for (i, row) in draft.pieces.iter().enumerate() {
                let slots = piece_pins(&row.what).len();
                let named = row.named().count();
                if named > 0 && named < slots && !held.contains(row) {
                    return Err(PartDraftError::Field(message(
                        &format!("pieces[{i}].pins"),
                        key!("error-part-piece-half-named"),
                        &[&(i + 1).to_string(), &named.to_string(), &slots.to_string()],
                    )));
                }
            }
        }
        let idx_of = |p: &Part, name: &str| {
            p.cp_pattern
                .iter()
                .find(|c| c.designation.as_str() == name)
                .map(|c| c.idx)
        };
        // A part made from another (Make my own, New part like this) keeps the template the other holds while its levels
        // are as the other's: only a change of the levels makes the template anew.
        if draft.drawn_as_levels() && !draft.levels.is_empty() && draft.levels != levels_of(&draft.original) {
            let def = crate::output::starter_fndef_by_key(ew_schema::starter::FN_TERMINAL)
                .ok_or(PartDraftError::Refused(key!("error-part-field")))?;
            let mut cps = Vec::new();
            for (level, row) in draft.levels.iter().enumerate() {
                let left = split(&row.left).map(|n| (n, ew_schema::Side::Side1));
                let right = split(&row.right).map(|n| (n, ew_schema::Side::Side2));
                let names: Vec<(&str, ew_schema::Side)> = left.chain(right).collect();
                // A pin keeps the side and the clamp it has; a new one takes its row's side and the next free letter.
                let mut used: Vec<char> = names
                    .iter()
                    .filter_map(|(n, _)| {
                        let idx = idx_of(p, n)?;
                        match p.cp_pattern.iter().find(|c| c.idx == idx)?.clamp {
                            Some(ew_schema::ClampKey::Clamp(l)) => Some(l),
                            _ => None,
                        }
                    })
                    .collect();
                for (name, side) in names {
                    if let Some(idx) = idx_of(p, name) {
                        cps.push(idx);
                        if let Some(mut c) = p.cp_pattern.iter().find(|c| c.idx == idx).cloned() {
                            c.level = Some(u8::try_from(level + 1).unwrap_or(u8::MAX));
                            if c.side.is_none() {
                                c.side = Some(side.clone());
                            }
                            if !matches!(c.clamp, Some(ew_schema::ClampKey::Clamp(_))) {
                                let clamp = next_clamp(c.side.as_ref().unwrap_or(&side), &used);
                                if let ew_schema::ClampKey::Clamp(l) = clamp {
                                    used.push(l);
                                }
                                c.clamp = Some(clamp);
                            }
                            p.cp_pattern.insert(c);
                        }
                    }
                }
            }
            p.function_template = vec![TemplateFn {
                fndef: crate::part_new::fndef_ref(def),
                main: true,
                cps,
                symbol: None,
                extra: Default::default(),
            }];
        } else if draft.drawn_as_pieces() && draft.pieces != pieces_of(&draft.original) {
            // A piece is matched by what it is in the stored template, wherever its row now stands: one as it was keeps
            // its entry; a changed one keeps the symbol of the entry it was (also one only the project holds, which no
            // library resolves). Nothing of a part is lost by changing or removing another piece.
            let original = &draft.original.function_template;
            let before = piece_entries(&draft.original);
            let mut used = vec![false; before.len()];
            let rows: Vec<(usize, &PieceRow)> = draft
                .pieces
                .iter()
                .enumerate()
                .filter(|(_, r)| !r.what.is_empty())
                .collect();
            let mut same: Vec<Option<usize>> = Vec::with_capacity(rows.len());
            for (_, row) in &rows {
                let k = (0..before.len()).find(|&k| !used[k] && before[k].0 == **row);
                if let Some(k) = k {
                    used[k] = true;
                }
                same.push(k);
            }
            let mut template = Vec::new();
            for ((i, row), same) in rows.into_iter().zip(same) {
                if let Some(k) = same {
                    template.push(original[before[k].1].clone());
                    continue;
                }
                let was = (0..before.len())
                    .find(|&k| !used[k] && before[k].0.what == row.what && before[k].0.symbol == row.symbol)
                    .or_else(|| {
                        (0..before.len())
                            .find(|&k| !used[k] && !row.symbol.is_empty() && before[k].0.symbol == row.symbol)
                    });
                let symbol = match was {
                    Some(k) => {
                        used[k] = true;
                        original[before[k].1].symbol.clone()
                    }
                    None => self.library_symbol_ref(&row.symbol),
                };
                let def = crate::output::starter_fndef_by_key(&row.what).ok_or_else(|| {
                    PartDraftError::Field(message(
                        &format!("pieces[{i}].what"),
                        key!("error-part-piece-what"),
                        &[&row.what],
                    ))
                })?;
                template.push(TemplateFn {
                    fndef: crate::part_new::fndef_ref(def),
                    main: false,
                    cps: row.named().filter_map(|n| idx_of(p, n)).collect(),
                    symbol,
                    extra: Default::default(),
                });
            }
            // The first piece is the main one, unless an entry the table does not show is; those entries (the box, one
            // without a key) are written back as they were, where they stood.
            let shown: Vec<usize> = before.iter().map(|(_, k)| *k).collect();
            let hidden = || original.iter().enumerate().filter(|(k, _)| !shown.contains(k));
            let main_hidden = hidden().any(|(_, t)| t.main);
            for (n, t) in template.iter_mut().enumerate() {
                t.main = n == 0 && !main_hidden;
            }
            for (k, t) in hidden() {
                template.insert(k.min(template.len()), t.clone());
            }
            p.function_template = template;
        }
        // A valve's solenoids are its valve function's, one per coil piece (doc 07 §5.14 rule 4): written from them, so
        // a valve of one's own is a valve part to N-FL-1 and to the coil check from its first Save.
        if let Some(solenoids) = draft.solenoids_drawn() {
            let solenoids: Vec<Ident> = (solenoids.iter())
                .filter_map(|s| Ident::from_input(s).ok())
                .collect();
            if !solenoids.is_empty() || p.sections.fluid.is_some() {
                p.sections.fluid.get_or_insert_default().solenoids = solenoids;
            }
        }
        Ok(())
    }
}

impl PartSheet {
    /// The solenoids of a valve drawn as pieces (doc 07 §5.14 rule 4): its valve function's, one per coil piece, in
    /// their order; `None` for a part with no valve piece.
    pub fn solenoids_drawn(&self) -> Option<Vec<String>> {
        let valve = (self.pieces.iter())
            .find(|r| is_valve(&r.what))
            .filter(|_| self.drawn_as_pieces())?;
        let coils = self.pieces.iter().filter(|r| is_coil(&r.what)).count();
        Some(solenoids_of_key(&valve.what).into_iter().take(coils).collect())
    }
}
