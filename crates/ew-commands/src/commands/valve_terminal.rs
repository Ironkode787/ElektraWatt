// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A valve terminal's positions as a whole (doc 11 §3.2, doc 10 §3.7): `valve_terminal.set_count` (`SetCount`), its own
//! count of positions within its part's range, and `valve.set_positions` (`SetPositions`), several positions in one
//! step, of which `valve.set_occupancy` is the one-row form.

use std::collections::BTreeMap;
use std::sync::Arc;

use ew_ids::Id;
use ew_l10n::{Text, TextArg};
use ew_mltext::{Ident, MlText};
use ew_schema::{AddrSpec, Channel, Device, DeviceState, Extra, FnDef, Kind, LibCopy, Part, ValveTerminal};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::{Command, Outcome};
use crate::commands::assembly::views_of;
use crate::commands::assign::embed_closure;
use crate::commands::fluid::{OccupancyParam, child_at, count_in, is_plate};
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::proxy::{MlTextS, UuidS};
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
/// A terminal drawn as its positions grows its last part; where that no longer fits where it stands, the positions flow
/// on from it onto the new pages `new_pages` as `valve_terminal.draw_parts` draws them (doc 11 §3.2, *A terminal over
/// several pages*, rule 11). Lowering takes positions off the last parts; a part that would begin past the new count
/// goes with its box, and its page where that holds nothing then.
///
/// Refused: a device without positions, or whose part is made in one size; a count outside the range; lowering while a
/// position above the new count holds a valve or a blanking plate (named); raising where a box drawn as its positions
/// would leave its page's drawing area or overlap another box and `new_pages` does not hold the parts that flow on (how
/// many fit there is said). Bulk: previewed, one undo step. Outcome: the terminal.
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
    /// The new pages, in order, that positions which do not fit where the terminal's last part stands flow onto.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub new_pages: Vec<NewPartPage>,
}

/// A new page of [`SetCount`]'s `new_pages`, made as `valve_terminal.draw_parts` makes a part's.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewPartPage {
    /// Its folio number; absent: the first number after the page before that no page has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    /// Its title; absent: the title of the page before.
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub title: MlText,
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
        if new > count.own && !self.new_pages.is_empty() {
            notices.extend(flow_on(tx, t, &self.new_pages, new)?);
        } else {
            seat_with_room(tx, t, (new > count.own).then_some(new))?;
            notices.extend(drop_empty_parts(tx, t)?);
        }
        notices.extend(crate::commands::plc::readdress_notices(tx, &before, &affected)?);
        let mut outcome = Outcome::primary((Kind::Device, t.cast()));
        outcome.notices = notices;
        Ok(outcome)
    }
}

/// Seats the valves of the terminal whose positions `parent` gives (`seat_reps`): the one end of every step that
/// changes what its cells hold or how many there are (doc 11 §3.2, *A terminal over several pages*, rule 13). A wider
/// valve, whether the positions table, the one-row form or a part chosen on the valve (N-FL-1 (d)) puts it there,
/// widens its cell and moves its neighbours; where its part then leaves its page, EW-FL-021 says so with its fix
/// Continue the drawing. Only a count raised in this step to `raised` (rule 4; a part of more positions, rule 8) is
/// refused where a box drawn as its positions grew out of its page's drawing area or onto another box, saying how many
/// fit there: "10 positions of -202K1 do not fit on 202 where its box stands: 8 do".
pub(crate) fn seat_with_room(
    tx: &mut TxBuilder<'_>,
    parent: Id<Device>,
    raised: Option<u16>,
) -> Result<(), CmdError> {
    crate::commands::assembly::seat_reps(tx, parent)?;
    let Some(now) = raised else {
        return Ok(());
    };
    let Some(terminal) = crate::commands::assembly::terminal_of(tx, parent) else {
        return Ok(());
    };
    if let Some((page, fit, _)) = crate::commands::assembly::unfit_box(tx, terminal)? {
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

/// The parts of `terminal` drawn as its positions as `valve_terminal.draw_parts` takes them back
/// (`ew_derive::drawn_parts`), each beginning where it begins and standing where it stands.
fn parts_as_drawn(parts: &[ew_derive::TerminalPart]) -> Vec<crate::commands::PartAt> {
    parts
        .iter()
        .map(|p| crate::commands::PartAt {
            first: u32::try_from(p.cells.start + 1).unwrap_or(u32::MAX),
            page: Some(p.page),
            number: None,
            title: MlText::default(),
        })
        .collect()
}

/// Rule 11 of a terminal over several pages (doc 11 §3.2): a count of `terminal` raised to `now` grows its last part;
/// where that no longer fits where it stands, the positions flow on from it (`ew_derive::PartFlow`) onto the pages
/// `new_pages`, drawn by `valve_terminal.draw_parts`, whose lines are returned. Refused as [`seat_with_room`] refuses
/// where the pages do not hold the parts that flow on.
fn flow_on(
    tx: &mut TxBuilder<'_>,
    terminal: Id<Device>,
    new_pages: &[NewPartPage],
    now: u16,
) -> Result<Vec<Text>, CmdError> {
    crate::commands::assembly::seat_reps(tx, terminal)?;
    if crate::commands::assembly::unfit_box(tx, terminal)?.is_none() {
        return Ok(Vec::new());
    }
    let model = tx.planning_model()?.clone();
    let q = ew_derive::Q::new(&model);
    let parts = ew_derive::drawn_parts(&q, terminal);
    let (Some(last), Some(flow)) = (parts.last(), ew_derive::PartFlow::of(&q, terminal)) else {
        return seat_with_room(tx, terminal, Some(now)).map(|()| Vec::new());
    };
    let at = q.reps().get(last.rep).map_or(flow.anchor, |r| r.pos);
    let laid = flow.flow(&q, last.cells.start, &[(last.page, at)], last.page);
    if laid.iter().filter(|(_, place)| place.is_none()).count() > new_pages.len() {
        return seat_with_room(tx, terminal, Some(now)).map(|()| Vec::new());
    }
    let mut kept = parts_as_drawn(&parts[..parts.len() - 1]);
    let mut pages = new_pages.iter();
    for (first, place) in laid {
        let first = u32::try_from(first + 1).unwrap_or(u32::MAX);
        let new = place
            .is_none()
            .then(|| pages.next())
            .flatten()
            .cloned()
            .unwrap_or_default();
        kept.push(crate::commands::PartAt {
            first,
            page: place.map(|(page, _)| page),
            number: new.number,
            title: new.title,
        });
    }
    let drawn = crate::commands::DrawParts {
        terminal,
        parts: kept,
        keep: None,
    }
    .run(tx)?;
    Ok(drawn.notices)
}

/// Rule 11 of a terminal over several pages (doc 11 §3.2): after a lowered count, a part of `terminal` that begins past
/// its last position goes with its box, and its page where that holds nothing then (`valve_terminal.draw_parts` of
/// the parts that hold a position, whose lines are returned); nothing for a terminal whose parts all hold one.
fn drop_empty_parts(tx: &mut TxBuilder<'_>, terminal: Id<Device>) -> Result<Vec<Text>, CmdError> {
    let model = tx.planning_model()?.clone();
    let q = ew_derive::Q::new(&model);
    let all = ew_derive::terminal_parts(&q, terminal);
    let parts = ew_derive::drawn_parts(&q, terminal);
    if !ew_derive::is_split(&all) || parts.len() == all.len() {
        return Ok(Vec::new());
    }
    let drawn = crate::commands::DrawParts {
        terminal,
        parts: parts_as_drawn(&parts),
        keep: None,
    }
    .run(tx)?;
    Ok(drawn.notices)
}

/// Refuses a count of `terminal` below a position its valves or blanking plates hold (doc 11 §3.2 rules 5 and 8),
/// naming each: "positions above 6 are not empty (-202K1-Q7, a blanking plate at 8): empty them first".
pub(crate) fn refuse_held_above(
    tx: &mut TxBuilder<'_>,
    terminal: Id<Device>,
    count: u16,
) -> Result<(), CmdError> {
    let slots = views_of(tx, terminal)?.get::<ew_derive::ValveSlots>(terminal);
    let mut above: Vec<(u32, Id<Device>)> = (slots.numbered())
        .filter(|(p, _)| *p > u32::from(count))
        .collect();
    above.sort();
    let held: Vec<TextArg> = above
        .into_iter()
        .map(|(p, child)| {
            if tx.get::<Device>(child).is_some_and(|d| is_plate(&d)) {
                text!("words-valve-plate-at", p.to_string()).into()
            } else {
                words::device(tx, child)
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
    if let Some((page, fit, _)) = crate::commands::assembly::unfit_box(tx, terminal)? {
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
/// new part lacks unbinds its channel, listed), with the variant the row names, else the part's own numbers; and a
/// valve without a part sets the state of the valve there and leaves an empty or blanked position as it is, listed.
/// The positions table's range commands (Fill…, Blanking plate, Empty, State, Fill down) and its paste of part numbers
/// make it.
///
/// One notice per position that changes, what it held → what it holds ("position 3: empty → -202K1-Q3 · EW-GEN-VLV-3 ·
/// 14 Q2.4": tag, the part number its variant is ordered by and outputs; a module's position names its module). Refused
/// whole: a device that is no valve terminal; no rows; a module that is not the terminal's; a position named twice or
/// outside its module's count ("-202K1 has 8 positions: there is no position 9"); a valve part that is no valve for a
/// terminal ("EW-GEN-K-1 is no valve for a valve terminal: such a valve names its solenoids and has no PLC data"), as
/// [`refuse_row`] refuses it for `valve.set_occupancy` too. On a terminal drawn as its positions, a valve for whose
/// valve function neither the project nor `copies` holds a symbol to draw it in its cell is put undrawn, which a notice
/// says; a wider valve is seated, its neighbours moved, whether its part has room or not ([`seat_with_room`]). Bulk:
/// previewed, one undo step. Outcome: the terminal.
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
/// station's or module's part (the sentence that says to add it as a module); a valve whose coil is one to wire (the
/// sentence that says to choose the solenoid inside it); any other valve part that is no valve for a terminal
/// ("EW-GEN-K-1 is no valve for a valve terminal: …"). A valve without a symbol for its cell is put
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
        crate::commands::assembly::refuse_on_position(tx, &copy)?;
        if !is_terminal_valve(tx, &copy.item) {
            return tx.reject(text!(
                "refusal-valve-not-for-terminal",
                copy.item.part_number.as_str()
            ));
        }
    }
    Ok(())
}

/// [`ew_derive::part_fits_terminal`] of `part`, as the transaction holds its function definitions.
fn is_terminal_valve(tx: &TxBuilder<'_>, part: &Part) -> bool {
    let defs: Vec<_> = part
        .function_template
        .iter()
        .filter_map(|e| {
            let id: Id<FnDef> = ew_ids::v5::lib_copy_id(e.fndef.library.as_uuid(), e.fndef.item.as_uuid());
            tx.get::<LibCopy<FnDef>>(id)
        })
        .collect();
    ew_derive::part_fits_terminal(part, defs.iter().map(|d| &d.item))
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

/// What a position holds (`held`, its `child_at`), in words: "empty", "blanking plate", or the valve by its tag, its
/// part number and its outputs by solenoid (`outputs`: the position's, `ew_derive::position_outputs`), its state where
/// it is not used ("-202K1-Q3 · EW-GEN-VLV-3 · 14 Q2.4"). The valve's own words are its part's, which the part number
/// names.
fn position_words(tx: &TxBuilder<'_>, held: Option<Arc<Device>>, outputs: &[(String, String)]) -> Text {
    let Some(held) = held else {
        return text!("words-valve-empty");
    };
    if is_plate(&held) {
        return text!("words-valve-blank");
    }
    let own = held.own_part().map(|u| u.part.clone());
    let part = own.as_ref().and_then(|p| tx.get::<LibCopy<Part>>(p.copy));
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
        .map(|c| {
            let variant = own.as_ref().and_then(|p| p.variant.as_ref()).map(Ident::as_str);
            TextArg::from(c.item.with_variant(variant).part_number.as_str())
        })
        .into_iter()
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
            let held = child_at(tx, module, row.position)?;
            let empty_or_blank = held.as_ref().is_none_or(|h| is_plate(h));
            let before = position_words(tx, held, &outputs);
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
        seat_with_room(tx, t, None)?;
        // Worded once the normalisers are done: a new valve by the tag numbering gives it.
        for (module, p, before, outputs) in changes {
            tx.notice_named(move |tx| {
                // A notice is worded on a transaction over the finished model, so that is its base.
                let held = ew_derive::Q::new(tx.base_model())
                    .get::<ew_derive::ValveSlots>(module)
                    .holder(p);
                let after = position_words(tx, held.and_then(|d| tx.get::<Device>(d)), &outputs);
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
