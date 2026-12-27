// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Terminals and strips placed on a page: New terminal strip (`strip.new`), Terminal… (`tool.place_terminal`: its
//! form, its proposal of a part, the row of terminals one click places and its spacing), the strip tag the Place tool
//! shows while it places terminals, and the words of a terminal placed.
//!
//! Not here: arming the Place tool and the picker are in `shell/schematic/editing.rs`; the Strips editor (a strip's terminals in
//! a table) in `shell/schematic/strip_editor.rs`.

use std::sync::Arc;

use ew_api::commands::{CreateDevice, JoinDevice, KindName, SetFields};
use ew_api::output::{
    CataloguePart, CatalogueSymbol, CatalogueTemplateFn, Id, PageTables, PlaceCatalogue, PlacedBy, Uuid,
};
use ew_dl::EntityRef;
use serde_json::{Map, Value, json};

use super::State;
use super::editing::{Pick, carried_by_part, pins_told};
use crate::key;
use crate::shell::forms::earth_name;
use crate::shell::supply_rows::typed_names;
use crate::shell::whole::Area;
use crate::shell::{Outcome, failed, flag, string_param};
use crate::strings;
use crate::tools::{CanvasEvent, PartChoice, Picker, PickerMode, PickerRow, PlaceTarget, PlaceTool};
use ew_api::AnyCommand;

/// The names of a terminal's designation in `place.pick` and `picker.choose`: `terminal_designation`, and
/// `designation`, its old name (the old name invited a device tag).
pub(super) const TERMINAL_DESIGNATION: [&str; 2] = ["terminal_designation", "designation"];

/// Terminal…'s Part "No part" (a form sends no empty field).
const NO_PART: &str = "none";

/// The most terminals one click of Terminal…'s Place lays in a row.
pub(super) const TERMINAL_ROW_MAX: u32 = 100;

/// The widest spacing of a terminal row, in grid steps.
pub(super) const TERMINAL_SPACING_MAX: u32 = 8;

/// The terminal designation of `p`: `terminal_designation`, else its old name `designation`.
pub(super) fn terminal_designation(p: &Map<String, Value>) -> Result<Option<&str>, Outcome> {
    match string_param(p, TERMINAL_DESIGNATION[0])? {
        Some(d) => Ok(Some(d)),
        None => string_param(p, TERMINAL_DESIGNATION[1]),
    }
}

/// The page's terminal kinds, Terminal…'s Kind: the terminal symbols a device places that its type allows, the
/// starter's first, each by their names ("Terminal" before "Terminal, protective earth"): so the first of a function
/// is the symbol that draws it where no part names one. Those drawn on another grid than the page's stand behind them
/// and are placed as their copies drawn on it (`row_on_page`).
fn terminal_kinds(cat: &PlaceCatalogue) -> Vec<&CatalogueSymbol> {
    let mut kinds: Vec<&CatalogueSymbol> = cat
        .symbols
        .iter()
        .filter(|s| s.terminal && s.placed_by == PlacedBy::Device && s.allowed)
        .collect();
    kinds.sort_by_key(|s| (s.grid_mismatch.is_some(), !s.starter, &s.name));
    kinds
}

/// The main function of the part `part` (its first where none is marked); `None` without a template.
fn main_piece(part: &CataloguePart) -> Option<&CatalogueTemplateFn> {
    (part.functions.iter().find(|f| f.main)).or(part.functions.first())
}

/// The function definition of the main function of the catalogue's part `i`; `None` without a template.
fn part_fndef(cat: &PlaceCatalogue, i: usize) -> Option<&str> {
    main_piece(cat.parts.get(i)?).map(|f| f.fndef_key.as_str())
}

/// The symbol that draws a terminal of part `part`, as the catalogue answers it for its main function; `None` for a
/// part without a function template.
fn part_symbol(cat: &PlaceCatalogue, part: Uuid) -> Option<usize> {
    let part = cat.parts.iter().find(|r| r.copy == part)?;
    let key = main_piece(part)?.symbol.as_ref()?;
    cat.symbols.iter().position(|s| s.key == *key)
}

/// The catalogue's parts of terminal kind `kind`, by their indices: a part is of a kind when its main function is the
/// function definition the kind's symbol draws (never by its part number).
fn kind_parts<'a>(cat: &'a PlaceCatalogue, kind: &'a CatalogueSymbol) -> impl Iterator<Item = usize> + 'a {
    (0..cat.parts.len()).filter(move |&i| part_fndef(cat, i) == Some(kind.fndef_key.as_str()))
}

/// Terminal…'s Strip "New strip" with the tag it gets: the one typed, else the one the page proposes.
fn new_strip_words(tag: Option<&str>) -> String {
    match tag {
        Some(tag) => strings::format(key!("form-terminal-strip-new"), &[tag]),
        None => strings::text(key!("form-terminal-strip-new-plain")).to_owned(),
    }
}

/// The kind a terminal named PE has: the protective-earth terminal of `kinds`.
fn earth_kind<'a>(kinds: &[&'a CatalogueSymbol]) -> Option<&'a CatalogueSymbol> {
    kinds.iter().find(|k| k.category == "TerminalEarth").copied()
}

/// Terminal…'s choice for the PE of a row, its field `earth`: a protective-earth terminal of its own (the kind's key),
/// or a terminal as the others.
const EARTH_AS_OTHERS: &str = "same";

/// Whether the catalogue's part `i` is a terminal of two levels (its pins carry two), the part Terminal…'s Levels 2
/// proposes.
fn two_level_part(cat: &PlaceCatalogue, i: usize) -> bool {
    cat.parts[i].levels == 2
}

/// A part and its variant (its key) as the one text of Terminal…'s Part: the copy ID, with the key behind it.
pub(in crate::shell) fn part_value(copy: Uuid, variant: Option<&str>) -> String {
    match variant {
        Some(key) => format!("{copy} {key}"),
        None => copy.to_string(),
    }
}

/// The catalogue's part a text of Terminal…'s Part names (a part number, or a [`part_value`]): its index, and the choice
/// of its variant, of its own numbers where it has no such variant any more.
fn named_part(cat: &PlaceCatalogue, value: &str) -> Option<(usize, PartChoice)> {
    let at = |copy: &str| cat.parts.iter().position(|r| r.copy.to_string() == copy);
    let own = at(value).or_else(|| cat.parts.iter().position(|r| r.part_number == value));
    if let Some(i) = own {
        return Some((i, PartChoice::of(&cat.parts[i])));
    }
    let (copy, variant) = value.split_once(' ')?;
    let i = at(copy)?;
    let mut choice = PartChoice::of(&cat.parts[i]);
    let _ = choice.choose(variant);
    Some((i, choice))
}

/// The choice `choice` as a value of Terminal…'s Part; No part without one.
fn choice_value(choice: Option<&PartChoice>) -> String {
    choice.map_or_else(|| NO_PART.to_owned(), |c| part_value(c.copy(), c.variant()))
}

/// Terminal…'s Levels for the part `part` chosen (a [`part_value`], or `none`): a part's levels as its pins carry them, the one
/// choice there is (a part cannot be another number of levels); without a part, one level or a block of two.
fn levels_choices(cat: &PlaceCatalogue, part: &str) -> Vec<(String, String)> {
    let word = |n: u8| match n {
        1 => strings::text(key!("terminal-levels-one")).to_owned(),
        2 => strings::text(key!("terminal-levels-two")).to_owned(),
        n => strings::format(key!("terminal-levels-many"), &[&n.to_string()]),
    };
    let levels = named_part(cat, part).map(|(i, _)| cat.parts[i].levels);
    match levels {
        Some(n) => vec![(n.to_string(), word(n))],
        None => [1, 2].map(|n| (n.to_string(), word(n))).to_vec(),
    }
}

/// Whether the catalogue's part `i` is one Terminal… offers for kind `kind` with `levels` levels: of the kind (a held part
/// without a function template is of any), and of that many levels where the kind has a part of that many
/// (`terminal_part_proposal` offers every part of the kind where none has).
fn part_fits(cat: &PlaceCatalogue, i: usize, kind: &CatalogueSymbol, levels: u8) -> bool {
    let of_kind = part_fndef(cat, i).is_none_or(|f| f == kind.fndef_key);
    let two = levels == 2;
    let any_of_levels = kind_parts(cat, kind).any(|j| two_level_part(cat, j) == two);
    of_kind && (two_level_part(cat, i) == two || !any_of_levels)
}

/// A terminal part in Terminal…'s Part list as the part dialog names it: `<part number> (<maker>) · <description>`,
/// without the parts it lacks; a variant `choice` by its number, its name last.
fn terminal_part_words(cat: &PlaceCatalogue, i: usize, choice: &PartChoice) -> String {
    let part = &cat.parts[i];
    let mut words = choice.ordered_number().to_owned();
    if !part.manufacturer.is_empty() {
        words.push_str(&format!(" ({})", part.manufacturer));
    }
    if !part.description.is_empty() {
        words.push_str(&format!(" \u{b7} {}", part.description));
    }
    choice.label(words)
}

/// Adds the part `value` names to Terminal…'s Part list `options` where it is missing: a strip's held part without a
/// function template, or the variant its last terminal has, which the proposal may name.
fn offer_part(cat: &PlaceCatalogue, options: &mut Vec<(String, String)>, value: &str) {
    if options.iter().any(|(v, _)| v == value) {
        return;
    }
    if let Some((i, choice)) = named_part(cat, value) {
        options.push((value.to_owned(), terminal_part_words(cat, i, &choice)));
    }
}

impl Area<State> {
    /// A valve terminal placed as its positions: the result line `text` with how many positions it has and how
    /// many are empty, then, while another valve terminal of the project is drawn on no fluid page (made as a station
    /// first), that one and how to draw it: the sentences, in their order.
    pub(super) fn terminal_placed_words(
        &self,
        text: String,
        device: Option<Uuid>,
        cells: &[ew_api::output::SlotCell],
    ) -> Vec<String> {
        let empty = cells.iter().filter(|c| c.holder.is_none() && !c.blank).count();
        let (n, e) = (cells.len().to_string(), empty.to_string());
        let placed = strings::without_stop(&text);
        let text = if empty == cells.len() {
            strings::format(key!("toast-placed-positions-empty"), &[placed, &n])
        } else {
            strings::format(key!("toast-placed-positions"), &[placed, &n, &e])
        };
        let undrawn: Vec<String> = self
            .project_session()
            .map(ew_api::Session::undrawn_fluid_terminals)
            .unwrap_or_default()
            .into_iter()
            .filter(|(t, _)| Some(*t) != device)
            .map(|(_, tag)| tag)
            .collect();
        let undrawn = (!undrawn.is_empty())
            .then(|| strings::format(key!("toast-terminal-undrawn"), &[&undrawn.join(", ")]));
        std::iter::once(text).chain(undrawn).collect()
    }

    /// `strip.new {letter?, tag?, dialog?}`: a host commit of `device.create` with the strip aspect. While the
    /// picker's strip chooser is open it lists the new strip, which becomes its current row.
    ///
    /// With `dialog` (the picker's New row) the New terminal strip form opens instead, its Tag field
    /// holding the tag the strip would take from a terminal on the page on show (empty without one); Create sends
    /// `strip.new {tag}`. A `tag` other than that example is frozen in the creating commit (one Undo step), as the
    /// Properties Tag row freezes a typed tag (`-X5` with the sign shown, `X5` without); the example left as it is, or
    /// no tag, keeps the tag derived. A tag another strip of the project prints already is refused in words.
    pub(crate) fn act_strip_new(&mut self, p: &Map<String, Value>) -> Outcome {
        let letter = match string_param(p, "letter") {
            Ok(v) => v.unwrap_or("X").to_owned(),
            Err(e) => return e,
        };
        let tag = match string_param(p, "tag") {
            Ok(v) => v.unwrap_or_default().trim().to_owned(),
            Err(e) => return e,
        };
        let example = self.tag_example("strip", &letter);
        if flag(p, "dialog") {
            return self.open_strip_form(example.as_deref().unwrap_or_default());
        }
        let mut params = json!({"letter": letter, "strip": {}});
        let frozen = !tag.is_empty() && example.as_deref() != Some(tag.as_str());
        if frozen {
            // A tag another strip prints already would make a second strip of that tag: refused, naming it.
            let bare = |t: &str| t.trim_start_matches('-').to_owned();
            let taken = self.catalogue().and_then(|cat| {
                cat.strips
                    .iter()
                    .find(|st| bare(&st.tag) == bare(&tag))
                    .map(|st| st.tag.clone())
            });
            if let Some(taken) = taken {
                return self.strip_form_done(failed(key!("error-strip-tag-taken"), &[&taken]));
            }
            let project = or_return!(crate::shell::gated(&self.project));
            match project.session.parse_field_input("device", "tag.frozen", &tag) {
                Ok(parsed) if !parsed.value.is_null() => params["frozen_tag"] = parsed.value,
                // A sign alone, a line break: refused in words, the form kept open with the text as typed.
                _ => {
                    let such_as = example.clone().unwrap_or_else(|| format!("-{letter}1"));
                    return self.strip_form_done(failed(key!("error-strip-tag"), &[&tag, &such_as]));
                }
            }
        }
        let command = AnyCommand::named::<CreateDevice>(params);
        let out = self.host_commit(&command);
        let out = self.strip_form_done(out);
        if out != Outcome::Done {
            return out;
        }
        // The strip draws nothing until a terminal is placed, so the toast says where it shows. Its
        // tag (`-X??` until then) is not shown; the toast says when it takes one, with the tag it would take from a
        // terminal on the page on show as the example. A frozen tag is its own from the start.
        self.sync_views();
        let given = frozen
            .then(|| {
                let id = Uuid::parse_str(self.tools.last_primary.as_deref()?).ok()?;
                self.project.as_ref()?.session.device_tag(id)
            })
            .flatten();
        let text = match (given, self.tag_example("strip", &letter)) {
            (Some(tag), _) => strings::format(key!("toast-strip-new-tagged"), &[&tag]),
            (None, Some(tag)) => strings::format(key!("toast-strip-new"), &[&tag]),
            (None, None) => strings::text(key!("toast-strip-new-no-example")).to_owned(),
        };
        self.notify(text, true);
        let pending = self
            .tools
            .picker
            .as_ref()
            .filter(|p| p.mode == PickerMode::Strip)
            .and_then(|p| p.pending.clone());
        if let Some(pending) = pending {
            self.sync_views();
            if let Some(cat) = self.catalogue()
                && let Some(folio) = self.current_folio().map(str::to_owned)
            {
                let mut picker = Picker::strips(&folio, Arc::clone(&cat), pending);
                let new = self.tools.last_primary.clone();
                if let Some(i) = picker.rows.iter().position(
                    |r| matches!(r, PickerRow::Strip(k) if Some(cat.strips[*k].id.to_string()) == new),
                ) {
                    picker.row = i;
                }
                self.tools.picker = Some(picker);
            }
        }
        out
    }

    /// The HUD's words on a selected terminal's two sides (doc 08 §6.1), read from the first selected terminal drawn
    /// alone: its strip's tag, each clamp letter with where it is drawn (above, below, left, right of the other) and
    /// what the strip's wires make it (`Session::terminal_sides`, the papers' reading), and, for a terminal with no wire
    /// yet, that its row turns to its first wire; `None` without one, or where a side has no lettered clamp.
    pub(crate) fn terminal_sides_hint(&self) -> Option<String> {
        let tables = Arc::clone(&self.canvas()?.page().tables);
        let selected = |id| self.tools.selection.items.contains(&EntityRef(id));
        let rep = tables
            .reps
            .iter()
            .find(|r| r.terminal && (selected(r.id) || r.device.is_some_and(selected)))?;
        let sides = self.project.as_ref()?.session.terminal_sides(rep.device?)?;
        let cp = |idx: u16| tables.cps.iter().find(|c| c.rep == rep.id && c.idx == idx);
        let (one, two) = (cp(sides.side_1)?, cp(sides.side_2)?);
        let letter = |c: &ew_api::output::TableCp| c.label.rsplit_once('/').map(|(_, l)| l.to_owned());
        // Where each end is drawn, the one against the other (page y grows downwards).
        let (at_1, at_2) = if one.at.1 == two.at.1 {
            if one.at.0 < two.at.0 {
                (key!("hud-side-left"), key!("hud-side-right"))
            } else {
                (key!("hud-side-right"), key!("hud-side-left"))
            }
        } else if one.at.1 < two.at.1 {
            (key!("hud-side-above"), key!("hud-side-below"))
        } else {
            (key!("hud-side-below"), key!("hud-side-above"))
        };
        let side_1 = (letter(one)?, strings::text(at_1));
        let side_2 = (letter(two)?, strings::text(at_2));
        let (form, first, second) = match sides.sides {
            ew_api::StripSides::Cabinet => ("cabinet", side_1, side_2),
            ew_api::StripSides::BothField => ("field", side_1, side_2),
            ew_api::StripSides::Mixed => ("mixed", side_1, side_2),
            other => match other.field_on_2() {
                Some(false) => ("sides", side_2, side_1),
                _ => ("sides", side_1, side_2),
            },
        };
        let turns = if sides.turns { "open" } else { "wired" };
        Some(strings::format(
            key!("hud-terminal-sides"),
            &[&sides.strip, form, &first.0, first.1, &second.0, second.1, turns],
        ))
    }

    /// The strip of the terminal placed last on the page on show (the representation of the greatest ID, IDs being
    /// minted in time order); `None` on a page without a terminal.
    fn page_terminal_strip(&self) -> Option<String> {
        let terminal = self
            .canvas()?
            .page()
            .tables
            .reps
            .iter()
            .filter(|r| r.terminal)
            .max_by_key(|r| r.id)?
            .device?;
        let session = &self.project.as_ref()?.session;
        let q = session.query();
        let d = q.devices().get(terminal.to_string().parse().ok()?)?;
        Some(d.aspects.terminal.as_ref()?.strip.as_uuid().to_string())
    }

    /// `tool.place_terminal {strip?, kind?, levels?, part?, count?, from?, tag?}` (Draw ▸ Place ▸ Terminal…): in the
    /// window without parameters its small form asks which strip (one of the project's, or `new`: a new strip with the
    /// tag it will take, editable in `tag`; `new` stands first, and the strip of the page's terminal placed last is chosen, else
    /// `new`), which kind of terminal (the page's terminal symbols: feed-through, PE…), which part (No part, or a
    /// terminal part of the kinds: [`Self::terminal_part_proposal`] proposes one, and a part chosen sets its kind), how
    /// many and from which name (empty: the strip's next free number; `L1` counts on to L2; several with commas between
    /// them name every terminal of the row, whose count they are). Place then arms the Place tool with the first
    /// terminal floating; a click places the row, each terminal on the next free point the spacing right of the one
    /// before (`place.pick`'s `count`), each with the part in the step that places it. Headless, the parameters left
    /// out take the form's defaults. Spacing (`spacing`, grid steps, shown with their length) is how far apart the row's
    /// terminals stand, kept for the next row as the user setting `terminal_spacing`. Levels (`levels`, 1 or
    /// 2) 2 makes each terminal a block of two levels (doc 08 §6.3): the row lays two symbols for each, which join as
    /// [`Self::join_row_in_pairs`] says, and proposes a part of two levels.
    pub(crate) fn act_place_terminal(&mut self, p: &Map<String, Value>) -> Outcome {
        const ACTION: &str = "tool.place_terminal";
        let Some(cat) = self.catalogue() else {
            return Outcome::refused(key!("reason-no-catalogue"));
        };
        let kinds = terminal_kinds(&cat);
        if kinds.is_empty() {
            return Outcome::refused(key!("reason-no-terminal-kind"));
        }
        // The strip the form adds to: the strip of the terminal placed last on this page, else a new strip (not the strip
        // used last on another page: the field terminals would join the supply page's strip).
        let page_strip: Option<String> = self.page_terminal_strip();
        if p.is_empty() && self.mode == crate::shell::Mode::Gui {
            self.tools.terminal_part_note = None;
            self.tools.terminal_before_earth = None;
            let example = self.tag_example("strip", "X");
            let new_words = new_strip_words(example.as_deref());
            let mut strips: Vec<(String, String)> = cat
                .strips
                .iter()
                .map(|st| (st.id.to_string(), crate::navigators::strip_label(&st.tag)))
                .collect();
            // New strip stands last, always: the strips there are first.
            strips.push(("new".to_owned(), new_words));
            let chosen = page_strip.clone().unwrap_or_else(|| "new".to_owned());
            // The Part: No part, then every terminal part of the kinds; it proposes the first strip's and kind's.
            let mut parts = vec![(
                NO_PART.to_owned(),
                strings::text(key!("draw-options-no-part")).to_owned(),
            )];
            parts.extend(
                (0..cat.parts.len())
                    .filter(|&i| {
                        kinds
                            .iter()
                            .any(|k| part_fndef(&cat, i) == Some(k.fndef_key.as_str()))
                    })
                    .map(|i| {
                        let own = PartChoice::of(&cat.parts[i]);
                        (own.copy().to_string(), terminal_part_words(&cat, i, &own))
                    }),
            );
            let strip = Self::catalogue_strip(&cat, &chosen).map(|i| cat.strips[i].id);
            let proposal = self.terminal_part_proposal(&cat, strip, kinds[0], 1);
            let proposal = choice_value(proposal.as_ref());
            offer_part(&cat, &mut parts, &proposal);
            let levels = levels_choices(&cat, &proposal);
            let earth = self.earth_options(&cat, strip);
            let earth_value = earth.first().map(|(v, _)| v.clone()).unwrap_or_default();
            let field = |name: &'static str, label_key, options: Vec<(String, String)>, value: String| {
                crate::shell::FormField {
                    label: None,
                    name: name.into(),
                    label_key,
                    choices: &crate::shell::choices::NONE,
                    options,
                    value,
                }
            };
            let form = crate::shell::FormDialog {
                action: ACTION,
                title_key: key!("terminal-form-title"),
                ok_key: key!("tool-place"),
                fields: vec![
                    field("strip", key!("form-terminal-strip"), strips.clone(), chosen),
                    field(
                        "kind",
                        key!("form-kind"),
                        kinds
                            .iter()
                            .filter(|s| !self.held_on_page_grid(&cat, s))
                            .map(|s| (s.key.clone(), s.name.clone()))
                            .collect(),
                        kinds[0].key.clone(),
                    ),
                    // A block of levels is one terminal of one part with a number on each level (doc 08 §6.3); a part
                    // chosen says how many.
                    field(
                        "levels",
                        key!("form-terminal-levels"),
                        levels.clone(),
                        levels[0].0.clone(),
                    ),
                    field("part", key!("form-terminal-part"), parts, proposal),
                    // The name before How many so the cursor opens in the name field.
                    field("from", key!("form-terminal-from"), Vec::new(), String::new()),
                    field("count", key!("form-terminal-count"), Vec::new(), "1".to_owned()),
                    // A PE among the names is a protective-earth terminal, unless the person says otherwise.
                    field("earth", key!("form-terminal-earth"), earth.clone(), earth_value),
                    field(
                        "spacing",
                        key!("form-terminal-spacing"),
                        self.spacing_options(),
                        self.terminal_spacing().to_string(),
                    ),
                    // The tag a new strip gets, editable (another tag is the strip's own, frozen).
                    field(
                        "tag",
                        key!("form-terminal-tag"),
                        Vec::new(),
                        example.unwrap_or_default(),
                    ),
                ],
                error: None,
                table: None,
            };
            return self.open_dialog(crate::shell::Dialog::Form(form));
        }
        let text = |name: &str| match p.get(name) {
            Some(Value::String(s)) => s.trim().to_owned(),
            Some(Value::Number(n)) => n.to_string(),
            _ => String::new(),
        };
        let mut strip = Some(text("strip"))
            .filter(|s| !s.is_empty())
            .or(page_strip)
            .unwrap_or_else(|| "new".to_owned());
        let mut names = typed_names(&text("from"));
        let earth = earth_kind(&kinds).filter(|_| names.iter().any(|n| earth_name(n)));
        let mut kind = (Some(text("kind")).filter(|k| !k.is_empty()))
            .or_else(|| Some(earth.filter(|_| names.iter().all(|n| earth_name(n)))?.key.clone()))
            .unwrap_or_else(|| kinds[0].key.clone());
        let most = ew_api::part_pieces::MOST_LEVELS;
        let levels: u8 = match text("levels").as_str() {
            "" => 1,
            t => match t.parse::<u8>() {
                Ok(n) if (1..=most).contains(&usize::from(n)) => n,
                _ => {
                    return self.form_failed(ACTION, strings::format(key!("error-terminal-levels"), &[t]));
                }
            },
        };
        // The part (its copy ID, with a variant's key behind it, or its part number; `none` or empty: none): a terminal part of one of the kinds, whose
        // kind it sets (a held part without a function template keeps the kind given). Left out, the form's proposal.
        let part = match p.get("part") {
            Some(_) if matches!(text("part").as_str(), "" | NO_PART) => None,
            Some(_) => {
                let given = text("part");
                let found = named_part(&cat, &given).and_then(|(i, choice)| {
                    let Some(fndef) = part_fndef(&cat, i) else {
                        return Some((choice, kind.clone()));
                    };
                    let k = kinds
                        .iter()
                        .find(|k| k.key == kind && k.fndef_key == fndef)
                        .or_else(|| kinds.iter().find(|k| k.fndef_key == fndef))?;
                    Some((choice, k.key.clone()))
                });
                let Some((choice, k)) = found else {
                    return self.form_failed(ACTION, strings::format(key!("error-terminal-part"), &[&given]));
                };
                kind = k;
                Some(choice)
            }
            None => kinds.iter().find(|k| k.key == kind).and_then(|k| {
                let strip = Self::catalogue_strip(&cat, &strip).map(|i| cat.strips[i].id);
                self.terminal_part_proposal(&cat, strip, k, levels)
            }),
        };
        let Some(symbol) = cat
            .symbols
            .iter()
            .position(|s| s.key == kind && kinds.iter().any(|k| k.key == kind))
        else {
            return self.form_failed(ACTION, strings::text(key!("error-terminal-kind")).to_owned());
        };
        // The form always gives a Kind: only one that is not its function's first is a choice, which the part follows.
        let fndef = &cat.symbols[symbol].fndef_key;
        let chosen = kinds
            .iter()
            .find(|k| k.fndef_key == *fndef)
            .is_some_and(|k| k.key != kind);
        let count_text = Some(text("count"))
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| "1".to_owned());
        // A block of two levels lays two symbols of the row.
        let most = TERMINAL_ROW_MAX / u32::from(levels);
        let count = match count_text.parse::<u32>() {
            Ok(n) if (1..=most).contains(&n) => n,
            _ => {
                let max = most.to_string();
                return self.form_failed(
                    ACTION,
                    strings::format(key!("error-terminal-count"), &[&count_text, &max]),
                );
            }
        };
        let spacing = match self.spacing_param(&text("spacing")) {
            Ok(s) => s,
            Err(message) => return self.form_failed(ACTION, message),
        };
        // The PE of a row of other names is a protective-earth terminal with a part of its own kind.
        let earth = earth
            .filter(|k| levels == 1 && k.key != kind && text("earth") != EARTH_AS_OTHERS)
            .map(|k| k.key.clone());
        // One name counts on (1, L1); several, with commas between them, name every terminal of the row.
        let from = if names.is_empty() {
            String::new()
        } else {
            names.remove(0)
        };
        let count = if names.is_empty() {
            // A designation such as PE names one terminal.
            if count * u32::from(levels) > 1
                && !from.is_empty()
                && crate::tools::next_designation(&from).is_none()
            {
                return self.form_failed(ACTION, strings::format(key!("error-terminal-from"), &[&from]));
            }
            count
        } else {
            let given = names.len() + 1;
            let blocks = given / usize::from(levels);
            match u32::try_from(blocks) {
                Ok(n) if n <= most && blocks * usize::from(levels) == given && (count == 1 || count == n) => {
                    n
                }
                _ => {
                    let (given, count) = (given.to_string(), (count * u32::from(levels)).to_string());
                    return self.form_failed(
                        ACTION,
                        strings::format(key!("error-terminal-names"), &[&given, &count]),
                    );
                }
            }
        };
        let mut cat = cat;
        if strip == "new" {
            let mut new = Map::new();
            let tag = text("tag");
            if !tag.is_empty() {
                new.insert("tag".to_owned(), Value::String(tag));
            }
            let made = self.act_strip_new(&new);
            if made != Outcome::Done {
                return self.form_done(ACTION, made);
            }
            strip = self.tools.last_primary.clone().unwrap_or_default();
            match self.catalogue() {
                Some(fresh) => cat = fresh,
                None => return Outcome::refused(key!("reason-no-catalogue")),
            }
        }
        let mut params = Map::new();
        params.insert("strip".into(), Value::String(strip));
        params.insert("count".into(), Value::from(count));
        params.insert("levels".into(), Value::from(levels));
        params.insert("spacing".into(), Value::from(spacing));
        // Kept between sessions, a user setting.
        if self.settings.terminal_spacing != Some(spacing) {
            self.settings.terminal_spacing = Some(spacing);
            self.save_settings();
        }
        if !from.is_empty() {
            params.insert(TERMINAL_DESIGNATION[0].into(), Value::String(from));
        }
        if !names.is_empty() {
            params.insert("names".into(), Value::from(names));
        }
        self.tools.picker = None;
        // Every terminal of the row carries the part, in the step that places it.
        let pick = match part.filter(|c| cat.parts.iter().any(|r| r.copy == c.copy())) {
            Some(part) => {
                let symbol = (part_symbol(&cat, part.copy()).filter(|_| !chosen)).unwrap_or(symbol);
                Pick::PartSymbol(part, symbol)
            }
            None => Pick::Symbol(symbol),
        };
        let strip = params["strip"].as_str().and_then(|s| s.parse().ok());
        let out = self.arm(Arc::clone(&cat), pick, &params);
        if out == Outcome::Done
            && let Some(key) = earth
        {
            let armed = self.arm_earth(&cat, &key, strip);
            if armed != Outcome::Done {
                return self.form_done(ACTION, armed);
            }
        }
        self.form_done(ACTION, out)
    }

    /// The Place tool's row lays its terminals named PE with the symbol of kind `key` and the part Terminal… proposes
    /// for it.
    fn arm_earth(&mut self, cat: &PlaceCatalogue, key: &str, strip: Option<Uuid>) -> Outcome {
        let Some(row) = cat.symbols.iter().find(|s| s.key == key) else {
            return Outcome::Done;
        };
        let part = self.terminal_part_proposal(cat, strip, row, 1);
        let copy = part.as_ref().map(PartChoice::copy);
        let row = (copy.and_then(|p| part_symbol(cat, p))).map_or(row, |i| &cat.symbols[i]);
        let (row, copies) = match self.row_embedded(row.clone(), copy) {
            Ok(r) => r,
            Err(out) => return out,
        };
        let Some(shape) = self.row_shape(&row) else {
            return Outcome::refused(key!("reason-unknown-symbol"));
        };
        let carries = copy.map_or_else(Vec::new, |part| carried_by_part(cat, part, &row));
        let shape = pins_told(shape, &[], &carries);
        let _ = self.with_tool(|t, _| {
            if let Some(p) = t.as_any_mut().and_then(|a| a.downcast_mut::<PlaceTool>()) {
                p.set_earth(shape, part, copies, earth_name);
            }
        });
        Outcome::Done
    }

    /// Whether the copy of `kind` drawn on the page's grid is a kind of the page itself: placed once, the symbol would
    /// stand twice under one name in Terminal…'s Kind.
    fn held_on_page_grid(&self, cat: &PlaceCatalogue, kind: &CatalogueSymbol) -> bool {
        kind.grid_mismatch
            .and_then(|[_, page]| self.symbol_on_page_grid(&kind.key, page).ok())
            .is_some_and(|(_, copy)| cat.symbols.iter().any(|s| s.copy == Some(copy)))
    }

    /// The choices for the PE of a row on strip `strip`: the PE kind with the part it gets, and as the others; none
    /// where the page has no PE kind.
    fn earth_options(&self, cat: &PlaceCatalogue, strip: Option<Uuid>) -> Vec<(String, String)> {
        let Some(kind) = earth_kind(&terminal_kinds(cat)) else {
            return Vec::new();
        };
        let part = choice_value(self.terminal_part_proposal(cat, strip, kind, 1).as_ref());
        let words = match named_part(cat, &part) {
            Some((i, choice)) => {
                format!("{} \u{b7} {}", kind.name, terminal_part_words(cat, i, &choice))
            }
            None => kind.name.clone(),
        };
        let others = strings::text(key!("form-terminal-earth-same")).to_owned();
        vec![(kind.key.clone(), words), (EARTH_AS_OTHERS.to_owned(), others)]
    }

    /// The spacing of the next terminal row in grid steps: the one last chosen, in this session or an earlier one
    /// (the user setting `terminal_spacing`), else the default.
    pub(in crate::shell) fn terminal_spacing(&self) -> u32 {
        self.settings
            .terminal_spacing
            .unwrap_or(crate::shell::TERMINAL_SPACING_DEFAULT)
            .clamp(1, TERMINAL_SPACING_MAX)
    }

    /// The pitch of strip `strip` (its device ID text) on the page shown, in grid steps: the least distance between two
    /// of its terminals standing in one row there; `None` for a strip with fewer than two terminals in a row there (a
    /// strip already drawn keeps its pitch when a terminal is added to it).
    pub(super) fn strip_pitch(&self, strip: &str) -> Option<u32> {
        let page = self.canvas()?.page();
        let step = page.snapper.page_of_index(1).max(1);
        let q = self.project_session()?.query();
        let ours = |d: &Uuid| {
            d.to_string()
                .parse()
                .ok()
                .and_then(|d| q.devices().get(d))
                .and_then(|d| d.aspects.terminal.as_ref())
                .is_some_and(|t| t.strip.as_uuid().to_string() == strip)
        };
        let mut at: Vec<(i64, i64)> = page
            .tables
            .reps
            .iter()
            .filter(|r| r.terminal && r.device.as_ref().is_some_and(ours))
            .map(|r| (r.pos.1, r.pos.0))
            .collect();
        at.sort_unstable();
        at.windows(2)
            .filter(|w| w[0].0 == w[1].0 && w[1].1 > w[0].1)
            .map(|w| w[1].1 - w[0].1)
            .min()
            .and_then(|d| u32::try_from((d + step / 2) / step).ok())
            .filter(|n| (1..=TERMINAL_SPACING_MAX).contains(n))
    }

    /// The Spacing field's choices: 1 to [`TERMINAL_SPACING_MAX`] grid steps, each with its length on the page shown
    /// ("2 grid steps · 8 mm").
    fn spacing_options(&self) -> Vec<(String, String)> {
        let step_mm = self.canvas().map_or(0.0, |c| {
            let (num, den) = c.page().tables.grid;
            num as f64 / den.max(1) as f64 / 1e6
        });
        let of = strings::LengthOf::project(self.project.as_ref().map(|p| &p.session));
        (1..=TERMINAL_SPACING_MAX)
            .map(|k| (k.to_string(), spacing_words(k, step_mm, of)))
            .collect()
    }

    /// The spacing `given` (grid steps; empty: the one last chosen, [`Self::terminal_spacing`]), refused in words
    /// outside 1 to [`TERMINAL_SPACING_MAX`].
    fn spacing_param(&self, given: &str) -> Result<u32, String> {
        if given.is_empty() {
            return Ok(self.terminal_spacing());
        }
        match given.parse::<u32>() {
            Ok(n @ 1..=TERMINAL_SPACING_MAX) => Ok(n),
            _ => Err(strings::format(
                key!("error-terminal-spacing"),
                &[given, &TERMINAL_SPACING_MAX.to_string()],
            )),
        }
    }

    /// `terminals.spacing {steps?}` (Spacing… on two or more selected terminals of one row): the terminals spaced
    /// `steps` grid steps apart from the leftmost, each moved as a move moves it (its wires' ends follow), in one undo
    /// step; the spacing is kept for the next row too (the user setting `terminal_spacing`). In the window
    /// without `steps` a small form asks it.
    pub(crate) fn act_terminals_spacing(&mut self, p: &Map<String, Value>) -> Outcome {
        const ACTION: &str = "terminals.spacing";
        let Some(c) = self.canvas() else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let tables = Arc::clone(&c.page().tables);
        let mut row = self.selected_terminal_row(&tables);
        if row.len() < 2 {
            return Outcome::refused(key!("reason-terminals-spacing"));
        }
        if p.is_empty() && self.mode == crate::shell::Mode::Gui {
            let form = crate::shell::FormDialog {
                action: ACTION,
                title_key: key!("terminals-spacing-title"),
                ok_key: key!("terminals-spacing-ok"),
                fields: vec![crate::shell::FormField {
                    label: None,
                    name: "steps".into(),
                    label_key: key!("form-terminal-spacing"),
                    choices: &crate::shell::choices::NONE,
                    options: self.spacing_options(),
                    value: self.terminal_spacing().to_string(),
                }],
                error: None,
                table: None,
            };
            return self.open_dialog(crate::shell::Dialog::Form(form));
        }
        let given = match p.get("steps") {
            Some(Value::String(s)) => s.trim().to_owned(),
            Some(Value::Number(n)) => n.to_string(),
            _ => String::new(),
        };
        let steps = match self.spacing_param(&given) {
            Ok(s) => i64::from(s),
            Err(message) => return self.form_failed(ACTION, message),
        };
        row.sort_by_key(|(_, at)| at.0);
        let grid = crate::tools::wire::PageGridMap::new(tables.grid);
        let first = grid.index(row[0].1.0);
        let moves: Vec<(EntityRef, i64)> = row
            .iter()
            .zip(0..)
            .map(|((e, at), i)| (*e, first + i * steps - grid.index(at.0)))
            .filter(|(_, k)| *k != 0)
            .collect();
        // Those moving right from the right end, then those moving left from the left: none lands on another.
        let order = moves
            .iter()
            .rev()
            .filter(|(_, k)| *k > 0)
            .chain(moves.iter().filter(|(_, k)| *k < 0));
        for (i, (e, k)) in order.enumerate() {
            let cmd = crate::tools::move_keys::move_command(&tables, &[*e], (*k, 0));
            let mark = self.step_mark();
            let out = self.commit_from_host(&cmd);
            if out != Outcome::Done {
                return self.form_done(ACTION, out);
            }
            if i > 0 {
                self.fold_since(&mark);
            }
        }
        let spacing = u32::try_from(steps).unwrap_or(crate::shell::TERMINAL_SPACING_DEFAULT);
        if self.settings.terminal_spacing != Some(spacing) {
            self.settings.terminal_spacing = Some(spacing);
            self.save_settings();
        }
        self.form_done(ACTION, Outcome::Done)
    }

    /// The part Terminal… proposes for a terminal of kind `kind` with `levels` levels on strip `strip` (`None`: a new
    /// strip): among the kind's parts of that many levels ([`two_level_part`]; every part of the kind
    /// where none has), the part and variant of the strip's last terminal of that kind where the catalogue offers it (or holds it
    /// without a function template), else the starter part, else the first part (the project's own come first);
    /// `None` where no part is of the kind.
    fn terminal_part_proposal(
        &self,
        cat: &PlaceCatalogue,
        strip: Option<Uuid>,
        kind: &CatalogueSymbol,
        levels: u8,
    ) -> Option<PartChoice> {
        let all: Vec<usize> = kind_parts(cat, kind).collect();
        let fitting: Vec<usize> = all
            .iter()
            .copied()
            .filter(|&i| two_level_part(cat, i) == (levels == 2))
            .collect();
        let offered = if fitting.is_empty() { all } else { fitting };
        let parts: Vec<Uuid> = offered.iter().map(|&i| cat.parts[i].copy).collect();
        let last = strip.zip(self.project.as_ref()).and_then(|(strip, project)| {
            let session = &project.session;
            let q = session.query();
            q.devices()
                .iter()
                .filter_map(|(id, d)| {
                    let t = d
                        .aspects
                        .terminal
                        .as_ref()
                        .filter(|t| t.strip.as_uuid() == strip)?;
                    Some((t.seq, id.as_uuid(), d.own_part().map(|u| u.part.clone())))
                })
                .filter(|(_, id, _)| {
                    session
                        .main_function(*id)
                        .is_some_and(|(_, k)| k == kind.fndef_key)
                })
                .max_by_key(|(seq, ..)| *seq)
                .and_then(|(.., part)| part)
        });
        let starter = ew_api::library::starter_parts_library();
        // A held part without a function template cannot be of another kind.
        let untyped = |c: &Uuid| cat.parts.iter().any(|r| r.copy == *c && r.functions.is_empty());
        let last = last.and_then(|part| {
            let copy = part.copy.as_uuid();
            let mut choice = PartChoice::of(cat.parts.iter().find(|r| r.copy == copy)?);
            // A variant the part no longer has: its own numbers.
            if let Some(variant) = &part.variant {
                let _ = choice.choose(variant.as_str());
            }
            (parts.contains(&copy) || untyped(&copy)).then_some(choice)
        });
        let starters = |i: &&usize| cat.parts[**i].library.is_some_and(|(l, _)| l == starter);
        last.or_else(|| {
            let i = offered.iter().find(starters).or(offered.first())?;
            Some(PartChoice::of(&cat.parts[*i]))
        })
    }

    /// Terminal…'s form after a choice (`changed`, the field's name): a part chosen sets the kind it draws; another kind
    /// or number of levels keeps the part while it is of that kind and has that many levels, else proposes its part
    /// again, which the line under Part says ([`Self::terminal_part_note`]), so that Kind and Part never
    /// contradict each other. Another strip changes no other field: a part fits every strip. The tag typed for a new strip
    /// is the one New strip says; the name PE alone proposes the PE's kind and part, and another name takes them back.
    pub(in crate::shell) fn terminal_form_follow(&mut self, changed: &str) {
        let Some(cat) = self.catalogue() else { return };
        if !matches!(self.dialog, Some(crate::shell::Dialog::Form(_))) {
            return;
        }
        if matches!(changed, "kind" | "levels" | "part") {
            self.tools.terminal_part_note = None;
            self.tools.terminal_before_earth = None;
        }
        if changed == "tag" {
            let example = self.tag_example("strip", "X");
            if let Some(crate::shell::Dialog::Form(form)) = &mut self.dialog {
                let typed = (form.fields.iter().find(|f| f.name == "tag"))
                    .map(|f| f.value.trim().to_owned())
                    .filter(|t| !t.is_empty());
                let words = new_strip_words(typed.or(example).as_deref());
                let options = form.fields.iter_mut().find(|f| f.name == "strip");
                if let Some(o) = options.and_then(|f| f.options.iter_mut().find(|(v, _)| v == "new")) {
                    o.1 = words;
                }
            }
            return;
        }
        if changed == "from" {
            return self.terminal_form_earth(&cat);
        }
        // A part chosen says how many levels a terminal of it has; without one, Levels offers one or two again.
        if changed == "part"
            && let Some(crate::shell::Dialog::Form(form)) = &mut self.dialog
        {
            let part = (form.fields.iter())
                .find(|f| f.name == "part")
                .map(|f| f.value.clone())
                .unwrap_or_default();
            if let Some(f) = form.fields.iter_mut().find(|f| f.name == "levels") {
                f.options = levels_choices(&cat, &part);
                if !f.options.iter().any(|(v, _)| *v == f.value) {
                    f.value.clone_from(&f.options[0].0);
                }
            }
        }
        let Some(crate::shell::Dialog::Form(form)) = &self.dialog else {
            return;
        };
        let value = |name: &str| {
            form.fields
                .iter()
                .find(|f| f.name == name)
                .map(|f| f.value.clone())
                .unwrap_or_default()
        };
        let (strip, kind, part) = (value("strip"), value("kind"), value("part"));
        let levels = value("levels").parse::<u8>().unwrap_or(1);
        let kinds = terminal_kinds(&cat);
        let (name, new) = match changed {
            "part" if part != NO_PART => {
                let fndef = named_part(&cat, &part).and_then(|(i, _)| part_fndef(&cat, i));
                let fits = |k: &CatalogueSymbol| Some(k.fndef_key.as_str()) == fndef;
                if kinds.iter().any(|k| k.key == kind && fits(k)) {
                    return;
                }
                let Some(k) = kinds.iter().find(|k| fits(k)) else {
                    return;
                };
                ("kind", k.key.clone())
            }
            "kind" | "levels" => {
                let Some(k) = kinds.iter().find(|k| k.key == kind) else {
                    return;
                };
                let held = named_part(&cat, &part);
                if (held.as_ref()).is_none_or(|(i, _)| part_fits(&cat, *i, k, levels)) {
                    return;
                }
                let strip = Self::catalogue_strip(&cat, &strip).map(|i| cat.strips[i].id);
                let proposal = self.terminal_part_proposal(&cat, strip, k, levels);
                let words = |choice: Option<&PartChoice>| {
                    choice.map_or_else(
                        || ew_api::TextArg::Text(key!("draw-options-no-part").into()),
                        |c| c.ordered_number().to_owned().into(),
                    )
                };
                self.tools.terminal_part_note = Some(strings::keyed(
                    key!("form-terminal-part-replaced"),
                    vec![words(held.as_ref().map(|h| &h.1)), words(proposal.as_ref())],
                ));
                ("part", choice_value(proposal.as_ref()))
            }
            _ => return,
        };
        if let Some(crate::shell::Dialog::Form(form)) = &mut self.dialog
            && let Some(f) = form.fields.iter_mut().find(|f| f.name == name)
        {
            if name == "part" {
                offer_part(&cat, &mut f.options, &new);
            }
            f.value = new;
        }
    }

    /// The names of Terminal…'s form changed: PE alone (and nothing else) proposes the PE's kind and part; other names put
    /// back the kind and part that stood there, unless the person chose them since.
    fn terminal_form_earth(&mut self, cat: &PlaceCatalogue) {
        let kinds = terminal_kinds(cat);
        let before = self.tools.terminal_before_earth.take();
        let Some(crate::shell::Dialog::Form(form)) = &self.dialog else {
            return;
        };
        let value = |name: &str| {
            let field = form.fields.iter().find(|f| f.name == name);
            field.map(|f| f.value.clone()).unwrap_or_default()
        };
        let names = typed_names(&value("from"));
        let alone = !names.is_empty() && names.iter().all(|n| earth_name(n));
        let (kind, part) = match (earth_kind(&kinds), before) {
            (Some(k), None) if alone && value("kind") != k.key && value("levels") == "1" => {
                let strip = Self::catalogue_strip(cat, &value("strip")).map(|i| cat.strips[i].id);
                let part = self.terminal_part_proposal(cat, strip, k, 1);
                self.tools.terminal_before_earth = Some((value("kind"), value("part")));
                (k.key.clone(), choice_value(part.as_ref()))
            }
            (_, Some(before)) if !alone => before,
            (_, before) => {
                self.tools.terminal_before_earth = before;
                return;
            }
        };
        if let Some(crate::shell::Dialog::Form(form)) = &mut self.dialog {
            for f in &mut form.fields {
                match &*f.name {
                    "kind" => f.value.clone_from(&kind),
                    "part" => {
                        offer_part(cat, &mut f.options, &part);
                        f.value.clone_from(&part);
                    }
                    _ => {}
                }
            }
        }
    }

    /// The line under Terminal…'s Part after a choice of Kind or Levels replaced a part that was not of them: which part
    /// it was and which it is now; `None` otherwise.
    pub(in crate::shell) fn terminal_part_note(&self) -> Option<String> {
        self.tools.terminal_part_note.as_ref().map(strings::render)
    }

    /// The strip tag of a terminal placement after a new revision: read from the place catalogue (cached per
    /// revision, so a dispatch that changes nothing reads nothing), because a new strip prints its tag only once its
    /// first terminal numbers it.
    pub(super) fn refresh_strip_tag(&mut self) {
        // After an Undo the designation is the name it freed, else (a Redo too) the strip's next number.
        let reread = std::mem::take(&mut self.tools.reread_designation);
        let strip = self
            .with_tool(|t, _| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<PlaceTool>())
                    .and_then(|p| match p.target() {
                        PlaceTarget::Terminal { strip, .. } => Some(strip.clone()),
                        _ => None,
                    })
            })
            .flatten();
        let Some(strip) = strip else { return };
        let Some(cat) = self.catalogue() else { return };
        let Some(st) = cat.strips.iter().find(|st| st.id.to_string() == strip) else {
            return;
        };
        let _ = self.with_tool(|t, _| {
            if let Some(p) = t.as_any_mut().and_then(|a| a.downcast_mut::<PlaceTool>()) {
                p.set_strip_tag(st.tag.clone());
                // A counter that a commit stepped onto a number the strip holds (3 typed beside 1, 2 and 4 counts on
                // to 4) takes the strip's next one instead. A designation the user gave is left alone.
                let counted = p.take_counted();
                let freed = if reread { p.take_freed(&st.designations) } else { None };
                let taken = || {
                    matches!(p.target(), PlaceTarget::Terminal { designation, .. }
                        if designation.bytes().all(|b| b.is_ascii_digit()) && st.designations.contains(designation))
                };
                if reread || (counted && taken()) {
                    p.set_designation(freed.unwrap_or_else(|| st.next_designation.clone()));
                }
            }
        });
    }

    /// After the first terminal of a Terminal… row the rest of the row, each by the Place tool's own commit at
    /// the same point (it lands on the next free point the row's spacing right of a terminal of its strip), folded
    /// into the first's step: the row is one step for Undo and Redo. Select takes over: one click places the count once (four clicks with
    /// How many 4 gave sixteen terminals).
    pub(super) fn place_terminal_row(&mut self) {
        let rest = |s: &mut Self| {
            s.with_tool(|t, _| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<PlaceTool>())
                    .map(PlaceTool::take_row_rest)
            })
            .flatten()
            .unwrap_or(0)
        };
        let first = self.tools.before_commit.clone();
        let more = rest(self);
        if more == 0 {
            return;
        }
        // The levels of each block of this row (arming the tool sets them).
        let levels = self.tools.row_levels;
        for _ in 0..more {
            let mark = self.step_mark();
            if self.send_tool(&CanvasEvent::Activate) != Outcome::Done {
                break;
            }
            self.fold_since(&mark);
            self.sync_views();
            self.sync_tool_context();
            self.refresh_strip_tag();
            // The row is counted from its first terminal alone.
            let _ = rest(self);
        }
        if levels > 1 {
            self.join_row_in_blocks(first.as_deref(), levels);
        }
        // The selection is the row's terminals and nothing else.
        self.tools.placed = false;
        let laid: Vec<EntityRef> = self
            .canvas()
            .map(|c| Arc::clone(&c.page().tables))
            .map(|now| {
                now.reps
                    .iter()
                    .filter(|r| {
                        !first
                            .as_ref()
                            .is_some_and(|b| b.reps.iter().any(|o| o.id == r.id))
                    })
                    .map(|r| EntityRef(r.id))
                    .collect()
            })
            .unwrap_or_default();
        if !laid.is_empty()
            && self
                .tools
                .selection
                .apply(&crate::tools::SelectionChange::Replace(laid))
        {
            self.announce_selection();
        }
        self.tools.before_commit = first;
        // One block of a part's levels is one terminal placed: the tool stays for the next, as after a terminal of one
        // level.
        if more + 1 > u32::from(levels)
            && let Some(select) = crate::tools::tool_named("select")
        {
            self.tools.tool = select;
            self.tool_epoch = self.tool_epoch.wrapping_add(1);
            self.announce_tool();
        }
    }

    /// A row of blocks of `levels` levels (doc 08 §6.3): the terminals the row laid (those not on the page in
    /// `before`), in their order on the strip, join in blocks of that many, each after the first the block's next level
    /// (`rep.join_device`), so each block is one terminal whose levels print their numbers (1 and 2, 3 and 4 …). The
    /// others first give up their part, in one `fields.set`: the block keeps the first's, and a part of several levels
    /// on another would refuse the join.
    fn join_row_in_blocks(&mut self, before: Option<&PageTables>, levels: u8) {
        let Some(tables) = self.canvas().map(|c| Arc::clone(&c.page().tables)) else {
            return;
        };
        let Some(project) = &self.project else { return };
        let q = project.session.query();
        // (seq, device, representation, whether it has a part) of each terminal the row laid.
        let mut laid: Vec<(u32, Uuid, Uuid, bool)> = tables
            .reps
            .iter()
            .filter(|r| r.terminal && !before.is_some_and(|b| b.reps.iter().any(|o| o.id == r.id)))
            .filter_map(|r| {
                let device = r.device?;
                let d = q.devices().get(device.to_string().parse().ok()?)?;
                Some((
                    d.aspects.terminal.as_ref()?.seq,
                    device,
                    r.id,
                    !d.parts.is_empty(),
                ))
            })
            .collect();
        drop(q);
        laid.sort_unstable();
        let blocks = laid.chunks_exact(usize::from(levels));
        let pairs: Vec<(Uuid, Uuid)> = blocks
            .clone()
            .flat_map(|b| b[1..].iter().map(|t| (b[0].1, t.2)))
            .collect();
        let parted: Vec<Id<()>> = blocks
            .flat_map(|b| b[1..].iter().filter(|t| t.3).map(|t| Id::from_uuid(t.1)))
            .collect();
        if !parted.is_empty() {
            let clear = SetFields {
                kind: KindName::Device,
                targets: parted,
                path: "parts".to_owned(),
                value: json!([]),
                copies: Vec::new(),
            };
            let mark = self.step_mark();
            if self.run_logged_or_commit(&clear, None).0 != Outcome::Done {
                return;
            }
            self.fold_since(&mark);
        }
        for (block, rep) in pairs {
            let join = JoinDevice {
                rep: Id::from_uuid(rep),
                device: Id::from_uuid(block),
            };
            let mark = self.step_mark();
            if self.run_logged_or_commit(&join, None).0 != Outcome::Done {
                break;
            }
            self.fold_since(&mark);
        }
        self.sync_views();
    }
}

/// A spacing of `k` grid steps of `step_mm` millimetres in words, a length of the page in the project's mark `of` as a
/// text style's height is ("2 grid steps · 8.0 mm", "8,0 mm" in a project that writes a comma).
fn spacing_words(k: u32, step_mm: f64, of: strings::LengthOf) -> String {
    let mm = strings::mm_number(&format!("{:.1}", step_mm * f64::from(k)), of);
    if k == 1 {
        strings::format(key!("terminal-spacing-one"), &[&mm])
    } else {
        strings::format(key!("terminal-spacing-steps"), &[&k.to_string(), &mm])
    }
}

#[cfg(test)]
mod tests {
    use super::spacing_words;
    use crate::strings;

    /// The Spacing field's lengths take the project's decimal mark, in the window's words.
    #[test]
    fn a_spacing_reads_with_the_projects_decimal_mark() {
        use strings::LengthOf::Project;
        assert_eq!(spacing_words(2, 4.0, Project(false)), "2 grid steps · 8.0 mm");
        assert!(strings::set_locale("nl"));
        let dutch = (
            spacing_words(1, 4.0, Project(true)),
            spacing_words(2, 4.0, Project(false)),
        );
        assert!(strings::set_locale("en"));
        assert_eq!(
            dutch,
            (
                "1 rasterstap · 4,0 mm".to_owned(),
                "2 rasterstappen · 8.0 mm".to_owned()
            )
        );
    }
}
