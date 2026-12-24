// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The device and symbol browser (the picker): one overlay of the tool host for what can be placed on the focused page
//! (`Session::place_catalogue`, fetched once per (revision, folio) while it is open). The symbol browser
//! ([`PickerMode::Place`]) lists the symbols, drawings without a part, but the terminals; the device browser
//! ([`PickerMode::Parts`]) lists the parts with their functions. Its tree ([`Picker::nodes`]) is
//! All, In this project (also without hits, while the project holds anything the browser lists), then the trades ([`Trade`]: Electrical, PLC and bus, Pneumatics,
//! Enclosure and mounting) in that order, each opening to its sub-groups, the function categories with words
//! ([`category_words`]; the first level of a symbol's FnDef category, of a part's own category or its main function's,
//! else the group its kind gives), then Other, each with the count of its hits under the filter. One table,
//! [`trade_of`], files each category under its trade (F28). A trade opens when it or one of its groups is chosen, or
//! by a second click; under a filter every trade with hits stands open, so the tree shows where the hits sit. Its rows ([`Picker::rows`]) are those of the chosen node: the symbol rows (the plain name,
//! [`symbol_name`], with the badge `embedded` or `starter`, then the `<key>`), then one row per part
//! ([`PickerRow::Part`]); a part with a function template opens ([`Picker::set_open`]) to one row per function
//! (`<n> of <count> <fndef> [main]`), and choosing the part itself places its main function. A function that a device
//! of the part has unplaced fills that device ([`Picker::joins`]; its row says so) instead of making a new one. The
//! filter matches case-folded substrings of the key, the part number, the manufacturer, the FnDef keys, a symbol's name and keywords
//! and a part's description and category, every typed token somewhere in the row, across the categories. Up, Down,
//! Home and End move the row; Enter chooses; Escape or a click beside the browser closes it.
//!
//! **Device from part** lists the project's own part copies and the libraries' parts in one order (manufacturer, part
//! number), so a part placed once keeps its row, and the tree always has In this project; a
//! held copy without a function template is one row, whose choice lists the allowed symbols
//! that are no black box, one of which places the part (`device.place` `from_part`, entry 0). Its empty state under
//! a filter names Edit ▸ Choose part… as the next step.
//!
//! A row is disabled with a reason when the page's type does not allow the symbol's representation type or when a
//! template function has no symbol on the page; the disabled rows stand after the others. In exchange mode only the allowed symbol rows are listed. A
//! black-box row (a black-box symbol, or a template function that is a black box) arms the black box tool instead of
//! Place; Insert ▸ Black box opens the picker on those rows alone ([`PickerMode::BlackBox`]).
//!
//! **The strip chooser**. Choosing a terminal symbol without a strip turns the picker into its strip mode:
//! one row per strip of the project (the catalogue's `strips`, by tag), each with the next free designation the
//! placement proposes, then the strip's ID, which the printer names `@n` (`row strip "-X1031" terminal "21" @7`); the
//! filter matches the tag; Enter arms the Place tool with that strip. The strip chooser and a part's symbol choice have
//! no tree.

use crate::key;
use crate::strings::Key;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_api::output::{CataloguePart, CatalogueSymbol, PlaceCatalogue, PlacedBy, SymbolShape, Uuid};
use serde_json::{Map, Value};

/// A symbol's plain name, as the picker shows it: the key's last segment without its grid
/// variant (`ew.iec.mcb-1p@qet10` → `mcb-1p`).
pub fn symbol_name(key: &str) -> &str {
    let base = key.split('@').next().unwrap_or(key);
    base.rsplit('.').next().unwrap_or(base)
}

/// What a person chose to place: a part and its variant, else the part's own numbers (doc 07 §5.11.1). Made where the
/// choice is made and carried unchanged into the command.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PartChoice {
    copy: Uuid,
    number: String,
    /// The part's variants: (key, name, number).
    variants: Vec<(String, String, String)>,
    /// The one chosen, an index into the variants.
    chosen: Option<usize>,
}

impl PartChoice {
    /// The part with its own numbers.
    pub fn of(part: &CataloguePart) -> PartChoice {
        PartChoice {
            copy: part.copy,
            number: part.part_number.clone(),
            variants: part.variants.clone(),
            chosen: None,
        }
    }

    /// Chooses the variant `variant` names by its key, name or number; an empty text is the part's own numbers.
    ///
    /// # Errors
    ///
    /// The sentence for a text that names none of its variants.
    pub fn choose(&mut self, variant: &str) -> Result<(), String> {
        self.chosen = if variant.is_empty() {
            None
        } else {
            let named = |v: &(String, String, String)| v.0 == variant || v.1 == variant || v.2 == variant;
            let Some(at) = self.variants.iter().position(named) else {
                return Err(crate::strings::format(key!("error-place-variant"), &[variant]));
            };
            Some(at)
        };
        Ok(())
    }

    /// Whether the part has variants to choose from.
    pub fn has_variants(&self) -> bool {
        !self.variants.is_empty()
    }

    fn chosen(&self) -> Option<&(String, String, String)> {
        self.variants.get(self.chosen?)
    }

    /// The part copy.
    pub fn copy(&self) -> Uuid {
        self.copy
    }

    /// The part's own number.
    pub fn number(&self) -> &str {
        &self.number
    }

    /// The key of the variant chosen.
    pub fn variant(&self) -> Option<&str> {
        self.chosen().map(|v| v.0.as_str())
    }

    /// The object `members` of a command's target with the `part`, and its `part_variant` where one is chosen.
    pub fn target(&self, members: Value) -> Value {
        let mut out = Map::new();
        out.insert("part".to_owned(), Value::String(self.copy.to_string()));
        if let Value::Object(members) = members {
            out.extend(members);
        }
        if let Some(key) = self.variant() {
            out.insert("part_variant".to_owned(), Value::String(key.to_owned()));
        }
        Value::Object(out)
    }

    /// The label `what` of a tool with the variant's name behind it ("… · Blue") where one is chosen.
    pub fn label(&self, what: String) -> String {
        match self.chosen() {
            Some((_, name, _)) => crate::strings::format(key!("place-target-variant"), &[&what, name]),
            None => what,
        }
    }

    /// The label of a new device of the part ("new device CPU-OWN · 24 V").
    pub fn new_device(&self) -> String {
        self.label(crate::strings::format(key!("place-target-part"), &[&self.number]))
    }

    /// The first of the free functions `free` that a placement of this choice fills: with a variant chosen one of a
    /// device of that variant, with the part's own numbers any.
    pub fn fills<'a>(&self, free: &'a [FreeFunction]) -> Option<&'a FreeFunction> {
        free.iter()
            .find(|f| self.variant().is_none_or(|v| f.variant.as_deref() == Some(v)))
    }
}

/// An unplaced template function of a device, which a placement of that function of the device's part fills.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FreeFunction {
    /// The device's ID text.
    pub device: String,
    /// Its tag as printed.
    pub tag: String,
    /// The function's ID text.
    pub function: String,
    /// The variant (key) of the part the device has.
    pub variant: Option<String>,
}

/// The unplaced template functions of the project's devices by (part copy, template entry), in natural order of the
/// device's tag.
pub type FreeFunctions = BTreeMap<(Uuid, u16), Vec<FreeFunction>>;

/// What the picker was opened for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PickerMode {
    /// Insert ▸ Symbol: the symbols, drawings without a part, but the terminals (a part is the device
    /// browser's; Terminal… places a terminal).
    Place,
    /// Insert ▸ Device from part: parts only.
    Parts,
    /// Edit ▸ Change symbol: allowed symbols only.
    Exchange,
    /// The strip chooser of a terminal placement: the project's strips.
    Strip,
    /// Insert ▸ Black box: the black-box symbols and the template functions that are black boxes.
    BlackBox,
}

impl PickerMode {
    /// The transcript's word: `place` (also for the parts filter) or `exchange`.
    pub fn word(self) -> &'static str {
        match self {
            PickerMode::Place | PickerMode::Parts => "place",
            PickerMode::Exchange => "exchange",
            PickerMode::Strip => "strip",
            PickerMode::BlackBox => "box",
        }
    }
}

/// One row of the picker.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PickerRow {
    /// A symbol row: an index into the catalogue's symbols.
    Symbol(usize),
    /// A template function of an opened part: the part's and the function's indices in the catalogue.
    PartFn(usize, usize),
    /// A strip of the strip chooser: an index into the catalogue's strips.
    Strip(usize),
    /// A part: an index into the catalogue's parts. Choosing a part with a function template places its main
    /// function ([`Picker::part_main`]); choosing a part copy without one lists the symbols to place it with
    /// ([`Picker::part`]).
    Part(usize),
    /// A blanking plate for the valve terminal's position the browser fills ([`Picker::cell`], a re-test: the
    /// person searched the parts for one): the first row, above the valves.
    Blank,
}

/// A node of the browser's tree.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum Node {
    /// Every row.
    #[default]
    All,
    /// The project's own symbols and part copies.
    Project,
    /// The rows of one trade's categories.
    Trade(Trade),
    /// The rows of one function category with words, by its key (`ProtectionOvercurrent`): a sub-group of its trade.
    Category(String),
    /// The rows whose category has no words, or that have none.
    Other,
}

impl Node {
    /// The node's word in `picker.category {to}`: `all`, `project`, `other`, a trade's word or the category key.
    pub fn word(&self) -> &str {
        match self {
            Node::All => "all",
            Node::Project => "project",
            Node::Trade(t) => t.word(),
            Node::Category(key) => key,
            Node::Other => "other",
        }
    }

    /// The node of word `word` ([`Node::word`]); `None` for a category without words.
    pub fn of_word(word: &str) -> Option<Node> {
        match word {
            "all" => Some(Node::All),
            "project" => Some(Node::Project),
            "other" => Some(Node::Other),
            key => match Trade::ALL.into_iter().find(|t| t.word() == key) {
                Some(t) => Some(Node::Trade(t)),
                None => category_words(key).map(|_| Node::Category(key.to_owned())),
            },
        }
    }

    /// The node's name in words.
    pub fn words(&self) -> String {
        match self {
            Node::All => crate::strings::text(key!("choice-all")).to_owned(),
            Node::Project => crate::strings::text(key!("picker-group-project")).to_owned(),
            Node::Trade(t) => crate::strings::text(t.key()).to_owned(),
            Node::Category(key) => category_words(key).unwrap_or_default().to_owned(),
            Node::Other => crate::strings::text(key!("category-other")).to_owned(),
        }
    }

    /// The node a symbol or part of function category `category` stands under besides All: its sub-group, or Other
    /// for a category without words or a trade.
    fn of_category(category: &str) -> Node {
        if category_words(category).is_some() && trade_of(category).is_some() {
            Node::Category(category.to_owned())
        } else {
            Node::Other
        }
    }

    /// The node a part stands under besides All: its category's ([`Node::of_category`]); a PLC card, a station's head
    /// and a part with a bus interface stand under PLC and bus whatever their category says (a CPU drawn as a black
    /// box stood under Other), in their own group when it is one of that trade, else with the PLCs and controllers.
    pub fn of_part(part: &ew_api::output::CataloguePart) -> Node {
        let node = Node::of_category(&part.category);
        if part.plc_bus && node.trade() != Some(Trade::PlcBus) {
            return Node::of_category("Controller");
        }
        node
    }

    /// The trade a node is part of: its own, or its sub-group's.
    pub fn trade(&self) -> Option<Trade> {
        match self {
            Node::Trade(t) => Some(*t),
            Node::Category(key) => trade_of(key),
            _ => None,
        }
    }
}

/// A trade, the browser tree's first level under All and In this project (F28).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Trade {
    /// Protection, switching, relays, motors, supply, signalling, sensors, terminals, cables.
    Electrical,
    /// CPUs and modules, switches, bus cables and plugs.
    PlcBus,
    /// Air preparation, valves, valve terminals, cylinders, flow and logic, vacuum, tubes and fittings.
    Pneumatics,
    /// Enclosures, plates, rails, ducts.
    Enclosure,
}

impl Trade {
    /// The trades in the tree's order.
    pub const ALL: [Trade; 4] = [
        Trade::Electrical,
        Trade::PlcBus,
        Trade::Pneumatics,
        Trade::Enclosure,
    ];

    /// The word of `picker.category {to}`.
    pub fn word(self) -> &'static str {
        match self {
            Trade::Electrical => "electrical",
            Trade::PlcBus => "plc_bus",
            Trade::Pneumatics => "pneumatics",
            Trade::Enclosure => "enclosure_mounting",
        }
    }

    /// The key of the trade's words.
    fn key(self) -> Key<'static> {
        match self {
            Trade::Electrical => key!("picker-trade-electrical"),
            Trade::PlcBus => key!("picker-trade-plc-bus"),
            Trade::Pneumatics => key!("picker-trade-pneumatics"),
            Trade::Enclosure => key!("picker-trade-enclosure"),
        }
    }
}

/// The trade the function category `key` (a browser group) is filed under: its row's `trade` in the category table
/// (`ew_api::output::category_trade`, which also names the part groups that are no function category, a bus cable, a tube).
/// `None` for a category that is no trade's (assemblies, interruption points, graphics) and one it does not know: those
/// stand under Other.
pub fn trade_of(key: &str) -> Option<Trade> {
    let word = ew_api::output::category_trade(key)?;
    Trade::ALL.into_iter().find(|t| t.word() == word)
}

/// The texts a part is found by: its part number, its manufacturer and its words (its description in every language,
/// its category, its order number and its data).
pub(crate) fn part_texts(part: &ew_api::output::CataloguePart) -> Vec<&str> {
    let mut texts = vec![part.part_number.as_str(), part.manufacturer.as_str()];
    texts.extend(part.words.iter().map(String::as_str));
    texts
}

/// The words of the function category `key` (the first level of an FnDef category, `ProtectionOvercurrent`) in the UI
/// language, its `function-category-<key>` text; `None` for a category without words (the browser lists it under
/// Other).
pub fn category_words(key: &str) -> Option<&'static str> {
    if key.is_empty() {
        return None;
    }
    crate::strings::lookup(&format!("function-category-{key}"))
}

/// The function categories the browser's tree names in words (each `function-category-<key>` text), as (key, words)
/// sorted by the words: the categories a symbol drawn in the symbol editor can be listed under.
pub fn function_categories() -> Vec<(&'static str, &'static str)> {
    let mut out: Vec<(&str, &str)> = crate::strings::source_keys("function-category-")
        .into_iter()
        .filter_map(|k| Some((k, category_words(k)?)))
        .collect();
    out.sort_by_cached_key(|(_, words)| words.to_lowercase());
    out
}

/// The terminal placement a strip chooser was opened for: the terminal symbol and the parameters of the choice that
/// opened it (`letter`, `designation`).
#[derive(Clone, PartialEq, Debug)]
pub struct PendingTerminal {
    /// The terminal symbol's key (its row is looked up again in the catalogue the choice is made with).
    pub symbol: String,
    /// The parameters of the choice (an explicit `designation` wins over the strip's next one).
    pub params: serde_json::Map<String, serde_json::Value>,
    /// The part of a part-first terminal, which the chosen strip's terminal carries, and the template entry it draws;
    /// without an entry the terminal symbol was chosen for the part.
    pub part: Option<(PartChoice, Option<u16>)>,
}

/// The picker's state.
#[derive(Clone, Debug)]
pub struct Picker {
    /// The part the detail's Variant row was last used on (`place.variant`), with the variant chosen there; read by
    /// [`Picker::choice`].
    choice: Option<PartChoice>,
    /// Why it was opened.
    pub mode: PickerMode,
    /// The filter text.
    pub filter: String,
    /// The current row, an index into [`Picker::rows`].
    pub row: usize,
    /// The catalogue of the page.
    pub catalogue: Arc<PlaceCatalogue>,
    /// The page's folio.
    pub folio: String,
    /// The visible rows: those of the chosen node under the filter, an opened part followed by its functions.
    pub rows: Vec<PickerRow>,
    /// The terminal placement of the strip chooser.
    pub pending: Option<PendingTerminal>,
    /// The chosen part without a function template: an index into the catalogue's parts; while set, the
    /// rows are the allowed symbols that are no black box, one of which places the part.
    pub part: Option<usize>,
    /// The chosen node of the tree.
    pub node: Node,
    /// The trades opened by hand to their sub-groups (besides the chosen group's and, under a filter, every trade).
    pub open_trades: BTreeSet<Trade>,
    /// The tree under the filter, each node with its count of hits: All, In this project, the categories by their
    /// words, Other, each with hits (All and the chosen node always); empty for the strip chooser and a part's symbol
    /// choice.
    pub nodes: Vec<(Node, usize)>,
    /// The parts opened to their functions, as indices into the catalogue's parts.
    pub open: BTreeSet<usize>,
    /// The shape of what the current row places, for the browser's picture; the host sets it after each change.
    pub preview: Option<Arc<SymbolShape>>,
    /// The card of the current row's part (F22); the host sets it after each change, `None` for a symbol row.
    pub card: Option<Arc<crate::part_card::PartCardView>>,
    /// The free functions of the project's devices (the host's `template_slots`, set when the browser opens), which
    /// [`Picker::joins`] reads.
    pub free: FreeFunctions,
    /// The position of a valve terminal this device browser fills (Fill position n…, Replace…): the parts are
    /// narrowed to valves for a terminal, and the one chosen is placed in that cell.
    pub cell: Option<CellFill>,
}

/// A position of a valve terminal drawn as its positions that a [`Picker`] fills.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CellFill {
    /// The terminal.
    pub terminal: ew_api::output::Uuid,
    /// The module whose position it is (the terminal or one of its modules).
    pub module: ew_api::output::Uuid,
    /// The position on that module.
    pub position: u32,
}

impl Picker {
    /// A picker over `catalogue` in `mode`, the filter empty, the first row current.
    pub fn new(mode: PickerMode, folio: &str, catalogue: Arc<PlaceCatalogue>) -> Picker {
        let mut p = Picker {
            choice: None,
            mode,
            filter: String::new(),
            row: 0,
            catalogue,
            folio: folio.to_owned(),
            rows: Vec::new(),
            pending: None,
            part: None,
            node: Node::All,
            open_trades: BTreeSet::new(),
            nodes: Vec::new(),
            open: BTreeSet::new(),
            preview: None,
            card: None,
            free: BTreeMap::new(),
            cell: None,
        };
        p.refilter();
        p
    }

    /// The strip chooser for the terminal placement `pending`.
    pub fn strips(folio: &str, catalogue: Arc<PlaceCatalogue>, pending: PendingTerminal) -> Picker {
        let mut p = Picker::new(PickerMode::Strip, folio, catalogue);
        p.pending = Some(pending);
        p
    }

    /// The choice of part `p`: with the variant its Variant row chose, else with its own numbers.
    pub fn choice(&self, p: usize) -> Option<PartChoice> {
        let part = self.catalogue.parts.get(p)?;
        let held = self.choice.as_ref().filter(|c| c.copy == part.copy);
        Some(held.cloned().unwrap_or_else(|| PartChoice::of(part)))
    }

    /// Chooses the variant `variant` of the current row's part ([`PartChoice::choose`]); `None` on a row of no part
    /// and for a part without variants.
    pub fn choose_variant(&mut self, variant: &str) -> Option<Result<(), String>> {
        let mut choice = self
            .choice(self.current_part()?)
            .filter(PartChoice::has_variants)?;
        let chosen = choice.choose(variant);
        if chosen.is_ok() {
            self.choice = Some(choice);
        }
        Some(chosen)
    }

    /// The tag of the device that function `k` of part `p` fills: one that has the function unplaced, of the variant
    /// chosen.
    pub fn joins(&self, p: usize, k: usize) -> Option<&str> {
        let part = self.catalogue.parts.get(p)?;
        let free = self.free.get(&(part.copy, part.functions.get(k)?.index))?;
        self.choice(p)?.fills(free).map(|f| f.tag.as_str())
    }

    /// The functions of part `p` the mode lists, as indices into its template: every one, or in
    /// [`PickerMode::BlackBox`] the black boxes.
    fn listed_functions(&self, p: usize) -> Vec<usize> {
        let Some(part) = self.catalogue.parts.get(p) else {
            return Vec::new();
        };
        (0..part.functions.len())
            .filter(|k| self.mode != PickerMode::BlackBox || part.functions[*k].black_box)
            .collect()
    }

    /// The function that choosing part `p` places: the first of its listed functions that has a symbol on the page,
    /// its main function first (a valve on an electrical page places its coil), else its main function among those
    /// listed, else the first listed; `None` for a part without one.
    pub fn part_main(&self, p: usize) -> Option<usize> {
        let part = self.catalogue.parts.get(p)?;
        let listed = self.listed_functions(p);
        let main = listed
            .iter()
            .copied()
            .find(|k| part.functions[*k].main)
            .or_else(|| listed.first().copied())?;
        if part.functions[main].symbol.is_some() {
            return Some(main);
        }
        Some(
            listed
                .iter()
                .copied()
                .find(|k| part.functions[*k].symbol.is_some())
                .unwrap_or(main),
        )
    }

    /// What choosing part row `p` does, in words, where its row would not say it otherwise: a valve terminal's
    /// positions and inputs, "Drawn as a device box" for a part the Black box tool draws, "Places the coil 14" for a
    /// part that places another function than its main one; `None` for a part that places its main function by its
    /// symbol.
    pub fn choosing_words(&self, p: usize) -> Option<String> {
        if let Some(words) = self.terminal_summary(p) {
            return Some(words);
        }
        let k = self.part_main(p)?;
        let part = self.catalogue.parts.get(p)?;
        if self.mode != PickerMode::BlackBox && self.catalogue.drawn_as_box(p, k) {
            return Some(crate::strings::text(key!("picker-drawn-as-box")).to_owned());
        }
        (!part.functions[k].main && part.functions[k].symbol.is_some())
            .then(|| crate::strings::format(key!("picker-places"), &[&self.function_words(p, k)]))
    }

    /// What the arrow of a part that opens to its functions holds, in words: "5 functions" (opening it lists them);
    /// `None` for a part that does not open.
    pub fn holds_words(&self, p: usize) -> Option<String> {
        self.opens(p).then(|| {
            crate::strings::format(
                key!("picker-holds"),
                &[&self.listed_functions(p).len().to_string()],
            )
        })
    }

    /// Short row words for a valve terminal part: its valve positions and own inputs (`4–24 positions · 0 inputs`),
    /// fitting the picker's last column without widening the ratings column; `None` for any other part.
    pub fn terminal_summary(&self, p: usize) -> Option<String> {
        let t = self.catalogue.parts.get(p)?.terminal.as_ref()?;
        let mut parts = Vec::new();
        if let Some((min, max)) = t.positions {
            let pos = if min != max {
                crate::strings::format(
                    key!("picker-terminal-positions-range"),
                    &[&min.to_string(), &max.to_string()],
                )
            } else {
                crate::strings::format_count(crate::count_key!("picker-terminal-positions"), usize::from(min))
            };
            parts.push(pos);
        }
        parts.push(crate::strings::format_count(
            crate::count_key!("picker-terminal-inputs"),
            usize::from(t.inputs),
        ));
        (!parts.is_empty()).then(|| parts.join(" \u{b7} "))
    }

    /// What a valve terminal part offers in the picker: its valve positions, its own inputs and how many modules it
    /// takes (`4–24 positions · 0 inputs (up to 2 modules)`), read from `CataloguePart::terminal`; `None` for any
    /// other part.
    pub fn terminal_words(&self, p: usize) -> Option<String> {
        let t = self.catalogue.parts.get(p)?.terminal.as_ref()?;
        let mut parts = Vec::new();
        if let Some((min, max)) = t.positions {
            let pos = if min != max {
                crate::strings::format(
                    key!("picker-terminal-positions-range"),
                    &[&min.to_string(), &max.to_string()],
                )
            } else {
                crate::strings::format_count(crate::count_key!("picker-terminal-positions"), usize::from(min))
            };
            parts.push(pos);
        }
        let inputs =
            crate::strings::format_count(crate::count_key!("picker-terminal-inputs"), usize::from(t.inputs));
        match t.max_modules.filter(|m| *m > 0) {
            Some(m) => {
                let mods = crate::strings::format_count(
                    crate::count_key!("picker-terminal-modules"),
                    usize::from(m),
                );
                parts.push(format!("{inputs} ({mods})"));
            }
            None => parts.push(inputs),
        }
        (!parts.is_empty()).then(|| parts.join(" \u{b7} "))
    }

    /// Whether the detail pane offers `Arrange…` for `row`: a part drawn as a device box whose pins are arranged in
    /// Parts, never a valve terminal (which is drawn as its valve positions).
    pub fn shows_arrange(&self, row: PickerRow) -> bool {
        match row {
            PickerRow::Part(p) | PickerRow::PartFn(p, _) => self.catalogue.parts.get(p).is_some_and(|part| {
                part.terminal.is_none() && self.part_main(p).is_some_and(|k| part.functions[k].black_box)
            }),
            _ => false,
        }
    }

    /// Function `k` of part `p` in words ([`function_words`]).
    pub fn function_words(&self, p: usize, k: usize) -> String {
        self.catalogue
            .parts
            .get(p)
            .and_then(|part| part.functions.get(k))
            .map(|f| function_words(&f.kind_text, &f.fndef_key))
            .unwrap_or_default()
    }

    /// Whether part `p` opens to its functions: a part with more than one function the mode lists.
    pub fn opens(&self, p: usize) -> bool {
        self.listed_functions(p).len() > 1
    }

    /// Recomputes the tree and the rows after a change of the filter, the node or an opened part; the current row
    /// goes back to the first (the first valve below a position's Blanking plate).
    pub fn refilter(&mut self) {
        // Every word typed is found in one of the row's texts, as the parts' searches find them.
        let f = self.filter.to_lowercase();
        let hits = |texts: &[&str]| ew_api::found(&self.filter, texts.iter().copied()).is_some();
        let mut rows = Vec::new();
        self.nodes.clear();
        if self.mode == PickerMode::Strip {
            for (i, strip) in self.catalogue.strips.iter().enumerate() {
                if hits(&[&strip.tag]) {
                    rows.push(PickerRow::Strip(i));
                }
            }
            self.rows = rows;
            self.row = 0;
            return;
        }
        // The symbols a part without a function template can be placed with.
        if self.part.is_some() {
            for (i, s) in self.catalogue.symbols.iter().enumerate() {
                let mut texts = vec![s.key.as_str(), s.fndef_key.as_str()];
                texts.extend(s.words.iter().map(String::as_str));
                if s.allowed && !s.black_box && hits(&texts) {
                    rows.push(PickerRow::Symbol(i));
                }
            }
            self.rows = rows;
            self.row = 0;
            return;
        }
        // Every hit under the filter across the categories, with its node and whether the project holds it.
        let mut found: Vec<(PickerRow, Node, bool)> = Vec::new();
        if self.mode != PickerMode::Parts {
            for (i, s) in self.catalogue.symbols.iter().enumerate() {
                if self.mode == PickerMode::Exchange && !s.allowed {
                    continue;
                }
                if self.mode == PickerMode::BlackBox && !s.black_box {
                    continue;
                }
                // What the program draws with what it belongs to (a junction's dot, a cable's marker, the arrow
                // of an external reference) is no row to place: chosen, it could only be refused.
                if self.mode != PickerMode::Exchange && s.placed_by == PlacedBy::Program {
                    continue;
                }
                // A terminal is placed through Terminal…, its strip, kind and count asked first.
                if self.mode == PickerMode::Place && s.terminal {
                    continue;
                }
                let mut texts = vec![s.key.as_str(), s.fndef_key.as_str()];
                texts.extend(s.words.iter().map(String::as_str));
                if hits(&texts) {
                    found.push((
                        PickerRow::Symbol(i),
                        Node::of_category(&s.category),
                        s.copy.is_some(),
                    ));
                }
            }
        }
        // The parts are the device browser's (and the black boxes'); the symbol browser lists symbols alone, so that
        // each thing stands in one browser.
        if matches!(self.mode, PickerMode::Parts | PickerMode::BlackBox) {
            // One order, (manufacturer, part number), the catalogue's order within a tie, whether the project holds
            // the part or not: a part placed once keeps its row, so the next click hits the row it aims at. Under a
            // filter, the parts whose description starts with it come first ("valve terminal" found the valve for a
            // valve terminal before the terminal), then those where every word typed starts a word.
            let phrase = f.trim();
            let mut parts: Vec<usize> = (0..self.catalogue.parts.len()).collect();
            parts.sort_by_cached_key(|i| {
                let p = &self.catalogue.parts[*i];
                let named = !phrase.is_empty() && p.description.to_lowercase().starts_with(phrase);
                let stands = ew_api::found(&self.filter, part_texts(p)).unwrap_or(ew_api::Found::Inside);
                (!named, stands, p.manufacturer.clone(), p.part_number.clone())
            });
            for p in parts {
                let part = &self.catalogue.parts[p];
                if self.cell.is_some() && !part.terminal_valve {
                    continue;
                }
                let mut texts = part_texts(part);
                if part.functions.is_empty() {
                    // Device from part lists a held copy without a function template as one row.
                    if self.mode != PickerMode::Parts {
                        continue;
                    }
                } else {
                    let listed = self.listed_functions(p);
                    if listed.is_empty() {
                        continue;
                    }
                    texts.extend(listed.iter().map(|k| part.functions[*k].fndef_key.as_str()));
                }
                if hits(&texts) {
                    found.push((PickerRow::Part(p), Node::of_part(part), part.library.is_none()));
                }
            }
        }
        // What this page does not take stands after all it takes: the cylinders and valves are not between the breakers
        // and the contactors of an electrical page.
        found.sort_by_key(|(row, _, _)| self.disabled(*row).is_some());
        // The tree: All, In this project, each trade with its sub-groups by their words when it stands open, Other.
        let mut categories: Vec<Node> = found
            .iter()
            .filter(|(_, n, _)| matches!(n, Node::Category(_)))
            .map(|(_, n, _)| n.clone())
            .collect();
        categories.sort_by_cached_key(|n| (n.words().to_lowercase(), n.word().to_owned()));
        categories.dedup();
        let mut tree = vec![Node::All, Node::Project];
        for trade in Trade::ALL {
            tree.push(Node::Trade(trade));
            if self.trade_open(trade) {
                tree.extend(categories.iter().filter(|n| n.trade() == Some(trade)).cloned());
            }
        }
        tree.push(Node::Other);
        let count = |node: &Node| match node {
            Node::All => found.len(),
            Node::Project => found.iter().filter(|(_, _, held)| *held).count(),
            Node::Trade(t) => found.iter().filter(|(_, n, _)| n.trade() == Some(*t)).count(),
            _ => found.iter().filter(|(_, n, _)| n == node).count(),
        };
        // A filter searches the whole tree: a chosen trade or group without a hit gives way to All (F28; the chosen
        // group left the rows empty while the hits sat elsewhere).
        if !self.filter.trim().is_empty()
            && matches!(self.node, Node::Trade(_) | Node::Category(_))
            && count(&self.node) == 0
        {
            self.node = Node::All;
        }
        // In this project stands while the project holds anything this browser lists, with no hits under the filter too,
        // so the tree does not shift while typing; a project that holds nothing has no such group.
        let holds = (self.mode != PickerMode::Parts
            && self.catalogue.symbols.iter().any(|s| s.copy.is_some()))
            || (matches!(self.mode, PickerMode::Parts | PickerMode::BlackBox)
                && self.catalogue.parts.iter().any(|p| p.library.is_none()));
        let nodes: Vec<(Node, usize)> = tree
            .into_iter()
            .map(|n| {
                let c = count(&n);
                (n, c)
            })
            .filter(|(n, c)| *c > 0 || *n == Node::All || (*n == Node::Project && holds) || *n == self.node)
            .collect();
        // A position being filled: Blanking plate first, the first valve chosen.
        let blank = self.cell.is_some()
            && self.node == Node::All
            && hits(&[crate::strings::text(key!("picker-blank"))]);
        if blank {
            rows.push(PickerRow::Blank);
        }
        for (row, node, held) in found {
            let shown = match &self.node {
                Node::All => true,
                Node::Project => held,
                Node::Trade(t) => node.trade() == Some(*t),
                chosen => *chosen == node,
            };
            if !shown {
                continue;
            }
            rows.push(row);
            if let PickerRow::Part(p) = row
                && self.open.contains(&p)
                && self.opens(p)
            {
                rows.extend(
                    self.listed_functions(p)
                        .into_iter()
                        .map(|k| PickerRow::PartFn(p, k)),
                );
            }
        }
        self.nodes = nodes;
        self.rows = rows;
        // The current row is the first that can be placed (the browser opened on a greyed bus symbol).
        let start = usize::from(blank && self.rows.len() > 1);
        self.row = (start..self.rows.len())
            .find(|&i| self.disabled(self.rows[i]).is_none())
            .unwrap_or(start);
    }

    /// Chooses the tree's node `node`; the current row goes back to the first. A trade chosen opens; chosen again it
    /// closes.
    pub fn set_node(&mut self, node: Node) {
        if let Node::Trade(t) = node {
            let again = self.node == node && self.open_trades.contains(&t);
            if again {
                self.open_trades.remove(&t);
            } else {
                self.open_trades.insert(t);
            }
        }
        self.node = node;
        self.refilter();
    }

    /// Whether trade `t` stands open to its sub-groups: opened by hand, one of its sub-groups chosen, or a filter
    /// typed (every trade with hits then shows where they sit).
    pub fn trade_open(&self, t: Trade) -> bool {
        self.open_trades.contains(&t)
            || (matches!(self.node, Node::Category(_)) && self.node.trade() == Some(t))
            || !self.filter.trim().is_empty()
    }

    /// Opens (`true`) or closes the part of the current row, a part row or one of its function rows; its part's
    /// row is current then. A row of a part that does not open stays as it is.
    pub fn set_open(&mut self, open: bool) {
        let p = match self.rows.get(self.row) {
            Some(PickerRow::Part(p) | PickerRow::PartFn(p, _)) => *p,
            _ => return,
        };
        if !self.opens(p) {
            return;
        }
        if open {
            self.open.insert(p);
        } else {
            self.open.remove(&p);
        }
        self.refilter();
        self.row = self
            .rows
            .iter()
            .position(|r| *r == PickerRow::Part(p))
            .unwrap_or(0);
    }

    /// The string key of the text the picker shows instead of rows; `None` while it has rows. With a filter typed it
    /// is `picker-empty` ("Nothing matches the filter"); with the filter empty the list itself is empty, and the text
    /// says what is missing for the mode (a fresh project has no part copies, so Device lists nothing).
    /// Device from part's empty state names Choose part… as the next step (`picker-empty-parts-filter`).
    pub fn empty_text(&self) -> Option<Key<'static>> {
        if !self.rows.is_empty() {
            return None;
        }
        if !self.filter.is_empty() {
            if self.mode == PickerMode::Parts && self.part.is_none() {
                return Some(key!("picker-empty-parts-filter"));
            }
            return Some(key!("picker-empty"));
        }
        Some(match self.mode {
            PickerMode::Parts => key!("picker-empty-parts"),
            // The strip chooser opens only when the project has a strip (a terminal goes on a new one otherwise).
            PickerMode::Strip => key!("picker-empty"),
            PickerMode::BlackBox => key!("picker-empty-black-box"),
            PickerMode::Place | PickerMode::Exchange => key!("picker-empty-page"),
        })
    }

    /// Sets the filter.
    pub fn set_filter(&mut self, text: &str) {
        self.filter = text.to_owned();
        self.refilter();
    }

    /// Lists the symbols to place part `p` (a part without a function template) with, the filter empty.
    pub fn choose_part(&mut self, p: usize) {
        self.part = Some(p);
        self.filter.clear();
        self.refilter();
    }

    /// Moves the current row by `step` (clamped) or to `to` (clamped); without rows it stays 0.
    pub fn move_row(&mut self, step: Option<i64>, to: Option<i64>) {
        let n = self.rows.len() as i64;
        if n == 0 {
            self.row = 0;
            return;
        }
        let target = match (step, to) {
            (_, Some(t)) => t,
            (Some(s), None) => self.row as i64 + s,
            (None, None) => self.row as i64,
        };
        self.row = target.clamp(0, n - 1) as usize;
    }

    /// The part of the current row (a part's row or one of its functions), if it is one.
    pub fn current_part(&self) -> Option<usize> {
        match self.rows.get(self.row)? {
            PickerRow::Part(p) | PickerRow::PartFn(p, _) => Some(*p),
            _ => None,
        }
    }

    /// The symbol row `i` of the catalogue.
    pub fn symbol(&self, i: usize) -> Option<&CatalogueSymbol> {
        self.catalogue.symbols.get(i)
    }

    /// The catalogue symbol row `row` places: the symbol's own, a function's, a part's main function's; `None` for
    /// a strip, a part without a function template and a function without a symbol on the page.
    pub fn row_symbol(&self, row: PickerRow) -> Option<&CatalogueSymbol> {
        match row {
            PickerRow::Symbol(i) => self.symbol(i),
            PickerRow::PartFn(p, k) => {
                let key = self.catalogue.parts.get(p)?.functions.get(k)?.symbol.as_deref()?;
                self.catalogue.symbols.iter().find(|s| s.key == key)
            }
            PickerRow::Part(p) => self.row_symbol(PickerRow::PartFn(p, self.part_main(p)?)),
            PickerRow::Strip(_) | PickerRow::Blank => None,
        }
    }

    /// The key of the reason a row is disabled; `None` for an enabled row.
    pub fn disabled(&self, row: PickerRow) -> Option<Key<'static>> {
        match row {
            PickerRow::Symbol(i) => {
                let s = self.catalogue.symbols.get(i)?;
                // A black-box row arms the black box tool; a symbol of another connection grid is placed as its copy
                // on the page's grid (`grid_note`).
                if !s.allowed {
                    Some(key!("reason-rep-type-not-allowed"))
                } else if self.mode != PickerMode::Exchange
                    && s.placed_by == PlacedBy::Device
                    && s.letter.is_none()
                    && !s.terminal
                {
                    // A new device needs a letter code, and the symbol's category maps to none.
                    Some(key!("reason-letter-needed"))
                } else {
                    None
                }
            }
            PickerRow::PartFn(p, k) => {
                let f = self.catalogue.parts.get(p)?.functions.get(k)?;
                if f.symbol.is_none() {
                    Some(key!("reason-no-symbol-for-function"))
                } else {
                    None
                }
            }
            // A valve for a position without a symbol that fits its cell.
            PickerRow::Part(p)
                if self.cell.is_some() && self.catalogue.parts.get(p).is_some_and(|x| !x.cell_symbol) =>
            {
                Some(key!("reason-valve-no-cell-symbol"))
            }
            // A part is disabled as the function choosing it places.
            PickerRow::Part(p) => self.disabled(PickerRow::PartFn(p, self.part_main(p)?)),
            PickerRow::Strip(_) | PickerRow::Blank => None,
        }
    }

    /// What Place does with a symbol on another connection grid than the page's, both grids named as the status bar
    /// names them; `None` for any other row.
    pub fn grid_note(&self, row: PickerRow) -> Option<String> {
        let PickerRow::Symbol(i) = row else {
            return None;
        };
        if self.mode == PickerMode::Exchange {
            return None;
        }
        let [symbol, page] = self.catalogue.symbols.get(i)?.grid_mismatch?;
        let words = |(num, den): (u64, u64)| {
            crate::status::grid_words(num as i64, den as i64, crate::strings::LengthOf::Library)
        };
        Some(crate::strings::format(
            key!("picker-symbol-other-grid"),
            &[&words(symbol), &words(page)],
        ))
    }

    /// The words of the reason a row is disabled; `None` for an enabled row.
    pub fn disabled_words(&self, row: PickerRow) -> Option<String> {
        let reason = self.disabled(row)?;
        // A symbol the page's type does not take names the page types that do, as New page lists them.
        if reason == key!("reason-rep-type-not-allowed")
            && let PickerRow::Symbol(i) = row
            && let Some(s) = self.catalogue.symbols.get(i)
        {
            let types: Vec<String> = crate::shell::PAGE_TYPES
                .iter()
                .filter(|t| ew_api::output::page_type_takes(t, &s.rep_type))
                .map(|t| crate::strings::choice_text(t))
                .collect();
            if !types.is_empty() {
                return Some(crate::strings::format(
                    key!("reason-rep-type-pages"),
                    &[&types.join(", ")],
                ));
            }
        }
        // A function no symbol draws on this page names what it is, in a person's words.
        if reason == key!("reason-no-symbol-for-function") {
            let function = match row {
                PickerRow::PartFn(p, k) => Some(self.function_words(p, k)),
                PickerRow::Part(p) => self.part_main(p).map(|k| self.function_words(p, k)),
                _ => None,
            };
            if let Some(f) = function.filter(|f| !f.is_empty()) {
                let mut chars = f.chars();
                let lower = chars
                    .next()
                    .map(|c| c.to_lowercase().chain(chars).collect::<String>())
                    .unwrap_or_default();
                return Some(crate::strings::format(key!("reason-no-symbol-draws"), &[&lower]));
            }
        }
        Some(crate::strings::text(reason).to_owned())
    }
}

impl Picker {
    /// The describe line of a row (without its indentation): `row symbol "<key>" embedded`,
    /// `row part "<number>" function <n> of <count> "<fndef>" [main]` (a part row as the function it places, then
    /// ` holds "<words>"` and ` choosing "<words>"` as its row says them, then ` open` or ` closed` when it opens),
    /// `row part "<number>" symbol` or `row strip "<tag>" terminal "<next>" <id>`, then ` disabled: <reason>`.
    pub fn row_line(&self, row: PickerRow) -> String {
        let mut line = match row {
            PickerRow::Symbol(i) => {
                // The plain name first, as the window shows it, then the badge, then the key (the window's
                // tooltip), which `place` and the scripts name the symbol by.
                let s = &self.catalogue.symbols[i];
                format!(
                    "row symbol \"{}\" {} \"{}\"",
                    symbol_name(&s.key),
                    // An installed or user library's symbol is never "starter".
                    if s.copy.is_some() {
                        "embedded"
                    } else if s.key.starts_with("library:") {
                        "library"
                    } else {
                        "starter"
                    },
                    s.key
                )
            }
            PickerRow::PartFn(p, k) => {
                let part = &self.catalogue.parts[p];
                let f = &part.functions[k];
                let mut line = format!(
                    "row part \"{}\" function {} of {} \"{}\"{}",
                    part.part_number,
                    k + 1,
                    part.functions.len(),
                    f.fndef_key,
                    if f.main { " main" } else { "" }
                );
                if let Some(tag) = self.joins(p, k) {
                    line.push_str(&format!(" joins \"{tag}\""));
                }
                line
            }
            // A part with a function template reads as the function choosing it places, then `open` or `closed`
            // when it opens to its functions.
            PickerRow::Part(p) => match self.part_main(p) {
                Some(k) => {
                    let mut line = self.row_line(PickerRow::PartFn(p, k));
                    if let Some(at) = line.find(" disabled: ") {
                        line.truncate(at);
                    }
                    if let Some(words) = self.holds_words(p) {
                        line.push_str(&format!(" holds \"{words}\""));
                    }
                    if let Some(words) = self.choosing_words(p) {
                        line.push_str(&format!(" choosing \"{words}\""));
                    }
                    if self.opens(p) {
                        line.push_str(if self.open.contains(&p) {
                            " open"
                        } else {
                            " closed"
                        });
                    }
                    line
                }
                None => format!("row part \"{}\" symbol", self.catalogue.parts[p].part_number),
            },
            PickerRow::Strip(i) => {
                let strip = &self.catalogue.strips[i];
                // The strip's ID ends the line, which the printer names `@n` (item 9): a strip without
                // terminals prints `-X??` like every other, and this is how it is selected (and deleted).
                format!(
                    "row strip \"{}\" terminal \"{}\" {}",
                    strip.tag, strip.next_designation, strip.id
                )
            }
            PickerRow::Blank => "row blank".to_owned(),
        };
        if let Some(reason) = self.disabled_words(row) {
            line.push_str(&format!(" disabled: {reason}"));
        }
        line
    }
}

/// A template function in words: its kind text, or, where that is only the FnDef key (a FnDef whose category
/// has fewer than two entries, `ew.fn.blackbox`), the key's last segment as words (`Blackbox`, through
/// `strings::choice_words`).
fn function_words(kind_text: &ew_api::Text, fndef_key: &str) -> String {
    if kind_text.english() != fndef_key {
        // The kind in the window's language.
        return crate::strings::render(kind_text);
    }
    // The last fallback: the key's last segment through the shell's choice words.
    crate::strings::choice_words(&symbol_name(fndef_key).replace('-', "_"))
}

#[cfg(test)]
mod tests {
    /// A function whose kind text is its FnDef key reads as words, never as the key; a real kind text stays.
    #[test]
    fn function_keys_read_as_words() {
        use ew_api::{Text, TextArg};
        let plain = |s: &str| Text::bare(TextArg::Plain(s.to_owned()));
        assert_eq!(
            super::function_words(&plain("ew.fn.blackbox"), "ew.fn.blackbox"),
            "Blackbox"
        );
        assert_eq!(
            super::function_words(&plain("ew.fn.dp-connector"), "ew.fn.dp-connector"),
            "Dp connector"
        );
        assert_eq!(
            super::function_words(&plain("NO contact 13-14"), "ew.fn.contact-no"),
            "NO contact 13-14"
        );
    }
}
