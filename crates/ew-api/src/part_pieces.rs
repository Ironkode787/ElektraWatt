// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! On the schematic, as tables of the sheet (doc 07 §5.4): a part drawn with symbols is drawn as its **pieces** (a
//! coil, a main contact), each what it is (a starter function) with its pins, and a terminal as its **levels**, each
//! with its left and right clamp. The tables make the part's pins (the Connections table follows them) and, on Save,
//! its function template: a piece's row is a template entry of its starter function, a terminal's levels one entry of
//! the starter terminal with every pin, each pin at its level. What a part is drawn with is read by placing it
//! (`Feature::Placing`); a piece is drawn by the symbol it names (`TemplateFn.symbol`, his own or another of its
//! function), else by the first symbol of its function, the starter's.

use ew_l10n::Text;
use ew_mltext::Ident;
use ew_schema::{Part, PartKind, TemplateFn};

use crate::Session;
use crate::part_box::PinRow;
use crate::part_editor::{PartDraftError, PartSheet, message};

/// A piece of a part drawn with symbols: what it is, as a starter function's key (`ew.fn.coil`), its pins' names as
/// typed (`A1, A2`), and the symbol it is drawn with.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PieceRow {
    /// The starter function's key; empty until chosen.
    pub what: String,
    /// The pins' names, joined by commas.
    pub pins: String,
    /// The symbol that draws it, by its library address (`library:<library>:<item>`); empty: the first symbol of what
    /// it is, the starter's.
    pub symbol: String,
}

/// A terminal's level: the names of its left and its right clamp.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct LevelRow {
    /// The left clamp's pin.
    pub left: String,
    /// The right clamp's pin.
    pub right: String,
}

/// What a piece can be: a starter function by its key, in words.
#[derive(Clone, Debug)]
pub struct PieceKind {
    /// The starter function's key.
    pub key: &'static str,
    /// Its words without pins (`Check valve`, `Coil`).
    pub words: Text,
}

/// The most levels a terminal is made with here.
pub const MOST_LEVELS: usize = 3;

/// What a piece of a part can be: every starter function a piece is drawn with, in the starter's order, each by what a
/// person calls it: the name of the starter symbol that draws the function, in each language ("Check valve",
/// "Terugslagklep"), else the word its function has without pins ("Coil"). A word in the table never carries another
/// piece's pins. Where the starter draws two pieces with one function (a main and an auxiliary contact), that
/// function's one word: their pins tell them apart.
pub fn piece_kinds() -> Vec<PieceKind> {
    crate::output::starter_piece_fndefs()
        .filter_map(kind_of)
        .collect()
}

/// What a symbol can stand for (its What it is, doc 07 §5.6): every starter function with pins, the pieces' and also
/// the power supply, the terminals, the bus ports and the other functions that are not pieces, in the words of
/// [`piece_kinds`].
pub fn symbol_kinds() -> Vec<PieceKind> {
    crate::output::starter_pinned_fndefs()
        .filter_map(kind_of)
        .collect()
}

/// Starter function `c` of key `key` in a person's words ([`piece_kinds`]).
fn kind_of((key, c): (&'static str, &'static ew_schema::LibCopy<ew_schema::FnDef>)) -> Option<PieceKind> {
    use ew_l10n::TextArg;
    // In the window's languages, each as the symbol's name reads in it.
    if let Some(name) = crate::output::starter_function_name(c.id) {
        let named: Vec<(ew_mltext::LangTag, String)> = (crate::catalogue().tags().into_iter())
            .filter_map(|tag| {
                let lang: ew_mltext::LangTag = tag.parse().ok()?;
                let base: ew_mltext::LangTag = tag.split('-').next()?.parse().ok()?;
                let text = name.text_for(&lang).or_else(|| name.text_for(&base))?.to_owned();
                Some((lang, text))
            })
            .collect();
        let words = Text::bare(TextArg::Ml(ew_mltext::MlText::from_langs(named)));
        return Some(PieceKind { key, words });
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
    Some(PieceKind { key, words })
}

/// The library address of library copy `c` (`library:<library>:<item>`), as a piece names its symbol.
pub fn library_address<T>(c: &ew_schema::LibCopy<T>) -> String {
    format!("library:{}:{}", c.library_id.as_uuid(), c.item_id.as_uuid())
}

/// The names of `p`'s pins with the indexes `cps`, joined by commas.
fn names(p: &Part, cps: &[u16]) -> String {
    cps.iter()
        .filter_map(|i| p.cp_pattern.iter().find(|c| c.idx == *i))
        .map(|c| c.designation.as_str().to_owned())
        .collect::<Vec<_>>()
        .join(", ")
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
            && !matches!(self.pins_from(), Some(PinsFrom::Channels | PinsFrom::Ports))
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
                for n in split(&p.pins) {
                    take(n);
                }
            }
        }
        out
    }

    /// The pins follow the pieces or the levels: a pin a row names is kept with its index and what it carries, a new
    /// name is a new pin, a pin no row names any more goes; the Connections table follows the pins.
    fn pins_from_rows(&mut self) {
        let named = self.named_pins();
        let mut next = self.pins.iter().map(|p| p.idx + 1).max().unwrap_or(0);
        let pins = named
            .into_iter()
            .map(|name| match self.pins.iter().find(|p| p.name == name) {
                Some(p) => p.clone(),
                None => {
                    next += 1;
                    PinRow {
                        idx: next - 1,
                        name,
                        role: String::new(),
                    }
                }
            })
            .collect();
        self.pins = pins;
        self.pins_to_table();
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
        true
    }

    /// A terminal of `n` levels (1 to [`MOST_LEVELS`]): a new level's clamps take the next free numbers.
    fn set_levels(&mut self, n: usize) {
        self.levels.truncate(n);
        while self.levels.len() < n {
            let taken = self.named_pins();
            let mut free = (1..).map(|k: u32| k.to_string()).filter(|k| !taken.contains(k));
            let left = free.next().unwrap_or_default();
            let right = free.next().unwrap_or_default();
            self.levels.push(LevelRow { left, right });
        }
        self.pins_from_rows();
    }
}

impl Session {
    /// The symbols a piece of what `key` is (a starter function's key) can be drawn with (doc 07 §5.6): first the
    /// starter's, which the empty address means, then every symbol of another installed library that draws the same
    /// function on a schematic page, his own among them; each by its address and its name in language `lang` (`en`).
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
                if s.item.rep_type == RepType::MultiLine && draws == def.id {
                    out.push((library_address(&s), name(&s.item)));
                }
            }
        }
        out
    }

    /// A field of the pieces or the levels typed into the sheet: `pieces[i].what` (a starter function's key),
    /// `pieces[i].pins` (names joined by commas), `pieces[i].symbol` (an address of [`Session::piece_symbols`], empty
    /// for the starter's), `levels` (how many), `levels[i].left` and `levels[i].right`. `None` for another field.
    pub(crate) fn set_piece_field(
        &self,
        draft: &mut PartSheet,
        field: &str,
        text: &str,
    ) -> Option<Result<(), PartDraftError>> {
        let t = text.trim();
        if !(draft.new || draft.own)
            && (field == "levels" || field.starts_with("levels[") || field.starts_with("pieces["))
        {
            return Some(Err(PartDraftError::Refused(key!("error-part-field"))));
        }
        let bad = |why: &str| PartDraftError::Field(message(field, key!("error-part-value"), &[why]));
        let names_ok = |s: &str| -> Result<(), String> {
            split(s).try_for_each(|n| Ident::from_input(n).map(|_| ()).map_err(|e| e.to_string()))
        };
        let result = if field == "levels" {
            match t.parse::<usize>() {
                Ok(n @ 1..=MOST_LEVELS) => {
                    draft.set_levels(n);
                    Ok(())
                }
                _ => Err(bad(t)),
            }
        } else if let Some(rest) = field.strip_prefix("pieces[") {
            let (i, member) = rest.split_once("].")?;
            let i: usize = i.parse().ok()?;
            let symbols = (member == "symbol")
                .then(|| draft.pieces.get(i).map(|r| self.piece_symbols(&r.what, "en")))
                .flatten()
                .unwrap_or_default();
            let row = draft.pieces.get_mut(i)?;
            match member {
                "what" if t.is_empty() || piece_kinds().iter().any(|k| k.key == t) => {
                    // Another kind of piece is drawn by a symbol of its own function.
                    if row.what != t {
                        row.symbol.clear();
                    }
                    t.clone_into(&mut row.what);
                    Ok(())
                }
                "what" => Err(bad(t)),
                "symbol" if symbols.iter().any(|(a, _)| a == t) => {
                    t.clone_into(&mut row.symbol);
                    Ok(())
                }
                "symbol" => Err(bad(t)),
                "pins" => match names_ok(t) {
                    Ok(()) => {
                        text.clone_into(&mut row.pins);
                        draft.pins_from_rows();
                        Ok(())
                    }
                    Err(why) => Err(bad(&why)),
                },
                _ => return None,
            }
        } else {
            let rest = field.strip_prefix("levels[")?;
            let (i, member) = rest.split_once("].")?;
            let i: usize = i.parse().ok()?;
            if let Err(why) = names_ok(t) {
                return Some(Err(bad(&why)));
            }
            let row = draft.levels.get_mut(i)?;
            match member {
                "left" => t.clone_into(&mut row.left),
                "right" => t.clone_into(&mut row.right),
                _ => return None,
            }
            draft.pins_from_rows();
            Ok(())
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
            if p.category.is_none() {
                p.category = Some(def.item.category.clone());
            }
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
                        key!("error-part-value"),
                        &[&row.what],
                    ))
                })?;
                template.push(TemplateFn {
                    fndef: crate::part_new::fndef_ref(def),
                    main: false,
                    cps: split(&row.pins).filter_map(|n| idx_of(p, n)).collect(),
                    symbol,
                    extra: Default::default(),
                });
            }
            // The part is listed under what its first piece is, unless it was listed under something of its own.
            let boxed = crate::output::starter_fndef_by_key(ew_schema::starter::FN_BLACKBOX)
                .map(|b| b.item.category.clone());
            if p.category.is_none() || p.category == boxed {
                p.category = template
                    .first()
                    .and_then(|t: &TemplateFn| t.fndef.extra.get("key").and_then(|k| k.as_str()))
                    .and_then(crate::output::starter_fndef_by_key)
                    .map(|d| d.item.category.clone());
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
        Ok(())
    }
}
