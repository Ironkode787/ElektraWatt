// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Arming the canvas tools: a catalogue row, a strip, a part or a black box the next click places.

use super::super::State;
use super::{Pick, embedding, text_with_key};
use crate::key;
use crate::shell::schematic::terminals::{
    TERMINAL_DESIGNATION, TERMINAL_ROW_MAX, TERMINAL_SPACING_MAX, terminal_designation,
};
use crate::shell::typed::Field;
use crate::shell::whole::Area;
use crate::shell::{Outcome, failed, string_param};
use crate::strings;
use crate::strings::Key;
use crate::tools::{
    BlackBoxTool, BoxTarget, ExchangeTool, PartChoice, PendingTerminal, Picker, PickerMode, PlaceTarget,
    PlaceTool, PortsOf,
};
use ew_api::PotentialType;
use ew_api::output::{CatalogueSymbol, PlaceCatalogue, SymbolShape, Uuid};
use ew_api::symbols::Ident;
use ew_api::symbols::schema::LibDocument;
use serde_json::{Map, Value};
use std::sync::Arc;

impl Area<State> {
    // -----------------------------------------------------------------------------------------------------------
    // Arming

    /// The catalogue strip named by `param`: its ID, or its tag as the page prints it.
    pub(in crate::shell::schematic) fn catalogue_strip(cat: &PlaceCatalogue, param: &str) -> Option<usize> {
        cat.strips
            .iter()
            .position(|st| st.id.to_string() == param)
            .or_else(|| cat.strips.iter().position(|st| st.tag == param))
    }

    /// Arms the Place tool (or, in exchange mode, the change-symbol tool) for `pick` of `cat`; `p` holds the
    /// optional `letter`, `strip` and `designation`. A part's template function arms **part-first**:
    /// the starter symbol and every FnDef the part's template needs are
    /// embedded in one host commit before the tool arms; an FnDef neither the project nor the starter library holds
    /// fails the pick by name and arms nothing.
    /// The tag a new strip (`aspect` `strip`) or cable (`cable`) with letter `letter` would take from its first terminal,
    /// core or bus line on the page on show: its numbering format (`Session::numbering_format`) with the lowest counter
    /// no device of that letter prints on the page (FR-NUM-007 fills gaps). `None` off a schematic page (a cable: and a
    /// bus layout), or on a folio that is not a whole number, where the scheme's `{page}` is not the folio as
    /// written.
    pub(in crate::shell::schematic) fn tag_example(&self, aspect: &str, letter: &str) -> Option<String> {
        self.tag_example_except(aspect, letter, None)
    }

    /// [`Self::tag_example`] with the device `except` left out: a cable the same step removes (a bus line's
    /// cable replaced), whose tag the numbering gives again.
    pub(in crate::shell::schematic) fn tag_example_except(
        &self,
        aspect: &str,
        letter: &str,
        except: Option<Uuid>,
    ) -> Option<String> {
        let row = self.page_rows().get(self.page_index())?;
        let numbered_here = match row.kind {
            ew_api::PageType::MultiLine | ew_api::PageType::SingleLine => true,
            ew_api::PageType::BusTopology => aspect == "cable",
            _ => false,
        };
        if !numbered_here || row.folio.is_empty() || !row.folio.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let session = &self.project.as_ref()?.session;
        // The format the scheme gives it (`-101X1` under `{page}{letter}{counter}`, a strip's `-X1011`
        // under the strip rule `{letter}{page}{counter}`); a format with another token gives no example.
        let format = session
            .numbering_format(aspect, letter)
            .replace("{letter}", letter)
            .replace("{page}", &row.folio);
        if format.replace("{counter}", "").contains('{') {
            return None;
        }
        let q = session.query();
        let taken: std::collections::BTreeSet<String> = q
            .devices()
            .iter()
            .filter(|(id, d)| d.tag.letter.as_str() == letter && Some(id.as_uuid()) != except)
            .filter_map(|(id, _)| session.device_tag(id.as_uuid()))
            .collect();
        // Bounded: at most one candidate per printed tag is taken.
        (1..=taken.len() + 1)
            .map(|c| format!("-{}", format.replace("{counter}", &c.to_string())))
            .find(|t| !taken.contains(t))
    }

    /// A refusal whose text names action `action`'s first key: the first of `keys` formatted with it, or the second
    /// when the action has no key.
    fn refused_with_key(&self, keys: (Key<'_>, Key<'_>), action: &str) -> Outcome {
        Outcome::Failed {
            message: text_with_key(keys, &crate::command_bar::key_of(self, action)),
        }
    }

    /// Arms the black box tool with a device on a bus-topology page drawn with its bus symbol `shape`, one click
    /// (`bus.place_ports`, doc 10 §2.7): `of` the device, or the part of a new one (whose closure travels in the
    /// placement), `interfaces` its part's interfaces (whose port functions' definitions travel in it).
    pub(in crate::shell) fn arm_ports(
        &mut self,
        cat: &PlaceCatalogue,
        of: PortsOf,
        interfaces: &[ew_api::output::CatalogueInterface],
        shape: ew_api::output::BusSymbolShape,
    ) -> Outcome {
        let project = or_return!(crate::shell::gated(&self.project));
        let Some(row) = cat.bus_symbol() else {
            return Outcome::refused(key!("reason-unknown-symbol"));
        };
        let Some(copy) = row.copy.or_else(|| project.session.starter_symbol_copy(&row.key)) else {
            return Outcome::refused(key!("reason-unknown-symbol"));
        };
        let part = match &of {
            PortsOf::Part { choice, .. } => Some(choice.copy()),
            PortsOf::Device { .. } => None,
        };
        let mut copies = match embedding(&project.session, &row.key, part) {
            Ok(copies) => copies,
            Err(out) => return out,
        };
        let fndefs: Vec<ew_api::output::Uuid> = interfaces.iter().map(|i| i.fndef).collect();
        for doc in project.session.port_fndef_copies(&fndefs) {
            if !copies.iter().any(|c| c["id"] == doc["id"]) {
                copies.push(doc);
            }
        }
        self.tools.picker = None;
        self.activate_tool(Box::new(
            BlackBoxTool::new(copy.to_string(), BoxTarget::Ports { of, shape }).with_copies(copies),
        ));
        Outcome::Done
    }

    /// Arms the black box tool with the bus symbol of the part `choice` of `cat`, for a new device of it with the
    /// letter `letter` (else the part's, else the black-box symbol's).
    pub(in crate::shell) fn arm_part_ports(
        &mut self,
        cat: &PlaceCatalogue,
        choice: PartChoice,
        letter: Option<String>,
    ) -> Outcome {
        let Some(part) = cat.parts.iter().find(|r| r.copy == choice.copy()) else {
            return Outcome::refused(key!("reason-unknown-symbol"));
        };
        let Some(letter) = letter.or_else(|| words(part.letter.as_ref())).or_else(|| {
            cat.symbols
                .iter()
                .find(|r| r.black_box)
                .and_then(|r| words(r.letter.as_ref()))
        }) else {
            return Outcome::refused(key!("reason-letter-needed"));
        };
        let Some(shape) = part.bus_symbol.clone() else {
            return Outcome::refused(key!("reason-unknown-symbol"));
        };
        self.arm_ports(cat, PortsOf::Part { choice, letter }, &part.interfaces, shape)
    }

    /// Arms the tool that places entry `template` of the part `choice` as a new device with the letter `letter`, else
    /// the symbol's: "A new station" of Put a station on this page, which asked already.
    pub(in crate::shell) fn arm_part(
        &mut self,
        choice: PartChoice,
        template: u16,
        letter: Option<String>,
    ) -> Outcome {
        let Some(cat) = self.catalogue() else {
            return Outcome::refused(key!("reason-no-catalogue"));
        };
        let Some(pick) = Pick::entry(&cat, choice, template) else {
            return Outcome::refused(key!("reason-unknown-symbol"));
        };
        let params = letter.map(|l| ("letter".to_owned(), Value::String(l)));
        self.tools.picker = None;
        self.arm(cat, pick, &params.into_iter().collect())
    }

    /// The catalogue row `row`, whose placement embeds `copies`, as the page in front takes it: itself, or, for a symbol
    /// drawn on another connection grid, its copy drawn on the page's grid, which travels among `copies` in the place of
    /// the symbol. Whatever names the symbol asks this, so none is refused for the grid it was drawn on. Nothing is
    /// committed here: the project holds the copy once a placement does.
    fn row_on_page(
        &mut self,
        mut row: CatalogueSymbol,
        mut copies: Vec<Value>,
    ) -> Result<(CatalogueSymbol, Vec<Value>), Outcome> {
        let Some([_, page]) = row.grid_mismatch.take() else {
            return Ok((row, copies));
        };
        let internal = |why: String| Outcome::Failed { message: why };
        let (docs, copy) = self
            .symbol_on_page_grid(&row.key, page)
            .map_err(|why| internal(crate::strings::render(&why)))?;
        if let Some(drawn) = row.copy.replace(copy) {
            copies.retain(|c| c["id"] != drawn.to_string());
        }
        for doc in &docs {
            if let LibDocument::Symbol(symbol) = doc {
                // The Place tool floats it before the project holds it.
                self.cached_shape(copy.to_string(), |s| s.symbol_copy_shape(symbol));
            }
        }
        let docs: Result<Vec<Value>, _> = docs.iter().map(serde_json::to_value).collect();
        crate::shell::copies::extend_copies(&mut copies, docs.map_err(|e| internal(e.to_string()))?);
        Ok((row, copies))
    }

    pub(in crate::shell::schematic) fn arm(
        &mut self,
        cat: Arc<PlaceCatalogue>,
        pick: Pick,
        p: &Map<String, Value>,
    ) -> Outcome {
        let letter_param = match string_param(p, "letter") {
            Ok(v) => v.map(str::to_owned),
            Err(e) => return e,
        };
        // The part chosen, and its row in the catalogue.
        let chosen = match &pick {
            Pick::PartFn(choice, _) | Pick::PartSymbol(choice, _) => {
                let Some(pi) = cat.parts.iter().position(|r| r.copy == choice.copy()) else {
                    return Outcome::refused(key!("reason-unknown-symbol"));
                };
                Some((pi, choice.clone()))
            }
            _ => None,
        };
        // A station or module of this part that the project has and that no page of this page's kind draws yet comes
        // first (Device ▸ Place must not make a second, empty CPU beside the one drawn with its cards, nor a second
        // remote I/O head beside the one on the bus page): Put -1A1 here, or a new one. On an electrical page the
        // device browser asks; its "A new station" places the part by `arm_part`, which does not ask again.
        if let Some((pi, choice)) = &chosen
            && self.mode == crate::shell::Mode::Gui
        {
            let part = &cat.parts[*pi];
            let template = match &pick {
                Pick::PartFn(_, fi) => Some(part.functions[*fi].index),
                _ => None,
            };
            let asks = !part.interfaces.is_empty() || (self.tools.picker.is_some() && template.is_some());
            if asks && !self.stations_off_page(Some(part.copy)).is_empty() {
                let template = template.unwrap_or_default();
                self.tools.picker = None;
                return self.ask_put_station(Some((choice.clone(), letter_param, template)));
            }
        }
        // On a bus-topology page a part with bus interfaces is placed with its bus symbol, every interface with its
        // sockets (doc 10 §2.7): a station as a switch or a drive, its supply pins left to its place on a schematic
        // page.
        if let Some((pi, choice)) = &chosen
            && !cat.parts[*pi].interfaces.is_empty()
        {
            return self.arm_part_ports(&cat, choice.clone(), letter_param);
        }
        let mut box_cps: Option<Vec<(u16, String)>> = None;
        let part_row = chosen.as_ref().map(|(pi, _)| &cat.parts[*pi]);
        let part_copy = part_row.map(|r| r.copy);
        // The letter of where the part is listed, which a device placed from it takes, as EW-RDS-003 asks.
        let part_letter = part_row.and_then(|r| words(r.letter.as_ref()));
        let mut part_cps: Vec<(u16, String)> = Vec::new();
        let mut part_outputs: Vec<u16> = Vec::new();
        let mut part_carries: Vec<(u16, PotentialType)> = Vec::new();
        let mut part_layout = None;
        // The template entry the symbol draws; `None`: the symbol was chosen for the part.
        let mut entry = None;
        let row_index = match (&pick, &chosen) {
            (Pick::PartFn(_, fi), Some((pi, _))) => {
                let f = &cat.parts[*pi].functions[*fi];
                entry = Some(f.index);
                // The CPs come from the part's `cp_pattern`, which the catalogue lists whether or not the FnDef is
                // embedded yet; `f.black_box` is false until it is (the first black box of a project arms through
                // the starter symbol row instead), so the CPs are kept apart from that test (row 4).
                part_cps = f.cps.clone();
                part_outputs = f.outputs.clone();
                part_carries.clone_from(&f.carries);
                part_layout.clone_from(&f.layout);
                let Some(key) = &f.symbol else {
                    return Outcome::refused(key!("reason-no-symbol-for-function"));
                };
                let Some(i) = cat.symbols.iter().position(|s| s.key == *key) else {
                    return Outcome::refused(key!("reason-no-symbol-for-function"));
                };
                // A black-box entry is a box drawn by the frame (`PlaceCatalogue::drawn_as_box`).
                if cat.drawn_as_box(*pi, *fi) {
                    box_cps = Some(f.cps.clone());
                }
                i
            }
            // With PartSymbol the device carries the part; its one function is the symbol's (`from_part` entry 0).
            (
                Pick::Symbol(i)
                | Pick::Function(_, i)
                | Pick::Join(_, i)
                | Pick::PartFn(_, i)
                | Pick::PartSymbol(_, i),
                _,
            ) => *i,
        };
        let part = chosen.map(|(_, choice)| (choice, entry));
        let row = cat.symbols[row_index].clone();
        if !row.allowed {
            return Outcome::refused(key!("reason-rep-type-not-allowed"));
        }
        // A black box (a black-box symbol, or a template function that is one) arms the black box tool;
        // `tool.black_box` arms nothing else.
        let is_box = row.black_box || box_cps.is_some();
        // The refusals name the way out with its key from the keymap, or without the parenthesis when unbound.
        if self.tools.black_box_pick && !is_box {
            return self.refused_with_key(super::NOT_BLACK_BOX, "tool.place");
        }
        // An unplaced black-box function (a station placed first on a bus-topology page keeps its supply pins for a
        // schematic page) is drawn by the black box tool as another representation of it.
        if let (true, Pick::Function(function, _)) = (is_box, &pick)
            && self.project.is_some()
            && let Ok(id) = function.parse::<Uuid>()
        {
            return self.arm_unplaced_box(&row, function, id);
        }
        if is_box && matches!(pick, Pick::Function(..) | Pick::Join(..)) {
            return self.refused_with_key(super::BLACK_BOX_TOOL, "tool.black_box");
        }
        // What the project lacks travels in the placement itself, so that placing from the picker is one undo
        // step and the recorded command replays without a library: a starter symbol with its FnDef and, for a part's
        // template function (part-first), every FnDef the part's
        // template needs and a library part's closure. The tool names a starter symbol by the copy ID its embedding
        // gives it.
        let (row, copies) = match self.row_embedded(row, part_copy) {
            Ok(r) => r,
            Err(out) => return out,
        };
        if is_box {
            return self.arm_black_box(
                &row,
                part,
                letter_param,
                part_letter,
                part_copy,
                part_cps,
                part_outputs,
                part_layout,
                copies,
            );
        }
        let Some(shape) = self.row_shape(&row) else {
            return Outcome::refused(key!("reason-unknown-symbol"));
        };
        // The ghost's pins named as the device will name them: a part's template entry renames the symbol's own
        // designations (a contactor's main contact draws the normally open contact 13-14 as its pins 1 and 2), and an
        // unplaced function has its own; the wire proposals named "13" where the page then printed "-102K1:1".
        let names = match &pick {
            Pick::PartFn(..) => part_cps.clone(),
            Pick::Function(function, _) => match (function.parse::<Uuid>(), self.project_session()) {
                (Ok(id), Some(session)) => session.function_cp_list(id),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        // What the pins carry, as their part or their function says it: a person's own part says what its symbol
        // does not. A function the project has says it itself, the free one a join fills included.
        let existing = match &pick {
            Pick::Function(function, _) => Some(function),
            Pick::Join(j, _) => j.slots.first(),
            _ => None,
        };
        let carries = match &pick {
            Pick::PartFn(..) => part_carries,
            Pick::PartSymbol(choice, _) => carried_by_part(&cat, choice.copy(), &row),
            _ => match (
                existing.and_then(|f| f.parse::<Uuid>().ok()),
                self.project_session(),
            ) {
                (Some(id), Some(session)) => session.function_cp_carries(id),
                _ => Vec::new(),
            },
        };
        let shape = pins_told(shape, &names, &carries);
        // A terminal: a terminal symbol (a PE terminal's category `TerminalEarth` counts too), or any symbol or
        // part given a strip or a designation. A part-first terminal joins the strip and carries its part (G-PP
        // finding 2: the part route ignored `strip` and `designation` and made a free device).
        let terminal = row.terminal
            || p.contains_key("strip")
            || TERMINAL_DESIGNATION.iter().any(|k| p.contains_key(*k));
        // A terminal part of several levels is placed as a block of as many symbols, one per level.
        let levels = part_copy
            .and_then(|c| cat.parts.iter().find(|r| r.copy == c))
            .map_or(1, |r| r.levels);
        let target = match (pick, part) {
            (Pick::Function(function, _), _) => PlaceTarget::Function { function },
            (Pick::Join(j, _), _) => PlaceTarget::Join {
                device: j.device,
                tag: j.tag,
                slots: j.slots,
            },
            (_, Some((choice, entry))) if !terminal => {
                // Its symbol's function may be another than its main one: a valve's coil is no actuator.
                let Some(letter) = letter_param
                    .or(part_letter)
                    .or_else(|| words(row.letter.as_ref()))
                else {
                    return Outcome::refused(key!("reason-letter-needed"));
                };
                PlaceTarget::Part {
                    choice,
                    template: entry.unwrap_or(0),
                    letter,
                }
            }
            (_, part) if terminal => match self.terminal_target(cat, row.key, part, p) {
                Ok(target) => target,
                Err(out) => return out,
            },
            _ => {
                let Some(letter) = letter_param.or_else(|| words(row.letter.as_ref())) else {
                    return Outcome::refused(key!("reason-letter-needed"));
                };
                PlaceTarget::NewDevice { letter }
            }
        };
        self.arm_place_tool(shape, target, p, copies, levels)
    }

    /// A symbol row as a placement on the page in front names it, by the copy its embedding gives it
    /// ([`Self::row_on_page`]), and the library documents the placement embeds for it and the part `part`.
    pub(in crate::shell::schematic) fn row_embedded(
        &mut self,
        mut row: CatalogueSymbol,
        part: Option<Uuid>,
    ) -> Result<(CatalogueSymbol, Vec<Value>), Outcome> {
        let Some(project) = &self.project else {
            return Ok((row, Vec::new()));
        };
        let copies = embedding(&project.session, &row.key, part)?;
        row.copy = row.copy.or_else(|| project.session.starter_symbol_copy(&row.key));
        self.row_on_page(row, copies)
    }

    /// Arms the Place tool with `shape` for `target`: its autoconnect hints, the Join chooser where the symbol's FnDef
    /// can be an auxiliary function, a Terminal… row's count, levels and spacing (a terminal part of `part_levels`
    /// levels lays blocks of that many); a part's function that a device of the part has unplaced fills that device.
    fn arm_place_tool(
        &mut self,
        shape: Arc<SymbolShape>,
        target: PlaceTarget,
        p: &Map<String, Value>,
        copies: Vec<Value>,
        part_levels: u8,
    ) -> Outcome {
        self.tools.picker = None;
        let autoconnect = self.page_autoconnects();
        // J offers the Join chooser while the symbol's FnDef can be an auxiliary function.
        let joinable = self
            .project
            .as_ref()
            .is_some_and(|p| p.session.auxiliary_fndef(shape.fndef));
        // A part's function that a device of the part has unplaced fills that device.
        let slot = match &target {
            PlaceTarget::Part { choice, template, .. } => Some((choice.clone(), *template)),
            _ => None,
        };
        // A terminal row of Terminal… (`count` blocks of `levels`): one click lays them all; a terminal part of several
        // levels is a block of its levels wherever it is placed from.
        let (blocks, levels) = match &target {
            PlaceTarget::Terminal { .. } => {
                let given = p.get("levels").and_then(Value::as_u64);
                let given = given.and_then(|l| u8::try_from(l).ok()).unwrap_or(1);
                let blocks = p.get("count").and_then(Value::as_u64).unwrap_or(1);
                let levels = Some(part_levels).filter(|l| *l > 1).unwrap_or(given).max(1);
                (blocks, levels)
            }
            _ => (1, 1),
        };
        // At least one block: a part's pins may carry more levels than one click lays terminals.
        let most = (TERMINAL_ROW_MAX / u32::from(levels)).max(1);
        let row = u32::try_from(blocks).unwrap_or(1).clamp(1, most) * u32::from(levels);
        self.tools.row_levels = levels;
        // The names Terminal… gave for the terminals after the first.
        let names = (p.get("names").and_then(Value::as_array).into_iter().flatten())
            .filter_map(|n| n.as_str().map(str::to_owned))
            .collect();
        // The spacing Terminal… gave; else a strip drawn on the page keeps its pitch; else a pick's step.
        let pitch = match &target {
            PlaceTarget::Terminal { strip, .. } => self.strip_pitch(strip),
            _ => None,
        };
        let spacing = p
            .get("spacing")
            .and_then(Value::as_u64)
            .and_then(|s| u32::try_from(s).ok())
            .or(pitch)
            .unwrap_or_else(|| self.terminal_spacing())
            .clamp(1, TERMINAL_SPACING_MAX);
        self.activate_tool(Box::new(
            PlaceTool::new(shape, target)
                .with_autoconnect(autoconnect)
                .with_joinable(joinable)
                .with_copies(copies)
                .with_row(row)
                .with_names(names)
                .with_spacing(spacing),
        ));
        if let Some((choice, template)) = slot {
            self.join_template_slot(&choice, template);
        }
        Outcome::Done
    }

    /// Arms the black box tool for an unplaced black-box function (a station placed first on a bus-topology page keeps
    /// its supply pins for a schematic page): another representation of it, a valve terminal's positions on a fluid
    /// page, a plug's pins down its two sides; placed by Place, it says that it is drawn as a box.
    fn arm_unplaced_box(&mut self, row: &CatalogueSymbol, function: &str, id: Uuid) -> Outcome {
        let project = or_return!(crate::shell::gated(&self.project));
        let cps = project.session.function_cp_list(id);
        let Some(copy) = row.copy.or_else(|| project.session.starter_symbol_copy(&row.key)) else {
            return Outcome::refused(key!("reason-unknown-symbol"));
        };
        let target = BoxTarget::Function {
            function: function.to_owned(),
            cps,
        };
        // A valve terminal made as a station, drawn on a fluid page: as its positions, one click.
        let fluid = self
            .page_rows()
            .get(self.page_index())
            .is_some_and(|r| r.kind == ew_api::PageType::Fluid);
        let terminal = project.session.terminal_of_main(id);
        let slots = terminal
            .filter(|_| fluid)
            .and_then(|t| u16::try_from(project.session.terminal_positions(t).len()).ok());
        // A multipin terminal's main function elsewhere is its plug: its pins down its two sides, one click.
        let pins = !fluid && terminal.is_some_and(|t| project.session.terminal_plug(t).is_some());
        // Drawn as its positions, its valves and its supply stand in it with their symbols.
        let mut copies = match (slots, self.canvas()) {
            (Some(_), Some(c)) => project
                .session
                .cell_copies(terminal, &[], Some(c.page().tables.page)),
            _ => Vec::new(),
        };
        // The frame, where the project holds none yet (a station drawn so far only with its bus symbol).
        if row.copy.is_none() {
            match embedding(&project.session, &row.key, None) {
                Ok(frame) => {
                    for f in frame {
                        if !copies.iter().any(|c| c["id"] == f["id"]) {
                            copies.push(f);
                        }
                    }
                }
                Err(out) => return out,
            }
        }
        // Placed by Place, not by the Black box tool, it says at once that it is drawn as a box and how.
        let drawn_as_box = !self.tools.black_box_pick
            && self
                .tools
                .picker
                .as_ref()
                .is_none_or(|picker| picker.mode != PickerMode::BlackBox);
        let tag = {
            let q = project.session.query();
            function
                .parse()
                .ok()
                .and_then(|f| q.functions().get(f))
                .and_then(|f| f.device)
                .and_then(|d| project.session.device_tag(d.as_uuid()))
        };
        self.tools.picker = None;
        let tool = BlackBoxTool::new(copy.to_string(), target)
            .with_copies(copies)
            .with_slots(slots)
            .with_pins(pins)
            .with_drawn_as_box(drawn_as_box);
        let one_click = tool.one_click();
        self.activate_tool(Box::new(tool));
        if drawn_as_box
            && slots.is_none()
            && !pins
            && let Some(tag) = tag
        {
            self.notify(drawn_as_box_words(&tag, one_click), false);
        }
        Outcome::Done
    }

    /// Arms the black box tool for a black-box row: a part's template function as the part's box, else a new device's
    /// box; on a fluid page a valve terminal as its positions; a part drawn as a box says so.
    #[allow(clippy::too_many_arguments)]
    fn arm_black_box(
        &mut self,
        row: &CatalogueSymbol,
        part: Option<(PartChoice, Option<u16>)>,
        letter_param: Option<String>,
        part_letter: Option<String>,
        part_copy: Option<Uuid>,
        part_cps: Vec<(u16, String)>,
        part_outputs: Vec<u16>,
        part_layout: Option<ew_api::part_box::PartBox>,
        copies: Vec<Value>,
    ) -> Outcome {
        let Some(copy) = row.copy else {
            return Outcome::refused(key!("reason-unknown-symbol"));
        };
        // A part without a symbol of its own that the Place tool places, not the Black box tool, is drawn as a
        // box: the hint says so.
        let drawn_as_box = part.is_some()
            && !self.tools.black_box_pick
            && self
                .tools
                .picker
                .as_ref()
                .is_none_or(|picker| picker.mode != PickerMode::BlackBox);
        let named = part.as_ref().map(|(choice, _)| choice.number().to_owned());
        let target = match part {
            Some((choice, entry)) => {
                let Some(letter) = letter_param
                    .or(part_letter)
                    .or_else(|| words(row.letter.as_ref()))
                else {
                    return Outcome::refused(key!("reason-letter-needed"));
                };
                // A PLC card without a device box of its own is laid out as a card (doc 10 §3.6).
                let card = part_copy
                    .zip(self.project_session())
                    .map(|(copy, s)| s.part_card_pins(copy, &part_cps));
                BoxTarget::Part {
                    choice,
                    template: entry.unwrap_or(0),
                    letter,
                    cps: part_cps,
                    outputs: part_outputs,
                    layout: part_layout,
                    card,
                }
            }
            None => {
                let Some(letter) = letter_param.or_else(|| words(row.letter.as_ref())) else {
                    return Outcome::refused(key!("reason-letter-needed"));
                };
                BoxTarget::NewDevice { letter }
            }
        };
        self.tools.picker = None;
        // On a bus-topology page the frame draws a topology box (a device with its sockets, doc 10 §2.7).
        let rep_type = (row.rep_type == "topology").then(|| row.rep_type.clone());
        // On a fluid page a valve terminal is drawn as its positions, one click.
        let fluid = self
            .page_rows()
            .get(self.page_index())
            .is_some_and(|r| r.kind == ew_api::PageType::Fluid);
        let slots = part_copy
            .filter(|_| fluid)
            .and_then(|p| self.project.as_ref()?.session.part_positions(p));
        // A terminal's part made in a range asks its count on the tool options card, from its part's count.
        let range = part_copy.and_then(|p| {
            let session = &self.project.as_ref()?.session;
            session.part_range(p).zip(session.part_positions(p))
        });
        // Drawn as its positions, its supply ports stand in its left end.
        let mut copies = copies;
        if let (Some(_), Some(project), Some(c)) = (slots, &self.project, self.canvas()) {
            let cells = project.session.cell_copies(None, &[], Some(c.page().tables.page));
            crate::shell::copies::extend_copies(&mut copies, cells);
        }
        let tool = BlackBoxTool::new(copy.to_string(), target)
            .with_copies(copies)
            .with_rep_type(rep_type)
            .with_slots(slots)
            .with_range(range)
            .with_drawn_as_box(drawn_as_box);
        let one_click = tool.one_click();
        self.activate_tool(Box::new(tool));
        // The hint alone went unread: the first click came before it.
        if drawn_as_box
            && slots.is_none()
            && let Some(number) = named
        {
            self.notify(drawn_as_box_words(&number, one_click), false);
        }
        Outcome::Done
    }

    /// The target of a terminal placement: its strip (a new one when the project has none and the picker chose it, or
    /// the picker's strip chooser, for the catalogue's symbol `symbol`, when none is named) and its designation; `Err`
    /// the outcome the placement ends with
    /// instead (a refusal, or the strip chooser opened).
    fn terminal_target(
        &mut self,
        cat: Arc<PlaceCatalogue>,
        symbol: String,
        part: Option<(PartChoice, Option<u16>)>,
        p: &Map<String, Value>,
    ) -> Result<PlaceTarget, Outcome> {
        let mut strip = string_param(p, "strip")?.map(str::to_owned);
        // Without a strip in the project a terminal has nowhere to go: a direct `place.pick` refuses. Chosen
        // in the picker (the window's path) it goes on a new strip, made as Terminal…'s new strip is (no
        // empty strip chooser stands between Place and the page).
        if cat.strips.is_empty() && (strip.is_some() || self.tools.picker.is_none()) {
            return Err(Outcome::refused(key!("reason-no-strip")));
        }
        let mut cat = cat;
        if cat.strips.is_empty() {
            let made = self.act_strip_new(&Map::new());
            if made != Outcome::Done {
                return Err(made);
            }
            strip.clone_from(&self.tools.last_primary);
            // Its toast says what happens now, not the Terminal… way strip.new's names.
            self.notify(
                strings::text(key!("toast-strip-new-for-terminal")).to_owned(),
                false,
            );
            match self.catalogue() {
                Some(fresh) => cat = fresh,
                None => return Err(Outcome::refused(key!("reason-no-catalogue"))),
            }
        }
        let strip = strip.as_deref();
        // Without a strip the picker asks for one: its strip chooser.
        let Some(strip) = strip else {
            let Some(folio) = self.current_folio().map(str::to_owned) else {
                return Err(Outcome::refused(key!("reason-no-page")));
            };
            let pending = PendingTerminal {
                symbol,
                params: p.clone(),
                part,
            };
            self.palette = None;
            self.tools.picker = Some(Picker::strips(&folio, Arc::clone(&cat), pending));
            return Err(Outcome::Done);
        };
        // An unknown strip name says which strips there are (G-PP finding 9): a new strip's
        // `-X??` takes its counter with its first terminal, so the name the toast gave may have changed.
        let Some(i) = Self::catalogue_strip(&cat, strip) else {
            let tags: Vec<&str> = cat.strips.iter().map(|st| st.tag.as_str()).collect();
            return Err(failed(key!("error-unknown-strip"), &[strip, &tags.join(", ")]));
        };
        let st = &cat.strips[i];
        let designation = match terminal_designation(p) {
            Ok(Some(d)) => d.to_owned(),
            Ok(None) => st.next_designation.clone(),
            Err(e) => return Err(e),
        };
        Ok(PlaceTarget::Terminal {
            strip: st.id.to_string(),
            strip_tag: st.tag.clone(),
            designation,
            part: part.map(|(choice, _)| choice),
        })
    }

    /// Arms the change-symbol tool for the representation the picker was opened for and symbol row `i`.
    pub(super) fn arm_exchange(&mut self, cat: Arc<PlaceCatalogue>, i: usize) -> Outcome {
        let Some(rep) = self.tools.exchange_rep else {
            return Outcome::refused(key!("reason-one-rep"));
        };
        // A symbol the project lacks travels in the exchange itself (one undo step).
        let (row, copies) = or_return!(self.row_embedded(cat.symbols[i].clone(), None));
        let Some(shape) = self.row_shape(&row) else {
            return Outcome::refused(key!("reason-unknown-symbol"));
        };
        // The FnDef the representation's current symbol draws.
        let old = self
            .canvas()
            .and_then(|c| c.page().tables.reps.iter().find(|r| r.id == rep.0).cloned());
        let Some(old) = old else {
            return Outcome::refused(key!("reason-one-rep"));
        };
        // The shape of the representation's current symbol: the function CPs it draws and their designations.
        let old_symbol = old.symbol;
        let current = self.cached_shape(old_symbol.to_string(), |s| s.symbol_shape(old_symbol));
        self.tools.picker = None;
        self.tools.exchange_rep = None;
        let Some(tool) = self.with_tool(|_, cx| {
            ExchangeTool::new(rep, Arc::clone(&shape), current.as_deref(), cx).with_copies(copies)
        }) else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let overlay = tool.overlay();
        self.activate_tool(Box::new(tool));
        self.tools.overlay = overlay;
        Outcome::Done
    }

    /// The tool options card's Positions field while a valve terminal's part made in a range hangs on the pointer
    /// (doc 11 §3.2 rule 2); `None` otherwise.
    pub fn positions_card(&self) -> Option<crate::tools::PositionsCard> {
        let any = self.tools.tool.as_any()?;
        any.downcast_ref::<crate::tools::BlackBoxTool>()?.positions_card()
    }

    /// `fluid.positions {text}`: the count typed into the Positions field while a valve terminal's part made in a range
    /// hangs on the pointer; the box drawn as positions follows it. A count outside the part's range, or no whole
    /// number, stays in the field with the sentence under it, and is refused in those words, said there alone.
    pub(crate) fn act_fluid_positions(&mut self, p: &Map<String, Value>) -> Outcome {
        let text = match string_param(p, "text") {
            Ok(Some(t)) => t.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["text"]),
            Err(e) => return e,
        };
        let tool = self
            .tools
            .tool
            .as_any_mut()
            .and_then(|a| a.downcast_mut::<crate::tools::BlackBoxTool>())
            .filter(|t| t.positions_card().is_some());
        let Some(tool) = tool else {
            // The field goes with the tool: say where the count of a placed one is changed (doc 11 §3.2 rule 3).
            return match self.selected_ranged_terminal() {
                Some(tag) => failed(key!("error-positions-placed"), &[&tag]),
                None => Outcome::refused(key!("reason-no-positions-field")),
            };
        };
        let set = tool.set_positions(&text);
        self.tool_takes_typed();
        self.forget_typed(|f| *f == Field::Positions);
        let Err(why) = set else {
            return Outcome::Done;
        };
        let name = strings::text(key!("tool-positions-field"));
        self.hold_refused(Field::Positions, &text, name, why.clone());
        self.said_at(crate::shell::said::Said::ToolField);
        Outcome::Failed { message: why }
    }

    /// The tag of the one selected device that is a valve terminal of a part made in a range of positions.
    fn selected_ranged_terminal(&self) -> Option<String> {
        let [id] = self.selected_devices()[..] else {
            return None;
        };
        let view = self.project_session()?.rack_view(id)?;
        view.count?.range.map(|_| view.tag)
    }
}

/// What the toast says of the part `name` drawn as a box because it has no symbol of its own: placed by one click where
/// its pins give its box (`one_click`), else by its two corners.
/// A catalogue row's letter as the text a tool's target holds, beside a letter a script gives as text.
fn words(letter: Option<&Ident>) -> Option<String> {
    letter.map(ToString::to_string)
}

fn drawn_as_box_words(name: &str, one_click: bool) -> String {
    let key = if one_click {
        key!("toast-drawn-as-box-click")
    } else {
        key!("toast-drawn-as-box")
    };
    strings::format(key, &[name])
}

/// What the part `part` says the pins carry of its function that the symbol row `row` draws, for a placement that
/// chooses the symbol beside the part.
pub(in crate::shell::schematic) fn carried_by_part(
    cat: &PlaceCatalogue,
    part: Uuid,
    row: &CatalogueSymbol,
) -> Vec<(u16, PotentialType)> {
    let functions = cat.parts.iter().find(|r| r.copy == part).map(|r| &r.functions);
    let drawn = functions.and_then(|f| f.iter().find(|f| f.fndef_key == row.fndef_key));
    drawn.map(|f| f.carries.clone()).unwrap_or_default()
}

/// `shape` with what the device says of the function CP each CP draws: its name of it, from `names` (function CP index,
/// designation; `FunctionCps`' rule, which a part's template entry gives as `CatalogueTemplateFn::cps`), the one name a
/// pin has for a person, which the page prints, the toasts, the Messages and the navigators say; and what it carries,
/// from `carries`. A CP that neither lists keeps the symbol's own.
pub(in crate::shell::schematic) fn pins_told(
    mut shape: Arc<SymbolShape>,
    names: &[(u16, String)],
    carries: &[(u16, PotentialType)],
) -> Arc<SymbolShape> {
    if names.is_empty() && carries.is_empty() {
        return shape;
    }
    for cp in &mut Arc::make_mut(&mut shape).cps {
        if let Some((_, d)) = names.iter().find(|(i, d)| *i == cp.fn_cp && !d.is_empty()) {
            cp.designation.clone_from(d);
        }
        if let Some((_, c)) = carries.iter().find(|(i, _)| *i == cp.fn_cp) {
            cp.carries = Some(c.clone());
        }
    }
    shape
}
