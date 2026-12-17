// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A valve terminal's positions as a whole (doc 11 §3.2, doc 10 §3.7): `valve_terminal.set_count` (`SetCount`), its own
//! count of positions within its part's range, and `valve.set_positions` (`SetPositions`), several positions in one
//! step, of which `valve.set_occupancy` is the one-row form.

use std::collections::BTreeMap;

use ew_ids::Id;
use ew_l10n::{Text, TextArg};
use ew_schema::{
    AddrSpec, Channel, ContactKind, Device, DeviceState, Extra, FnDef, Kind, LibCopy, Part, ValveTerminal,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::{Command, Outcome};
use crate::commands::assign::embed_closure;
use crate::commands::fluid::{OccupancyParam, child_at, count_in, is_plate};
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::proxy::UuidS;
use crate::tx::TxBuilder;
use crate::words;

/// A position `valve.set_positions` changes: its module, its number, what it held in words and its outputs.
type PositionChange = (Id<Device>, u32, Text, Vec<(String, String)>);

/// `valve_terminal.set_count` (`SetCount`, doc 11 §3.2 rules 3 to 6): a valve terminal's own count of positions,
/// within the range its part is made in.
///
/// Raising adds empty positions above the count, their channels made in the same step (normaliser N1 reads the
/// terminal's PLC section at its count); a box drawn as its positions grows to the right. Lowering removes the
/// positions above the new count with their channels; the notices list each position that goes with its outputs, and
/// each channel that held a symbol, an address typed by hand, a function text, a target chosen by hand or a binding.
/// The automatic addresses after the terminal's that move are listed old → new, as the re-address preview lists them; a
/// manual or frozen address stays. A count equal to the part's is stored as none (the part's).
///
/// Refused: a device without positions, or whose part is made in one size; a count outside the range; lowering while a
/// position above the new count holds a valve or a blanking plate (named); raising where a box drawn as its positions
/// would leave its page's drawing area or overlap another box (how many fit there is said). Bulk: previewed, one undo
/// step. Outcome: the terminal.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetCount {
    /// The valve terminal.
    #[schemars(with = "UuidS")]
    pub terminal: Id<Device>,
    /// The new count of positions.
    pub count: u16,
    /// The library documents to embed (`lib/` JSON form): the symbols its cells draw; may be empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<Value>,
}

/// The part number of the part that gives `device` its positions (its own part), else its tag.
fn part_number(tx: &TxBuilder<'_>, device: &Device) -> TextArg {
    device
        .own_part()
        .and_then(|u| tx.get::<LibCopy<Part>>(u.part.copy))
        .map_or_else(
            || words::device(tx, device.id),
            |c| c.item.part_number.as_str().to_owned().into(),
        )
}

/// The printed folio of a page, else the page in words.
fn page_words(tx: &TxBuilder<'_>, page: Id<ew_schema::Page>) -> TextArg {
    words::folio(tx, page).map_or_else(|| words::page(tx, page).into(), Into::into)
}

impl Command for SetCount {
    const NAME: &'static str = "valve_terminal.set_count";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME).bulk()
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        embed_closure(Self::NAME, tx, &self.copies)?;
        let t = self.terminal;
        let dev = tx.require::<Device>(t)?;
        let name = words::device(tx, t);
        let Some(count) = count_in(tx, &dev) else {
            return tx.reject(text!("refusal-valve-no-positions", name));
        };
        let Some(range) = count.range.clone() else {
            return tx.reject(text!("refusal-valve-count-one-size", name, count.own.to_string()));
        };
        let new = self.count;
        if !range.contains(new) {
            return tx.reject(text!(
                "refusal-valve-count-range",
                part_number(tx, &dev),
                range.min.to_string(),
                range.max.to_string()
            ));
        }
        if new == count.own {
            return Ok(Outcome::primary((Kind::Device, t.cast())));
        }
        refuse_held_above(tx, t, new)?;
        let base = tx.base_model().clone();
        let q = ew_derive::Q::new(&base);
        let affected = crate::commands::plc::neighbourhood(&q, &[t]);
        let before = crate::commands::plc::printed_addresses(&q, &affected);
        let mut notices: Vec<Text> = Vec::new();
        if new > count.own {
            let (from, to) = (u32::from(count.own) + 1, u32::from(new));
            notices.push(if from == to {
                text!("notice-valve-count-added-one", from.to_string(), name.clone())
            } else {
                text!(
                    "notice-valve-count-added",
                    from.to_string(),
                    to.to_string(),
                    name.clone()
                )
            });
        } else {
            for p in u32::from(new) + 1..=u32::from(count.own) {
                let outputs: Vec<String> = ew_derive::position_outputs(&q, t, p)
                    .into_iter()
                    .map(|(_, a)| a)
                    .collect();
                notices.push(if outputs.is_empty() {
                    text!("notice-valve-count-gone-plain", p.to_string(), name.clone())
                } else {
                    text!(
                        "notice-valve-count-gone",
                        p.to_string(),
                        name.clone(),
                        outputs.join(", ")
                    )
                });
            }
        }
        // The count stored where it is not the part's.
        let stored = (new != count.part).then_some(new);
        tx.update::<Device>(t, |d| {
            let v = d.aspects.valve_terminal.get_or_insert_with(|| ValveTerminal {
                positions: None,
                extra: Extra::new(),
            });
            v.positions = stored;
            if v.positions.is_none() && v.extra.is_empty() {
                d.aspects.valve_terminal = None;
            }
        })?;
        // Rule 6: the channels of the positions that go go with them, each that held something listed.
        let after = tx.require::<Device>(t)?;
        if new < count.own
            && let Some(section) = crate::normalise::channel_instantiation::module_section(tx, &after)
        {
            let keep = section.channel_count();
            let printed: BTreeMap<Id<Channel>, TextArg> = before
                .iter()
                .filter(|(_, m, _, _)| *m == t)
                .map(|(c, _, _, a)| (*c, a.clone()))
                .collect();
            let mut doomed: Vec<std::sync::Arc<Channel>> = tx
                .channels_of_module(t)
                .into_iter()
                .filter_map(|c| tx.get::<Channel>(c))
                .filter(|c| c.number >= keep)
                .collect();
            doomed.sort_by_key(|c| (c.number, c.id));
            for c in &doomed {
                let mut held: Vec<TextArg> = Vec::new();
                if let Some(s) = &c.symbol {
                    held.push(text!("notice-plc-symbol", s.to_string()).into());
                }
                if matches!(c.address, AddrSpec::Manual(_))
                    && let Some(a) = printed.get(&c.id)
                {
                    held.push(text!("notice-valve-manual-address", a.clone()).into());
                }
                if !c.comment.is_empty() {
                    held.push(text!("notice-valve-function-text", TextArg::Ml(c.comment.clone())).into());
                }
                if let Some(f) = c.target {
                    held.push(text!("notice-valve-manual-target", words::function(tx, f)).into());
                }
                if c.binding.is_some() {
                    let bound =
                        crate::normalise::channel_instantiation::binding_words(tx, c.binding.as_ref());
                    held.push(bound.into());
                }
                if !held.is_empty() {
                    notices.push(text!(
                        "notice-valve-count-channel",
                        words::channel(tx, c.id),
                        words::comma_list(held)
                    ));
                }
            }
            let keys: Vec<_> = doomed.iter().map(|c| (Kind::Channel, c.id.cast())).collect();
            if !keys.is_empty() {
                tx.delete_many(&keys)?;
            }
        }
        seat_counted(tx, t, count.own, new)?;
        notices.extend(crate::commands::plc::readdress_notices(tx, &before, &affected)?);
        let mut outcome = Outcome::primary((Kind::Device, t.cast()));
        outcome.notices = notices;
        Ok(outcome)
    }
}

/// Seats the valves of `terminal`, whose count of positions went from `was` to `now` (`seat_reps`), and refuses a box
/// drawn as its positions that grew out of its page's drawing area or onto another box, saying how many fit there
/// (doc 11 §3.2 rule 4): "10 positions of -202K1 do not fit on 202 where its box stands: 8 do". Raising the count and
/// replacing the part by one of more positions (rule 8) are refused by this one check.
pub(crate) fn seat_counted(
    tx: &mut TxBuilder<'_>,
    terminal: Id<Device>,
    was: u16,
    now: u16,
) -> Result<(), CmdError> {
    crate::commands::assembly::seat_reps(tx, terminal)?;
    if now > was
        && let Some((page, fit)) = crate::commands::assembly::unfit_box(tx, terminal)
    {
        return tx.reject(text!(
            "refusal-valve-count-no-room",
            now.to_string(),
            words::device(tx, terminal),
            page_words(tx, page),
            fit.to_string()
        ));
    }
    Ok(())
}

/// Refuses a count of `terminal` below a position its valves or blanking plates hold (doc 11 §3.2 rules 5 and 8),
/// naming each: "positions above 6 are not empty (-202K1-Q7, a blanking plate at 8): empty them first".
pub(crate) fn refuse_held_above(
    tx: &mut TxBuilder<'_>,
    terminal: Id<Device>,
    count: u16,
) -> Result<(), CmdError> {
    let mut children: Vec<std::sync::Arc<Device>> = tx
        .children_of(terminal)
        .into_iter()
        .filter_map(|c| tx.get::<Device>(c))
        .filter(|d| d.position.is_some_and(|p| p > u32::from(count)))
        .filter(|d| is_plate(d) || crate::commands::assembly::fits_terminal(tx, d.id))
        .collect();
    children.sort_by_key(|d| (d.position, d.id));
    let held: Vec<TextArg> = children
        .iter()
        .map(|d| {
            if is_plate(d) {
                text!("words-valve-plate-at", d.position.unwrap_or(0).to_string()).into()
            } else {
                words::device(tx, d.id)
            }
        })
        .collect();
    if held.is_empty() {
        return Ok(());
    }
    tx.reject(text!(
        "refusal-valve-count-held",
        count.to_string(),
        words::comma_list(held)
    ))
}

/// Refuses a terminal of `count` positions that a placement just drew as its positions where the box does not fit
/// its page (doc 11 §3.2 rule 2): "12 positions do not fit on 202: 8 do." `box.black` and `device.place` with
/// `positions` call it once the box is seated.
pub(crate) fn refuse_unfit_placement(
    tx: &mut TxBuilder<'_>,
    terminal: Id<Device>,
    count: u16,
) -> Result<(), CmdError> {
    if let Some((page, fit)) = crate::commands::assembly::unfit_box(tx, terminal) {
        return tx.reject(text!(
            "refusal-valve-place-no-room",
            count.to_string(),
            page_words(tx, page),
            fit.to_string()
        ));
    }
    Ok(())
}

/// Gives a terminal placed from a part made in a range its count (doc 11 §3.2 rule 2): `positions` of `box.black`
/// and `plc.add_station`, refused outside the range as `valve_terminal.set_count` refuses it. A count equal to the part's
/// is stored as none.
pub(crate) fn give_count(
    tx: &mut TxBuilder<'_>,
    terminal: Id<Device>,
    positions: u16,
) -> Result<(), CmdError> {
    let dev = tx.require::<Device>(terminal)?;
    let name = words::device(tx, terminal);
    let Some(count) = count_in(tx, &dev) else {
        return tx.reject(text!("refusal-valve-no-positions", name));
    };
    let Some(range) = count.range.clone() else {
        if positions == count.own {
            return Ok(());
        }
        return tx.reject(text!("refusal-valve-count-one-size", name, count.own.to_string()));
    };
    if !range.contains(positions) {
        return tx.reject(text!(
            "refusal-valve-count-range",
            part_number(tx, &dev),
            range.min.to_string(),
            range.max.to_string()
        ));
    }
    if positions != count.part {
        tx.update::<Device>(terminal, |d| {
            d.aspects
                .valve_terminal
                .get_or_insert_with(|| ValveTerminal {
                    positions: None,
                    extra: Extra::new(),
                })
                .positions = Some(positions);
        })?;
    }
    Ok(())
}

/// One row of [`SetPositions`]: a position of the terminal or of one of its modules, and what it holds after.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PositionRow {
    /// The module the position is on; absent: the terminal itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub module: Option<Id<Device>>,
    /// The position, 1-based.
    pub position: u32,
    /// What it holds after, as `valve.set_occupancy`'s `occupancy`.
    pub holds: OccupancyParam,
}

/// `valve.set_positions` (`SetPositions`, doc 10 §3.7): several positions of a valve terminal in one step, each row
/// as `valve.set_occupancy` sets its position, with two differences: a valve with a part, on a position whose valve
/// has another part, takes that part in place as `part.assign` gives it (its tag, tubes and bindings stay, a coil the
/// new part lacks unbinds its channel, listed); and a valve without a part sets the state of the valve there and leaves
/// an empty or blanked position as it is, listed. The positions table's range commands (Fill…, Blanking plate, Empty,
/// State, Fill down) and its paste of part numbers make it.
///
/// One notice per position that changes, what it held → what it holds ("position 3: empty → -202K1-Q3 · EW-GEN-VLV-3 ·
/// 5/2 valve, solenoid and spring · 14 Q2.4"; a module's position names its module). Refused whole: a device that is
/// no valve terminal; no rows; a module that is not the terminal's; a position named twice or outside its module's
/// count ("-202K1 has 8 positions: there is no position 9"); a valve part that is no valve for a terminal
/// ("EW-GEN-K-1 is no valve for a valve terminal: such a valve names its solenoids and has no PLC data"), as
/// [`refuse_row`] refuses it for `valve.set_occupancy` too. On a terminal drawn as its positions, a valve for whose
/// valve function neither the project nor `copies` holds a symbol to draw it in its cell is put undrawn, which a notice
/// says (`seat_reps`). Bulk: previewed, one undo step. Outcome: the terminal.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPositions {
    /// The valve terminal.
    #[schemars(with = "UuidS")]
    pub terminal: Id<Device>,
    /// The positions and what each holds after, at least one.
    pub rows: Vec<PositionRow>,
    /// The library documents to embed (`lib/` JSON form): the parts and the symbols their cells draw; may be empty
    /// when the project holds them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<Value>,
}

/// Refuses what position `p` of `module` cannot hold, as `valve.set_positions` refuses a row and `valve.set_occupancy`,
/// its one-row form, refuses its one: a position the module lacks ([`crate::commands::fluid::refuse_position`]); a
/// station's or module's part (the sentence that says to add it as a module); any other valve part that is no valve for
/// a terminal ("EW-GEN-K-1 is no valve for a valve terminal: …"). A valve without a symbol for its cell is put
/// undrawn, which `seat_reps` says in a notice (doc 11 §3.2).
pub(crate) fn refuse_row(
    tx: &mut TxBuilder<'_>,
    module: Id<Device>,
    p: u32,
    holds: &OccupancyParam,
) -> Result<(), CmdError> {
    crate::commands::fluid::refuse_position(tx, module, p)?;
    if let OccupancyParam::Valve { part: Some(part), .. } = holds {
        let copy = tx.require::<LibCopy<Part>>(*part)?;
        crate::commands::assembly::refuse_plc_part(tx, &copy)?;
        if terminal_valve_def(tx, &copy.item).is_none() {
            return tx.reject(text!(
                "refusal-valve-not-for-terminal",
                copy.item.part_number.as_str()
            ));
        }
    }
    Ok(())
}

/// The valve FnDef of part `part` when it is a valve for a valve terminal: it names its solenoids, has no PLC section,
/// and its template makes a valve without a coil of its own to wire (`ew_derive::fits_terminal`, as the device browser
/// offers the valves for a terminal); `None` for any other part.
fn terminal_valve_def(tx: &TxBuilder<'_>, part: &Part) -> Option<Id<FnDef>> {
    let defs: Vec<_> = part
        .function_template
        .iter()
        .filter_map(|e| {
            let id: Id<FnDef> = ew_ids::v5::lib_copy_id(e.fndef.library.as_uuid(), e.fndef.item.as_uuid());
            tx.get::<LibCopy<FnDef>>(id)
        })
        .collect();
    let named = part
        .sections
        .fluid
        .as_ref()
        .is_some_and(|f| !f.solenoids.is_empty());
    if part.sections.plc.is_some() || !named || !ew_derive::fits_terminal(defs.iter().map(|d| &d.item)) {
        return None;
    }
    defs.iter()
        .find(|d| d.item.contact_kind == ContactKind::Valve)
        .map(|d| d.id)
}

/// A device state in words.
fn state_words(state: &DeviceState) -> Text {
    match state {
        DeviceState::Spare => text!("words-valve-state-spare"),
        DeviceState::Reserved => text!("words-valve-state-reserved"),
        DeviceState::NotFitted => text!("words-valve-state-not-fitted"),
        _ => text!("words-valve-state-used"),
    }
}

/// The name of the symbol that draws valve `valve` (its valve function's first symbol, else the project's lowest-ID
/// fluid symbol of that function's definition), as its library item names it ("5/2 valve, solenoid and spring");
/// `None` where the project holds none or it has no name.
fn valve_symbol_name(tx: &TxBuilder<'_>, valve: Id<Device>) -> Option<ew_mltext::MlText> {
    let f = crate::commands::assembly::valve_function(tx, valve)?;
    let drawn = tx
        .reps_of_function(f)
        .into_iter()
        .filter_map(|r| tx.get::<ew_schema::Representation>(r))
        .min_by_key(|r| r.id)
        .map(|r| r.symbol);
    let def = tx.get::<ew_schema::Function>(f)?.def;
    let symbol = drawn.or_else(|| {
        tx.iter::<LibCopy<ew_schema::SymbolDef>>()
            .into_iter()
            .filter(|s| {
                s.item.rep_type == ew_schema::RepType::Fluid
                    && ew_ids::v5::lib_copy_id::<FnDef>(
                        s.item.fndef.library.as_uuid(),
                        s.item.fndef.item.as_uuid(),
                    ) == def
            })
            .map(|s| s.id)
            .min()
    })?;
    tx.get::<LibCopy<ew_schema::SymbolDef>>(symbol)
        .map(|c| c.item.name.clone())
        .filter(|n| !n.is_empty())
}

/// What position `p` of `module` holds, in words: "empty", "blanking plate", or the valve by its tag, its part number,
/// the name of its symbol and its outputs by solenoid (`outputs`: the position's, `ew_derive::position_outputs`), its
/// state where it is not used ("-202K1-Q3 · EW-GEN-VLV-3 · 5/2 valve, solenoid and spring · 14 Q2.4").
fn position_words(tx: &TxBuilder<'_>, module: Id<Device>, p: u32, outputs: &[(String, String)]) -> Text {
    let Some(held) = child_at(tx, module, p) else {
        return text!("words-valve-empty");
    };
    if is_plate(&held) {
        return text!("words-valve-blank");
    }
    let part = held.own_part().and_then(|u| tx.get::<LibCopy<Part>>(u.part.copy));
    let solenoids: Vec<String> = part
        .as_ref()
        .and_then(|c| c.item.sections.fluid.as_ref())
        .map(|f| f.solenoids.iter().map(|s| s.as_str().to_owned()).collect())
        .unwrap_or_default();
    let mine: Vec<(String, String)> = outputs
        .iter()
        .filter(|(s, _)| solenoids.contains(s))
        .cloned()
        .collect();
    let more: Vec<TextArg> = part
        .map(|c| TextArg::from(c.item.part_number.as_str()))
        .into_iter()
        .chain(valve_symbol_name(tx, held.id).map(TextArg::Ml))
        .chain(
            Some(ew_derive::outputs_text(&mine))
                .filter(|t| !t.is_empty())
                .map(TextArg::from),
        )
        .chain((held.state != DeviceState::Used).then(|| state_words(&held.state).into()))
        .collect();
    more.into_iter()
        .fold(Text::bare(words::device(tx, held.id)), |t, m| {
            text!("words-valve-more", t, m)
        })
}

impl Command for SetPositions {
    const NAME: &'static str = "valve.set_positions";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME).bulk()
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        embed_closure(Self::NAME, tx, &self.copies)?;
        let t = self.terminal;
        tx.require::<Device>(t)?;
        if !crate::commands::assembly::is_terminal(tx, t) {
            return tx.reject(text!("refusal-seat-not-terminal", words::device(tx, t)));
        }
        if self.rows.is_empty() {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/rows",
                text!("refusal-valve-rows-empty"),
            ));
        }
        // Every row is checked before anything changes: the step is refused whole.
        let mut seen = std::collections::BTreeSet::new();
        for (i, row) in self.rows.iter().enumerate() {
            let module = row.module.unwrap_or(t);
            if module != t && tx.require::<Device>(module)?.parent != Some(t) {
                return Err(CmdError::invalid_params(
                    Self::NAME,
                    format!("/rows/{i}/module"),
                    text!(
                        "refusal-valve-not-module-of",
                        words::device(tx, module),
                        words::device(tx, t)
                    ),
                ));
            }
            if !seen.insert((module, row.position)) {
                return Err(CmdError::invalid_params(
                    Self::NAME,
                    format!("/rows/{i}/position"),
                    text!(
                        "refusal-valve-row-twice",
                        row.position.to_string(),
                        words::device(tx, module)
                    ),
                ));
            }
            refuse_row(tx, module, row.position, &row.holds)?;
        }
        let base = tx.base_model().clone();
        let q = ew_derive::Q::new(&base);
        let mut changes: Vec<PositionChange> = Vec::new();
        for row in &self.rows {
            let module = row.module.unwrap_or(t);
            let outputs = ew_derive::position_outputs(&q, module, row.position);
            let before = position_words(tx, module, row.position, &outputs);
            let empty_or_blank = child_at(tx, module, row.position).is_none_or(|h| is_plate(&h));
            if matches!(row.holds, OccupancyParam::Valve { part: None, .. }) && empty_or_blank {
                let name = words::device(tx, module);
                tx.notice(text!(
                    "notice-valve-position-kept",
                    row.position.to_string(),
                    name,
                    before
                ));
                continue;
            }
            crate::commands::fluid::set_position(tx, module, row.position, &row.holds, true)?;
            changes.push((module, row.position, before, outputs));
        }
        crate::commands::assembly::seat_reps(tx, t)?;
        // Worded once the normalisers are done: a new valve by the tag numbering gives it.
        for (module, p, before, outputs) in changes {
            tx.notice_named(move |tx| {
                let after = position_words(tx, module, p, &outputs);
                (after != before).then(|| {
                    let change = text!("notice-change", before.clone(), after);
                    if module == t {
                        text!("notice-valve-position-change", p.to_string(), change)
                    } else {
                        text!(
                            "notice-valve-module-position-change",
                            p.to_string(),
                            words::device(tx, module),
                            change
                        )
                    }
                })
            });
        }
        Ok(Outcome::primary((Kind::Device, t.cast())))
    }
}
