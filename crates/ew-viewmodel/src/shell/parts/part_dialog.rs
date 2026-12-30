// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The part selection dialog, and the words and presets Parts shares with it.
//!
//! **Choosing**. `part.choose {target?, use?, add?}` opens [`PartsDialog::PartChoose`](super::dialogs::PartsDialog::PartChoose) for the property
//! grid's devices (a part use `use` is replaced, the device's own part without `use`; `add` adds a part to the device,
//! its own part kept, doc 07 §5.11; a device without part uses takes the part as its own), the strip editor's
//! marked terminal rows (their Part cell: every part use replaced), a Bridge part cell or an accessory Part cell (the
//! kind filter preset by the kinds). `part.search` changes the query and lists `Session::part_offers` again;
//! `part.pick` compiles the active row, a 1-based `index` or a part text into the one command of
//! `Session::part_pick_command` and commits it with one undo step; a library part is then recorded among the recently
//! used parts of the settings. `part.favourite` toggles a library part among the favourites.
//!
//! A part is changed and made in Parts ([`super::parts_place`]); this module keeps what both use: a part's words, its
//! card's changed members in words, the presets of a new station's part and a new plug's description.

use super::State;
use crate::shell::parts::dialogs::PartsDialog;
use ew_api::commands::{AssignPart, KindName, OnRail, SetFields};
use ew_api::output::{Id, NavKind, Uuid};
use ew_api::part_box::{PinRow, pattern_rows};
use ew_api::{
    AnyCommand, AssignMode, Fit, OfferView, PartDraftError, PartOffer, PartOfferQuery, PartPick, PartTarget,
};
use serde_json::{Map, Value};

use crate::actions::ActionItem;
use crate::key;
use crate::shell::part_chooser::PartChooser;
use crate::shell::parts_place_state::{BusPart, declared_text, declared_word, field_label};
use crate::shell::refusals::api_refusal;
use crate::shell::symbol_document::role_words;
use crate::shell::whole::Area;
use crate::shell::{Dialog, Outcome, failed, flag, string_param};
use crate::strings;
use crate::strings::Key;
use crate::tools::{Chooser, ChooserRow, ChooserValue};

/// How many devices the toast of a chosen part names; more are counted.
const TOAST_DEVICES: usize = 6;

mod targets;

/// What another part for the dialog's devices would change, in words (doc 07 §5.11): the right side of the dialog for
/// the row under the cursor ([`Whole::part_replace_words`](crate::shell::whole::Whole::part_replace_words)).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReplaceWords {
    /// Every kind of thing Apply changes with its count, which the dialog keeps in view beside Apply ([`Lead`]); `None`
    /// where it says only whether the part can stand there.
    pub lead: Option<Lead>,
    /// Whether it can stand there, and the sentence that says so or why not; in the dialog that adds (Add part…), what
    /// adding it does: "-Q1 keeps EW-GEN-SW-3. AUX-N is added. Its NO contact still has to be placed. Pins 1 and 2 are named
    /// 1.1 and 1.2.".
    pub stands: (bool, String),
    /// The values that differ: (what, now, then), Data, Width and Mounts on.
    pub values: Vec<(String, String, String)>,
    /// Where the new part is drawn otherwise than the old: that the pages draw the device anew as the new part draws
    /// it, else that they still draw it as before and the way to draw it as the new part ([`drawing_words`]).
    pub drawing: Option<String>,
    /// Each added part of the devices, a row with its Take off box (doc 07 §5.11), under its section.
    pub added: Vec<AddedWords>,
    /// The sections under the part's own change, in their order ([`follow_sections`]); none with nothing under it.
    pub sections: Vec<FollowSection>,
    /// The link that adds an offer of another kind to the device instead of replacing its part ("Add it to -Q1
    /// instead", doc 07 §5.11), in the dialog that replaces the part of one device.
    pub add_instead: Option<String>,
    /// Whether what follows is said, its lead first (the part in use: that it changes nothing); `false` for a choice the
    /// command refuses (a part the device has as its own already), which says only why it cannot stand there.
    pub follows: bool,
}

/// A section of the right side under the part's own change (doc 07 §5.11): its heading, its lines, and what stands
/// under them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FollowSection {
    /// The heading ("On the layout").
    pub heading: String,
    /// The lines, a fault or a wire that changes marked.
    pub lines: Vec<super::dialogs::FollowLine>,
    /// What stands under the lines.
    pub under: Under,
}

/// What stands under a section's lines.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Under {
    /// Nothing.
    Nothing,
    /// Each added part of [`ReplaceWords::added`] with its Take off box.
    Added,
    /// The choice to make room on the rail or to take the device off it instead.
    RailChoice,
}

/// The right side's sections in their order (doc 07 §5.11): the devices' added parts, what happens on the layout (with
/// the choice to take the device off its rail where it is `crowded`), the wires that change, each marked, or that none
/// does, and the parts list's lines that change, or that none does. A section with nothing under it is left out, so
/// that no heading stands alone; a row that changes nothing has none.
fn follow_sections(
    added: bool,
    layout: Vec<super::dialogs::FollowLine>,
    crowded: bool,
    wires: Vec<String>,
    lists: Vec<String>,
) -> Vec<FollowSection> {
    use super::dialogs::FollowLine;
    let or_none = |lines: Vec<FollowLine>, none: Key<'static>| {
        if lines.is_empty() {
            vec![FollowLine::plain(strings::text(none))]
        } else {
            lines
        }
    };
    let rail = if crowded {
        Under::RailChoice
    } else {
        Under::Nothing
    };
    let wires = or_none(
        wires.into_iter().map(FollowLine::marked).collect(),
        key!("part-replace-wires-same"),
    );
    let lists = or_none(
        lists.into_iter().map(FollowLine::plain).collect(),
        key!("part-replace-lists-same"),
    );
    let added = if added { Under::Added } else { Under::Nothing };
    [
        (key!("part-replace-added"), Vec::new(), added),
        (key!("part-replace-layout"), layout, rail),
        (key!("part-replace-wires"), wires, Under::Nothing),
        (key!("part-replace-lists"), lists, Under::Nothing),
    ]
    .into_iter()
    .filter(|(_, lines, under)| !lines.is_empty() || *under != Under::Nothing)
    .map(|(heading, lines, under)| FollowSection {
        heading: strings::text(heading).to_owned(),
        lines,
        under,
    })
    .collect()
}

/// The lead of the right side (`ew_api::part_replace::ReplacePlan::lead`, doc 07 §5.11): the change itself ("-102F1 gets
/// EW-GEN-MCB-2"), then a line per kind of thing Apply changes, the count first ("7 wires change size or colour"), each
/// with whether it carries the warning mark its section's lines carry.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Lead {
    /// The change itself.
    pub change: String,
    /// The lines under it, in the card's order, each with whether it is marked.
    pub lines: Vec<(String, bool)>,
}

impl Lead {
    /// The lines as `room` lines show them: all where they fit; else every marked line, the unmarked ones in their
    /// order as far as the room left after the last line goes, and that last line, which counts the unmarked ones
    /// folded ("and 3 more changes below").
    pub fn shown(&self, room: usize) -> (Vec<&(String, bool)>, Option<String>) {
        if self.lines.len() <= room {
            return (self.lines.iter().collect(), None);
        }
        let marked = self.lines.iter().filter(|(_, m)| *m).count();
        let mut plain = room.saturating_sub(1).saturating_sub(marked);
        let mut folded = 0;
        let shown = (self.lines.iter())
            .filter(|(_, m)| {
                if *m {
                    return true;
                }
                if plain > 0 {
                    plain -= 1;
                    return true;
                }
                folded += 1;
                false
            })
            .collect();
        (
            shown,
            (folded > 0).then(|| strings::format_count(crate::count_key!("part-replace-lead-more"), folded)),
        )
    }
}

/// What happens on the layout as What follows lists it: each line of `layout` a sentence, then each of `rail`, a fault
/// the layout check then reports, marked.
fn follow_lines(layout: &[ew_api::Text], rail: &[ew_api::Text]) -> Vec<super::dialogs::FollowLine> {
    let sentence = |t: &ew_api::Text| strings::sentence(&strings::render(t));
    (layout.iter())
        .map(|t| super::dialogs::FollowLine::plain(sentence(t)))
        .chain(
            rail.iter()
                .map(|t| super::dialogs::FollowLine::marked(sentence(t))),
        )
        .collect()
}

/// The parts list's lines that change as What follows lists them: those removed, added and changed, then that the wire
/// metres are approximate until Route where ways no longer hold (doc 07 §5.11, part 5).
fn list_lines(
    bom: &(Vec<ew_api::Text>, Vec<ew_api::Text>, Vec<ew_api::Text>),
    lengths: Option<&ew_api::Text>,
) -> Vec<String> {
    let (removed, added, changed) = bom;
    let lines = |rows: &[ew_api::Text], key| -> Vec<String> {
        rows.iter()
            .map(|r| strings::format(key, &[&strings::render(r)]))
            .collect()
    };
    [
        lines(removed, key!("part-card-removed")),
        lines(added, key!("part-card-added")),
        lines(changed, key!("part-card-changed")),
    ]
    .concat()
    .into_iter()
    .chain(lengths.map(strings::render))
    .collect()
}

/// What choosing the dialog's active row changes (doc 07 §5.11): planned once from all it reads and kept while that
/// stands, so that the right side shows and Apply commits the one plan.
pub(in crate::shell::parts) struct Planned {
    /// What it was planned from.
    stamp: PlanStamp,
    /// The plan Apply commits; `None` where the choice is not a replacement planned so (a strip's part, a part added,
    /// one the command refuses).
    plan: Option<std::sync::Arc<ew_api::part_replace::ReplacePlan>>,
    /// What the right side shows, worded from the plan in the window's language.
    words: Option<ReplaceWords>,
    /// The row's part and its documents, which the right side lists.
    documents: (Uuid, Vec<ew_api::window::CardDocument>),
}

impl Planned {
    /// The part of row `i` and its documents, where the plan is of that row.
    pub(in crate::shell::parts) fn documents(
        &self,
        i: usize,
    ) -> Option<(Uuid, Vec<ew_api::window::CardDocument>)> {
        (self.stamp.row == i).then(|| self.documents.clone())
    }
}

/// Everything a plan of the dialog reads: the row and its offer, the devices, the right side's choices, the project's
/// session and revision, and the language its words are in.
#[derive(PartialEq)]
struct PlanStamp {
    row: usize,
    offer: PartOffer,
    target: PartTarget,
    take_off: std::collections::BTreeMap<ew_api::part_replace::AddedKey, bool>,
    unplace: bool,
    project: Option<(u64, u64)>,
    language: &'static str,
}

/// What choosing a row changes: the plan Apply commits, where the choice is a replacement planned so, and its words.
type RowPlan = (Option<ew_api::part_replace::ReplacePlan>, Option<ReplaceWords>);

/// An added part of the dialog's devices in words, a row of the right side with its Take off box
/// (`ew_api::part_replace::AddedRow`): what Apply does with it and why, and why a device keeps it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AddedWords {
    /// The row's key in the words its box sends (`part.search {take_off, off}`): the added part's copy, and after a
    /// `/` the copy of the part replaced that names it, where one does.
    pub part: String,
    /// The added part's number as the lists print it.
    pub number: String,
    /// Whether its box is ticked.
    pub off: bool,
    /// Whether the box can be ticked.
    pub can: bool,
    /// What Apply does with it, then why it stands as it does ("AUX-11 stays on -400K1. RLY-24 does not name it:
    /// check that it fits.").
    pub line: String,
    /// Why a device keeps it whatever the box says.
    pub held: Vec<String>,
}

/// Where a device `tag`'s part draws otherwise than before (`DrawnChange`, read from the command's own preview): the
/// pages draw it anew as the part draws it, its wires on the pins of the same name; else they still draw it as before
/// (the command's notice says why) and the way on (doc 07 §5.11). A drawing an import brought stays, and so do the
/// numbers in it: where the lists print others, it says which (§3.3.1). The part dialog, its toast, Save's question and
/// the update card say it.
fn drawing_words(tag: &str, d: &ew_api::part_replace::DrawnChange) -> ew_api::Text {
    if d.keeps {
        return match d.numbers.clone() {
            None => strings::keyed(key!("part-replace-drawing-kept"), vec![tag.into()]),
            Some((printed, drawn)) => strings::keyed(
                key!("part-replace-drawing-numbers"),
                vec![tag.into(), printed, drawn],
            ),
        };
    }
    let key = if d.anew {
        key!("part-replace-drawing-anew")
    } else {
        key!("part-replace-drawing-stays")
    };
    strings::keyed(
        key,
        vec![
            tag.into(),
            ew_api::TextArg::Text(d.now.clone()),
            ew_api::TextArg::Text(d.then.clone()),
        ],
    )
}

/// A new plug's description in words: `PROFIBUS DP plug, angled cable outlet, programming socket, switchable
/// terminating resistor`, from its bus, its cable outlet, its socket and its terminating resistor.
pub(super) fn plug_description(draft: &ew_api::PartSheet, plug: BusPart) -> String {
    let bus = strings::field_choice_text("function", "bus_port.bus", draft.text("bus.0.bus"));
    let mut words = vec![strings::format(key!("part-plug-description"), &[&bus])];
    words.push(
        strings::text(if plug.angled {
            key!("part-plug-angled")
        } else {
            key!("part-plug-straight")
        })
        .to_owned(),
    );
    if plug.socket {
        words.push(strings::text(key!("part-plug-with-socket")).to_owned());
    }
    if !draft.text("bus.0.termination").is_empty() {
        words.push(strings::text(key!("part-plug-with-resistor")).to_owned());
    }
    words.join(", ")
}

/// The label of the sheet's identity field `field`: its declared word.
pub fn draft_label(field: &str) -> String {
    declared_word(field).unwrap_or_default()
}

/// The word of the cable marking `marking` (`part-cable-marking-<marking>`).
pub fn marking_word(marking: &str) -> &'static str {
    strings::text(Key::run_time(&format!("part-cable-marking-{marking}")))
}

/// The part kinds the editor's Kind field offers: the schema's, in its order.
pub fn part_kinds() -> Vec<String> {
    ew_api::part_kinds()
}

/// The plural of a part kind's word ("Terminals"), a heading of many parts of the kind; its word where it has none.
pub fn part_kind_plural(kind: &str) -> String {
    ew_api::part_kind_plural(kind).map_or_else(|| part_kind_word(kind), |t| strings::render(&t))
}

/// The word of part kind `kind` (`end_bracket` is "End bracket"; M39: the editor shows words, not raw values),
/// through [`strings::choice_text`].
pub fn part_kind_word(kind: &str) -> String {
    strings::choice_text(kind)
}

/// A draft's refusal in the window's words.
pub(super) fn draft_words(e: &PartDraftError) -> String {
    match e {
        PartDraftError::Refused(key) => strings::text(Key::run_time(key)).to_owned(),
        PartDraftError::Field(m) => strings::render(&m.text),
        PartDraftError::Command(e) => crate::shell::tools::command_error_words(e),
    }
}

/// [`draft_words`] by key, worded where it is read; a command's refusal in the words it was given.
pub(in crate::shell) fn draft_why(e: &PartDraftError) -> ew_api::Text {
    match e {
        PartDraftError::Refused(key) => {
            strings::static_key(key).map_or_else(|| ew_api::Text::bare(key.to_string()), Into::into)
        }
        PartDraftError::Field(m) => m.text.clone(),
        PartDraftError::Command(e) => ew_api::Text::bare(crate::shell::tools::command_error_words(e)),
    }
}

/// `<library ID>/<item ID>`, the settings' form of a library item.
fn item_text((library, item): (Uuid, Uuid)) -> String {
    format!("{library}/{item}")
}

fn parse_items(list: &[String]) -> Vec<(Uuid, Uuid)> {
    list.iter()
        .filter_map(|t| {
            let (l, i) = t.split_once('/')?;
            Some((l.parse().ok()?, i.parse().ok()?))
        })
        .collect()
}

/// A part text of the forms against an offer or a copy: `<part number> (<manufacturer>)`, with ` · <description>`,
/// or the bare part number.
pub(super) fn matches_text(text: &str, number: &str, manufacturer: &str, description: &str) -> bool {
    let t = text.trim();
    let short = format!("{number} ({manufacturer})");
    t.eq_ignore_ascii_case(number)
        || t.eq_ignore_ascii_case(&short)
        || t.eq_ignore_ascii_case(&format!("{short} \u{b7} {description}"))
}

pub(super) fn draft_refusal(e: PartDraftError) -> Outcome {
    match e {
        PartDraftError::Refused(reason_key) => Outcome::Refused {
            reason: Key::run_time(reason_key).into(),
        },
        PartDraftError::Field(m) if m.text.args().is_empty() && m.text.key().starts_with("reason-") => {
            Outcome::Refused { reason: m.text }
        }
        e => Outcome::Failed {
            message: draft_words(&e),
        },
    }
}

/// What `part.choose` opens the dialog for.
struct Target {
    target: PartTarget,
    text: String,
    tag: Option<String>,
    function: Option<Uuid>,
    kinds: Vec<String>,
    /// The part replaced in the whole project, by its number (Replace in this project…).
    replacing: Option<String>,
    /// The strip accessory chosen for (`cover`): what the part says it is decides the offers (`PartOfferQuery::accessory`).
    accessory: Option<String>,
}

impl Area<State> {
    /// What choosing offer `i` (0-based) of the open part dialog would change, in words ([`ReplaceWords`]), as the
    /// dialog's plan of its active row says it (`part.search {row}`, [`Planned`]); `None` for another row, a dialog
    /// that chooses for no devices, or a choice that cannot be planned; a choice the command refuses that the list greys
    /// with its reason (a part the device has as its own already) says only that.
    pub fn part_replace_words(&self, i: usize) -> Option<ReplaceWords> {
        self.part_chooser()?;
        let planned = self.state().part_plan.as_ref()?;
        // Never words of another language or of the project as it was: the next action plans anew.
        let project = (self.project.as_ref()).map(|p| (p.epoch, p.session.world().rev.0));
        let fresh = planned.stamp.row == i
            && planned.stamp.language == strings::locale()
            && planned.stamp.project == project;
        fresh.then(|| planned.words.clone()).flatten()
    }

    /// The dialog's plan of its active row made anew where anything it reads has changed: the devices, the offer, the
    /// right side's choices, the project's revision, the language (end of every dispatch). The right side shows it,
    /// and Apply commits it ([`Self::act_part_pick`]).
    pub(in crate::shell) fn sync_part_plan(&mut self) {
        // The devices by their tag now, as the plan names them: a script may re-tag one while the dialog is open, and the
        // title and the right side follow.
        let tag = (self.part_chooser()).and_then(|c| match &c.target {
            PartTarget::Devices { devices, .. } if c.tag.is_some() => {
                devices.first().map(|d| self.tag_of(*d))
            }
            _ => None,
        });
        // Whether the part in use chosen again changes something, asked anew where the project has changed.
        let asked = (self.project.as_ref()).map(|p| (p.epoch, p.session.world().rev.0));
        let changes = (self.part_chooser())
            .filter(|c| c.in_use_asked != asked)
            .map(|c| {
                (c.in_use.zip(self.project.as_ref())).is_some_and(|(copy, p)| {
                    p.session
                        .choosing_again_changes(&c.target, &ew_api::PartPick::Held(copy))
                })
            });
        if let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = &mut self.dialog {
            if let Some(changes) = changes {
                c.in_use_changes = changes;
                c.in_use_asked = asked;
            }
            if let Some(tag) = tag
                && c.tag.as_ref() != Some(&tag)
            {
                if c.tag.as_ref() == Some(&c.target_text) {
                    c.target_text.clone_from(&tag);
                }
                c.tag = Some(tag);
            }
        }
        let Some(c) = self.part_chooser() else {
            self.state_mut().part_plan = None;
            return;
        };
        let stamp = c.cursor.and_then(|row| {
            Some(PlanStamp {
                row,
                offer: c.offers.get(row)?.clone(),
                target: c.target.clone(),
                take_off: c.take_off.clone(),
                unplace: c.unplace,
                project: (self.project.as_ref()).map(|p| (p.epoch, p.session.world().rev.0)),
                language: strings::locale(),
            })
        });
        if self.state().part_plan.as_ref().map(|p| &p.stamp) == stamp.as_ref() {
            return;
        }
        let planned = stamp.map(|stamp| {
            let (plan, words) = self.plan_row(stamp.row).unwrap_or((None, None));
            let part = stamp.offer.pick.copy();
            let documents = self
                .project_session()
                .map_or_else(Vec::new, |s| s.part_documents(part));
            Planned {
                documents: (part, documents),
                stamp,
                plan: plan.map(std::sync::Arc::new),
                words,
            }
        });
        self.state_mut().part_plan = planned;
    }

    /// What choosing offer `i` would change: the plan Apply commits, where the choice is a replacement planned so, and
    /// its words ([`ReplaceWords`]).
    fn plan_row(&self, i: usize) -> Option<RowPlan> {
        let c = self.part_chooser()?;
        let offer = c.offers.get(i)?;
        let session = self.project_session()?;
        // An accessory's or an end bracket's part on a strip: what the strip's new length does on the layout, read as
        // Replace reads it for a device (`Session::layout_plan`).
        if let PartTarget::Choice { strip, .. } | PartTarget::AccessoryPart { strip, .. } = &c.target {
            let plan = session.part_pick_command(&c.target, &offer.pick).ok();
            let plan = plan.and_then(|cmd| session.layout_plan(&cmd, &[*strip]))?;
            return Some((
                None,
                Some(ReplaceWords {
                    lead: None,
                    stands: (true, strings::text(key!("part-replace-stands-strip")).to_owned()),
                    values: Vec::new(),
                    drawing: None,
                    added: Vec::new(),
                    sections: follow_sections(
                        false,
                        follow_lines(&plan.layout, &plan.rail),
                        false,
                        plan.ways().iter().map(strings::render).collect(),
                        list_lines(&plan.bom, plan.lengths().as_ref()),
                    ),
                    add_instead: None,
                    follows: true,
                }),
            ));
        }
        // A closed port's plug: whether it fits; nothing else follows.
        if let PartTarget::Port { function, idx } = &c.target {
            let stands = match (c.already_has(i), c.misfit(i)) {
                (Some(said), _) => (false, strings::sentence(&said)),
                (None, Some(why)) => (false, strings::sentence(&why)),
                (None, None) if !session.port_size_known(*function, *idx) => (
                    true,
                    strings::format(key!("part-replace-stands-port-no-size"), &[&c.target_text]),
                ),
                (None, None) => (
                    true,
                    strings::format(key!("part-replace-stands-port"), &[&c.target_text]),
                ),
            };
            return Some((
                None,
                Some(ReplaceWords {
                    lead: None,
                    stands,
                    values: Vec::new(),
                    drawing: None,
                    added: Vec::new(),
                    sections: Vec::new(),
                    add_instead: None,
                    follows: false,
                }),
            ));
        }
        let tag = c.tag.clone().unwrap_or_default();
        // Adding (Add part…): what the device keeps and what the part brings, said in the place of whether it stands.
        let added = c
            .adds()
            .then(|| self.add_words(&c.target, &offer.pick, &tag))
            .flatten();
        let stands = match (c.cannot_stand(i), c.misfit(i)) {
            _ if let Some(words) = added => (true, words),
            (Some(said), _) => (false, said),
            // It fits some of the devices only: "It can stand there" would be said over "Does not fit 8 of 17".
            (None, Some(why)) => (false, strings::format(key!("part-replace-stands-some"), &[&why])),
            (None, None) if c.adds() => {
                let said = session
                    .replace_refusal(&c.target, &offer.pick, c.unplace, &c.take_off)
                    .map(|t| strings::sentence(&strings::render(&t)))?;
                (false, said)
            }
            (None, None) => {
                let said = |key| strings::format(key, &[&tag]);
                let words = match offer.fit {
                    Fit::SameFnDef => said(key!("part-replace-stands-function")),
                    Fit::SameCategory => said(key!("part-replace-stands-category")),
                    // No function says what fits. A cable, a cabinet and the like narrow the list all the same.
                    Fit::Other => (session.own_kind_stands(&c.target, &offer.pick))
                        .map_or_else(|| said(key!("part-replace-stands-any")), |t| strings::render(&t)),
                };
                (true, words)
            }
        };
        // The part the devices have now changes nothing: the lead says so, nothing follows, and Replace waits.
        let nothing = |lead: Option<Lead>, stands: (bool, String)| ReplaceWords {
            lead,
            stands,
            values: Vec::new(),
            drawing: None,
            added: Vec::new(),
            sections: Vec::new(),
            add_instead: None,
            follows: true,
        };
        if let Some(change) = c.already_has(i) {
            let lead = Lead {
                change,
                lines: Vec::new(),
            };
            return Some((None, Some(nothing(Some(lead), stands))));
        }
        let Some(plan) = session.replace_plan(&c.target, &offer.pick, c.unplace, &c.take_off) else {
            let said = c.cannot_stand(i).or_else(|| {
                session
                    .replace_refusal(&c.target, &offer.pick, c.unplace, &c.take_off)
                    .map(|t| strings::sentence(&strings::render(&t)))
            })?;
            return Some((
                None,
                Some(ReplaceWords {
                    follows: false,
                    ..nothing(None, (false, said))
                }),
            ));
        };
        let values: Vec<(String, String, String)> = plan
            .values
            .iter()
            .map(|v| {
                let word = |x: &str| {
                    if v.field == "mech.mount_kind" && !x.is_empty() {
                        strings::field_choice_text("part", v.field, x)
                    } else if x.is_empty() {
                        "\u{2014}".to_owned()
                    } else {
                        strings::measured(x)
                    }
                };
                let what = if v.field == "data" {
                    strings::text(key!("part-choose-column-data")).to_owned()
                } else {
                    field_label(v.field)
                };
                (what, word(&v.now), word(&v.then))
            })
            .collect();
        // A part of another kind for a device's own part: offered as an added part instead (doc 07 §5.11). The part
        // in use, chosen again, is not offered a second time.
        let add_instead = (!c.adds()
            && c.in_use.is_some()
            && !c.is_in_use(offer)
            && offer.fit == Fit::Other
            && matches!(&c.target, PartTarget::Devices { devices, .. } if devices.len() == 1))
        .then(|| strings::format(key!("part-add-instead"), &[&tag]));
        let words = ReplaceWords {
            lead: (!c.adds()).then(|| {
                let gives =
                    |l: &&ew_api::part_replace::LeadClause| l.kind == ew_api::part_replace::LeadKind::Gives;
                Lead {
                    change: (plan.lead.iter().find(gives))
                        .map(|l| strings::render(&l.words))
                        .unwrap_or_default(),
                    lines: (plan.lead.iter().filter(|l| !gives(l)))
                        .map(|l| (strings::render(&l.words), l.marked))
                        .collect(),
                }
            }),
            stands,
            values,
            drawing: plan
                .drawn
                .as_ref()
                .map(|d| strings::render(&drawing_words(&tag, d))),
            added: (plan.added.iter())
                .map(|r| AddedWords {
                    part: match r.key {
                        (copy, Some(by)) => format!("{copy}/{by}"),
                        (copy, None) => copy.to_string(),
                    },
                    number: r.number.clone(),
                    off: r.off,
                    can: r.can,
                    line: (std::iter::once(&r.line).chain(&r.why))
                        .map(strings::render)
                        .collect::<Vec<_>>()
                        .join(" "),
                    held: r.held.iter().map(strings::render).collect(),
                })
                .collect(),
            sections: follow_sections(
                !plan.added.is_empty(),
                follow_lines(&plan.layout, &plan.rail),
                plan.crowded || c.unplace,
                plan.wires.iter().map(strings::render).collect(),
                list_lines(&plan.bom, plan.lengths.as_ref()),
            ),
            add_instead,
            follows: true,
        };
        Some((Some(plan), Some(words)))
    }

    /// What adding `pick` to the devices of `target` does, in words, from the command's own preview ("-Q1 keeps
    /// EW-GEN-SW-3. AUX-N is added. Its NO contact still has to be placed. Pins 1 and 2 are named 1.1 and 1.2.").
    fn add_words(&self, target: &PartTarget, pick: &ew_api::PartPick, tag: &str) -> Option<String> {
        let PartTarget::Devices { devices, .. } = target else {
            return None;
        };
        let session = self.project_session()?;
        let plan = session.add_plan(devices, pick)?;
        let mut words = Vec::new();
        if let Some(own) = &plan.own {
            words.push(strings::format(key!("part-add-keeps"), &[tag, own]));
        }
        let kinds = strings::and_list(&plan.waiting.iter().map(strings::render).collect::<Vec<_>>());
        words.push(match plan.waiting.len() {
            0 => strings::format(key!("part-add-added"), &[&plan.number]),
            1 => strings::format(key!("part-add-added-waiting-one"), &[&plan.number, &kinds]),
            _ => strings::format(key!("part-add-added-waiting-many"), &[&plan.number, &kinds]),
        });
        words.extend(
            plan.notices
                .iter()
                .map(|t| strings::sentence(&strings::render(t))),
        );
        Some(words.join(" "))
    }

    /// The open part dialog.
    fn part_chooser(&self) -> Option<&PartChooser> {
        match &self.dialog {
            Some(Dialog::Parts(PartsDialog::PartChoose(c))) => Some(c),
            _ => None,
        }
    }

    /// The devices the open part dialog chooses for; none where it is about something else.
    pub(in crate::shell) fn part_dialog_devices(&self) -> Vec<Uuid> {
        match self.part_chooser().map(|c| &c.target) {
            Some(PartTarget::Devices { devices, .. }) => devices.clone(),
            _ => Vec::new(),
        }
    }

    /// What it is… in the part dialog, where no part of the imported element's kind can stand there: another kind may
    /// be what it is.
    pub fn part_element_link(&self) -> Option<ActionItem> {
        let c = self.part_chooser()?;
        let of_its_kind =
            (c.offers.iter().enumerate()).any(|(i, o)| o.fit != Fit::Other && c.cannot_stand(i).is_none());
        if of_its_kind { None } else { self.element_link() }
    }

    /// The device tag of `d`, else its ID text.
    pub(crate) fn tag_of(&self, d: Uuid) -> String {
        self.project
            .as_ref()
            .and_then(|p| p.session.device_tag(d))
            .unwrap_or_else(|| d.to_string())
    }

    /// The devices a part's change draws otherwise, each in words ([`drawing_words`]), then why one is still drawn as
    /// before (the command's notices).
    pub(super) fn drawing_lines<'a>(
        &self,
        drawn: impl IntoIterator<Item = (Uuid, &'a ew_api::part_replace::DrawnChange)>,
        kept: &[ew_api::Text],
    ) -> Vec<ew_api::Text> {
        (drawn.into_iter())
            .map(|(d, c)| drawing_words(&self.tag_of(d), c))
            .chain(kept.iter().cloned())
            .collect()
    }

    /// Each device whose pins a part's change names otherwise on its pages, by its tag, with its line in words
    /// ("-103Q1 on page 103: pin 13 becomes 23, pin 14 becomes 24; the 2 wires on them, 103.6, 103.7, stay connected;
    /// its cross-references on page 103 are updated"), as Save's question says it (doc 07 §5.4).
    pub(super) fn pin_lines<'a>(
        &self,
        pins: impl IntoIterator<Item = (Uuid, &'a ew_api::PinChange)>,
    ) -> Vec<(String, ew_api::Text)> {
        (pins.into_iter())
            .map(|(d, c)| {
                let tag = self.tag_of(d);
                let renamed: Vec<ew_api::TextArg> = (c.renamed.iter())
                    .map(|(was, is)| {
                        strings::keyed(key!("save-part-renamed"), vec![was.into(), is.into()]).into()
                    })
                    .collect();
                let mut line = vec![ew_api::TextArg::Text(strings::counted(
                    crate::count_key!("save-part-pins"),
                    c.folios.len(),
                    vec![
                        tag.as_str().into(),
                        strings::and_list_arg(&c.folios),
                        strings::joined(renamed, ", "),
                    ],
                ))];
                // Every wire on them counted; those with a number named.
                let all = c.wires.len() + c.unnumbered;
                if all > 0 {
                    let key = match (c.wires.len(), c.unnumbered) {
                        (_, 0) => crate::count_key!("save-part-pins-wires"),
                        (0, _) => crate::count_key!("save-part-pins-wires-unnumbered"),
                        _ => crate::count_key!("save-part-pins-wires-some"),
                    };
                    line.push(strings::counted(key, all, vec![strings::and_list_arg(&c.wires)]).into());
                }
                if !c.xrefs.is_empty() {
                    line.push(
                        strings::counted(
                            crate::count_key!("save-part-pins-xrefs"),
                            c.xrefs.len(),
                            vec![strings::and_list_arg(&c.xrefs)],
                        )
                        .into(),
                    );
                }
                (tag, ew_api::Text::bare(strings::joined(line, "; ")))
            })
            .collect()
    }

    /// The boxes a part's change draws anew, each in words ("Drawn anew: -201A3 on page 105, …"), then each device whose
    /// boxes draw none of the pins the change gives it (`undrawn`, doc 10 §3.6).
    pub(in crate::shell) fn box_words(
        &self,
        boxes: &[ew_api::RedrawnBox],
        undrawn: impl IntoIterator<Item = (Uuid, usize)>,
    ) -> Vec<ew_api::Text> {
        let redrawn = boxes.iter().map(|b| {
            let key = if b.moved {
                key!("part-card-box-moved")
            } else {
                key!("part-card-box")
            };
            strings::keyed(
                key,
                vec![self.tag_of(b.device.as_uuid()).into(), b.folio.as_str().into()],
            )
        });
        let undrawn = undrawn.into_iter().map(|(d, n)| {
            strings::counted(
                crate::count_key!("part-card-undrawn"),
                n,
                vec![self.tag_of(d).into()],
            )
        });
        redrawn.chain(undrawn).collect()
    }

    /// The bus symbols a part's change draws anew, each in words ("Drawn anew: -105A1 on page 105, its bus symbol with X1
    /// P3 added"): a line for the sockets it gains, one for those it loses, one when they only stand elsewhere.
    pub(super) fn symbol_words(&self, symbols: &[ew_api::RedrawnSymbol]) -> Vec<ew_api::Text> {
        let mut out = Vec::new();
        for s in symbols {
            let (tag, folio) = (self.tag_of(s.device.as_uuid()), s.folio.as_str());
            if !s.added.is_empty() {
                out.push(strings::keyed(
                    key!("part-card-symbol-added"),
                    vec![tag.as_str().into(), folio.into(), s.added.join(", ").into()],
                ));
            }
            if !s.removed.is_empty() {
                out.push(strings::keyed(
                    key!("part-card-symbol-removed"),
                    vec![tag.as_str().into(), folio.into(), s.removed.join(", ").into()],
                ));
            }
            if s.added.is_empty() && s.removed.is_empty() {
                out.push(strings::keyed(
                    key!("part-card-symbol"),
                    vec![tag.as_str().into(), folio.into()],
                ));
            }
        }
        out
    }

    /// The parts' own bus symbols a change leaves out of step, each in words ("HS-2's own bus symbol does not draw X1
    /// P3: draw it there, or use the program's symbol again"): the program never redraws them.
    pub(super) fn own_symbol_words(&self, gaps: &[ew_api::OwnSymbolGap]) -> Vec<ew_api::Text> {
        let mut out = Vec::new();
        for g in gaps {
            if !g.missing.is_empty() {
                out.push(strings::keyed(
                    key!("part-card-own-symbol-lacks"),
                    vec![g.part.as_str().into(), g.missing.join(", ").into()],
                ));
            }
            if !g.extra.is_empty() {
                out.push(strings::keyed(
                    key!("part-card-own-symbol-extra"),
                    vec![g.part.as_str().into(), g.extra.join(", ").into()],
                ));
            }
        }
        out
    }

    /// `part.choose {target?, use?, add?, strip?, cable?, bridge?, port?}`: opens the part dialog for its target; `strip`
    /// (its ID), for the strip's terminals without a part; `bridge` (a terminal's ID), for the part of its bridge group;
    /// `port` (`<function>:<index>`), for the plug of a closed port.
    pub(crate) fn act_part_choose(&mut self, p: &Map<String, Value>) -> Outcome {
        // A cable by its ID (Choose a cable type… on its finding): its cable parts, those that fit first.
        if let Some(cable) = or_return!(string_param(p, "cable")) {
            let Some(cable) = cable.parse::<Uuid>().ok().filter(|c| {
                self.project_session()
                    .is_some_and(|s| s.cables().iter().any(|(x, _, _)| x == c))
            }) else {
                return failed(key!("error-bad-param"), &["cable"]);
            };
            let tag = self.tag_of(cable);
            return self.open_part_chooser(Target {
                text: tag.clone(),
                target: PartTarget::Devices {
                    devices: vec![cable],
                    mode: AssignMode::ReplaceAll,
                },
                tag: Some(tag),
                function: None,
                kinds: vec!["cable".to_owned()],
                replacing: None,
                accessory: None,
            });
        }
        // Bridges of a strip, each by one of its terminals and the level it is at, with commas between (the toast of new
        // bridges): the part of their groups, as their Bridge part cells give.
        if let Some(terminal) = or_return!(string_param(p, "bridge")) {
            let bridges = self.project_session().map(|s| s.bridges()).unwrap_or_default();
            let groups: Option<Vec<&ew_api::output::BridgeRow>> = (terminal.split(','))
                .map(|deck| {
                    let (t, level) = crate::navigators::table::deck(deck)?;
                    bridges.iter().find(|g| g.joins(t, level))
                })
                .collect();
            let Some(groups) = groups else {
                return failed(key!("error-bad-param"), &["bridge"]);
            };
            let labels: Vec<&str> = groups.iter().map(|g| g.label.as_str()).collect();
            let label = format!("{} {}", self.tag_of(groups[0].strip), labels.join(", "));
            return self.open_part_chooser(Target {
                text: strings::format(key!("part-choose-target-bridge"), &[&label]),
                target: PartTarget::BridgePart {
                    terminals: (groups.iter().flat_map(|g| &g.terminals))
                        .map(|(d, l, _)| (*d, *l))
                        .collect(),
                },
                tag: None,
                function: None,
                kinds: ew_api::output::accessory_part_kinds("bridge")
                    .iter()
                    .map(|k| (*k).to_owned())
                    .collect(),
                replacing: None,
                accessory: None,
            });
        }
        // A closed port (Choose plug… on its row of Properties): the plugs, those that fit first.
        if let Some(port) = or_return!(string_param(p, "port")) {
            return match self.port_plug_target(port) {
                Some(t) => self.open_part_chooser(t),
                None => failed(key!("error-bad-param"), &["port"]),
            };
        }
        if let Some(strip) = or_return!(string_param(p, "strip")) {
            return match self.strip_terminals_target(strip) {
                Ok(t) => self.open_part_chooser(t),
                Err(e) => e,
            };
        }
        let want = or_return!(string_param(p, "target"));
        let use_ = match p.get("use") {
            None => None,
            Some(v) => match v.as_u64().and_then(|i| usize::try_from(i).ok()) {
                Some(i) => Some(i),
                None => return failed(key!("error-bad-param"), &["use"]),
            },
        };
        let add = flag(p, "add");
        let target = match want {
            Some("bridge_part" | "accessory_part") => self.strip_part_target(want),
            Some("parts") | None => {
                // A strip cell first: the Bridge part or an accessory's Part cell under the cursor, then (the strip
                // editor focused) the marked terminals' Part cell; else the property grid's devices.
                let strip_cell = if want.is_none() {
                    self.strip_part_target(None)
                        .filter(|t| !matches!(t.target, PartTarget::Devices { .. }))
                } else {
                    None
                }
                .or_else(|| {
                    (self.focused_navigator() == Some(NavKind::Strips))
                        .then(|| self.strip_part_target(Some("parts")))
                        .flatten()
                });
                match strip_cell {
                    Some(t) => Some(t),
                    None => match self.grid_part_target(use_, add) {
                        Ok(Some(t)) => Some(t),
                        Ok(None) => self.strip_part_target(Some("parts")),
                        Err(e) => return e,
                    },
                }
            }
            Some(other) => {
                return failed(
                    key!("error-nav-value"),
                    &["target", other, "parts, bridge_part, accessory_part"],
                );
            }
        };
        let Some(t) = target else {
            return Outcome::refused(key!("reason-part-choose-target"));
        };
        self.open_part_chooser(t)
    }

    /// `part.replace {part?}` (Replace part… on a device or a placement, Replace in this project… on a part, doc 07
    /// §5.11): the part dialog, headed "Another part for …". On a part (`part`, its copy's ID, as the Parts panel's row
    /// gives it; else the part open in Parts) this project uses: every device that uses it, every use of it replaced
    /// (`part.assign` mode `replace_everywhere`); else the selected device's part, or the part a selected placement realises, as
    /// `part.choose` takes it.
    pub(crate) fn act_part_replace(&mut self, p: &Map<String, Value>) -> Outcome {
        let named = match or_return!(string_param(p, "part")) {
            Some(part) => {
                let session = self.project_session();
                let Some((copy, number)) = part
                    .parse::<Uuid>()
                    .ok()
                    .and_then(|c| Some((c, session?.held_part_number(c)?)))
                else {
                    return failed(key!("error-bad-param"), &["part"]);
                };
                let users = session.map(|s| s.part_users(copy)).unwrap_or_default();
                Some((copy, number, users))
            }
            None => None,
        };
        let open = named.or_else(|| {
            self.parts_place()
                .and_then(|pl| pl.sheet.as_ref())
                .map(|o| (o.sheet.copy, o.title(), o.used_by.clone()))
        });
        let Some((copy, number, users)) = open else {
            return self.act_part_choose(p);
        };
        // An accessory part the strips carry (doc 16 §5.2): every place it stands takes the part chosen, after a card
        // that lists the strips.
        let strips = (self.project_session())
            .map(|s| s.accessory_strips(copy))
            .unwrap_or_default();
        if users.is_empty() && !strips.is_empty() {
            let kinds = (self.project_session())
                .and_then(|s| s.held_part_kind(copy))
                .into_iter()
                .collect();
            return self.open_part_chooser(Target {
                text: strips
                    .iter()
                    .map(|(_, tag)| tag.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                target: PartTarget::StripAccessories { from: copy },
                tag: None,
                function: None,
                kinds,
                replacing: Some(number),
                accessory: None,
            });
        }
        if users.is_empty() {
            return Outcome::refused(key!("reason-part-unused-here"));
        }
        let devices: Vec<Uuid> = users.iter().map(|(d, _)| *d).collect();
        let function = (self.project.as_ref())
            .and_then(|pr| pr.session.main_function(devices[0]))
            .map(|f| f.0);
        let tag = users[0].1.clone();
        self.open_part_chooser(Target {
            text: tag.clone(),
            target: PartTarget::Devices {
                devices,
                mode: AssignMode::ReplaceEverywhere { from: copy },
            },
            tag: Some(tag),
            function,
            kinds: Vec::new(),
            replacing: Some(number),
            accessory: None,
        })
    }

    /// `part.add_to` (Add to a device… on a part of Parts, doc 07 §5.11): the chooser list (doc 16a §6.22) of the
    /// project's devices in natural tag order; Enter adds the open part to the chosen one ([`Self::add_open_part_to`]).
    pub(crate) fn act_part_add_to(&mut self) -> Outcome {
        let Some(session) = self.project_session() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let q = session.query();
        // Every device that takes a part (not a terminal, a strip or a cable), by its tag and what it is.
        let mut rows: Vec<ChooserRow> = (q.devices().iter())
            .filter(|(id, _)| session.takes_added_part(id.as_uuid()))
            .map(|(id, _)| ChooserRow {
                name: session.device_tag(id.as_uuid()).unwrap_or_default(),
                kind: self.device_row_what(id.as_uuid()),
                value: ChooserValue::AddPart {
                    device: id.to_string(),
                },
            })
            .filter(|r| !r.name.is_empty())
            .collect();
        rows.sort_by(|a, b| crate::shell::natural::natural_cmp(&a.name, &b.name));
        if rows.is_empty() {
            return Outcome::refused(key!("reason-part-add-no-device"));
        }
        self.palette = None;
        self.tools.picker = None;
        self.tools.chooser = Some(Chooser::new(
            strings::text(key!("chooser-add-part-question")).to_owned(),
            rows,
            0,
        ));
        Outcome::Done
    }

    /// The part open in Parts added to `device` (its ID text): `part.assign` mode `append`, the command's notices and
    /// Undo in the toast.
    pub(in crate::shell) fn add_open_part_to(&mut self, device: &str) -> Outcome {
        let Ok(device) = device.parse::<Uuid>() else {
            return failed(key!("error-bad-param"), &["device"]);
        };
        let Some(sheet) = self
            .parts_place()
            .and_then(|pl| pl.sheet.as_ref())
            .map(|o| o.sheet.clone())
        else {
            return Outcome::refused(key!("reason-no-parts-place"));
        };
        let Some(session) = self.project_session() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let pick = match (session.held_part_number(sheet.copy), sheet.source) {
            (Some(_), _) => PartPick::Held(sheet.copy),
            (None, Some((library, item))) => PartPick::Library { library, item },
            (None, None) => return Outcome::refused(key!("reason-part-unused-here")),
        };
        let target = PartTarget::Devices {
            devices: vec![device],
            mode: AssignMode::Append,
        };
        let cmd = match session.part_pick_command(&target, &pick) {
            Ok(cmd) => cmd,
            Err(e) => return api_refusal(e),
        };
        let out = self.run_commit(&cmd);
        if matches!(out, Outcome::Done) {
            let sentences = self.notice_sentences();
            if !sentences.is_empty() {
                let undo = self.undo_offer();
                self.notes
                    .push(crate::notifications::Note::of("edit", sentences).offering([undo]));
            }
        }
        out
    }

    /// Remove part on the Part row of the added part `index` of the property grid's devices (doc 07 §5.11): their
    /// part uses without it (`fields.set` of `parts`); its functions that are neither drawn nor wired go with it, one
    /// that is drawn or wired refuses the step in words.
    pub(in crate::shell) fn remove_part_use(&mut self, index: usize) -> Outcome {
        let Some(section) = self
            .property_grid
            .sheet()
            .and_then(|s| {
                s.sections
                    .iter()
                    .find(|s| s.kind == "device" && !s.targets.is_empty())
            })
            .cloned()
        else {
            return Outcome::refused(key!("reason-part-choose-target"));
        };
        let Some(ew_api::output::RowValue::One { json, .. }) = section
            .rows
            .iter()
            .find(|r| r.ty.is_part_uses())
            .map(|r| r.value.clone())
        else {
            return Outcome::refused(key!("reason-part-choose-target"));
        };
        let mut uses = json.as_array().cloned().unwrap_or_default();
        if index >= uses.len() {
            return failed(key!("error-bad-param"), &["index"]);
        }
        uses.remove(index);
        let command = SetFields {
            kind: KindName::Device,
            targets: section.targets.iter().copied().map(Id::from_uuid).collect(),
            path: "parts".to_owned(),
            value: Value::Array(uses),
            copies: Vec::new(),
        };
        let (out, notices) = self.run_logged_or_commit(&command, None);
        if out == Outcome::Done {
            let sentences: Vec<String> = notices.iter().map(|n| strings::sentence(n)).collect();
            let text = if sentences.is_empty() {
                strings::text(key!("toast-part-removed")).to_owned()
            } else {
                sentences.join(" ")
            };
            self.notify(text, true);
        }
        out
    }

    /// Opens the part dialog for `t` with its offers.
    fn open_part_chooser(&mut self, t: Target) -> Outcome {
        // The part has to fit the devices whose own part it becomes; one that stands beside them has no function to fit.
        // Either way it has to take what the use it replaces has wired.
        let (devices, added) = (self.project.as_ref())
            .map(|p| {
                (
                    p.session.own_devices(&t.target),
                    p.session.added_replaced(&t.target),
                )
            })
            .unwrap_or_default();
        let function = t.function.filter(|_| !devices.is_empty());
        let in_use = match &t.target {
            PartTarget::Devices { mode, .. } => mode.replaced().filter(|from| {
                (self.project.as_ref()).is_some_and(|p| p.session.placeholder_users(*from).is_none())
            }),
            PartTarget::Port { function, idx } => (self.project.as_ref())
                .and_then(|p| p.session.closed_port(*function, *idx)?.part)
                .map(|part| part.copy.as_uuid()),
            _ => None,
        };
        let plugs = matches!(t.target, PartTarget::Port { .. });
        let chooser = PartChooser {
            target: t.target,
            target_text: t.text,
            tag: t.tag,
            query: PartOfferQuery {
                function,
                devices,
                added,
                kinds: t.kinds,
                accessory: t.accessory,
                plugs,
                // The parts that can stand there; the others on request (doc 07 §5.11).
                fits_only: true,
                ..PartOfferQuery::default()
            },
            offers: Vec::new(),
            misfits: Vec::new(),
            cursor: None,
            naming: false,
            unplace: false,
            take_off: Default::default(),
            replacing: t.replacing,
            another: in_use.is_some(),
            standing: 0,
            in_use,
            in_use_changes: false,
            in_use_asked: None,
            notes: Vec::new(),
        };
        let out = self.open_dialog(Dialog::Parts(PartsDialog::PartChoose(Box::new(chooser))));
        self.part_refresh();
        out
    }

    /// `part.search {text?, kind?, category?, fits?, view?, inactive?}`: changes the query of the open dialog; `on_rail`
    /// sets the rail's choice, `take_off` (an added part's row: the part, then `/` and the part replaced that names it
    /// where one does, each by its copy's ID or its number) with `off` its Take off box, `row` the active row
    /// (doc 07 §5.11).
    pub(crate) fn act_part_search(&mut self, p: &Map<String, Value>) -> Outcome {
        let text = |name: &str| string_param(p, name).map(|v| v.map(str::to_owned));
        let (t, kind, category, view) = match (text("text"), text("kind"), text("category"), text("view")) {
            (Ok(a), Ok(b), Ok(c), Ok(d)) => (a, b, c, d),
            (Err(e), ..) | (_, Err(e), ..) | (_, _, Err(e), _) | (.., Err(e)) => return e,
        };
        let view = match view.as_deref().map(OfferView::from_word) {
            Some(None) => return failed(key!("error-bad-param"), &["view"]),
            Some(Some(v)) => Some(v),
            None => None,
        };
        // An added part's Take off box (doc 07 §5.11): its row by the added part, then after a `/` the part replaced that
        // names it where one does; each by its copy's ID, as the row gives it, or by its number.
        let take_off = match or_return!(string_param(p, "take_off")) {
            Some(row) => {
                let copy = |part: &str| {
                    (self.part_chooser().zip(self.project_session())).and_then(|(c, session)| {
                        let PartTarget::Devices { devices, .. } = &c.target else {
                            return None;
                        };
                        let used =
                            |id: &Uuid| (session.part_users(*id).iter()).any(|(d, _)| devices.contains(d));
                        (part.trim().parse::<Uuid>().ok().filter(used)).or_else(|| {
                            (devices.iter()).find_map(|d| session.device_copy_numbered(*d, part.trim()))
                        })
                    })
                };
                let key = match row.split_once('/') {
                    Some((part, by)) => copy(part).zip(copy(by).map(Some)),
                    None => copy(row).map(|c| (c, None)),
                };
                let Some(key) = key else {
                    return failed(key!("error-bad-param"), &["take_off"]);
                };
                // A part of the devices the right side has no row for (the device's own part, a row of another
                // choice): a box no one can tick.
                let rows = (self.state().part_plan.as_ref())
                    .and_then(|p| p.plan.as_ref())
                    .is_some_and(|plan| plan.added.iter().any(|r| r.key == key));
                if !rows {
                    return Outcome::Refused {
                        reason: strings::keyed(
                            key!("reason-part-take-off-no-row"),
                            vec![ew_api::TextArg::Plain(row.to_owned())],
                        ),
                    };
                }
                Some(key)
            }
            None => None,
        };
        let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = &mut self.dialog else {
            return Outcome::refused(key!("reason-no-part-dialog"));
        };
        if let Some(key) = take_off {
            c.take_off.insert(key, flag(p, "off"));
            return Outcome::Done;
        }
        // The active row (1-based), as the window moves it: what follows is planned for it.
        if let Some(v) = p.get("row") {
            match v
                .as_u64()
                .and_then(|i| usize::try_from(i).ok())
                .filter(|i| (1..=c.offers.len()).contains(i))
            {
                Some(i) => c.cursor = Some(i - 1),
                None => return failed(key!("error-bad-param"), &["row"]),
            }
            return Outcome::Done;
        }
        if let Some(t) = t {
            c.query.text = t;
        }
        if let Some(k) = kind {
            c.query.kinds = if k.is_empty() || k == "all" {
                Vec::new()
            } else {
                k.split('|').map(|x| x.trim().to_owned()).collect()
            };
        }
        if let Some(cat) = category {
            c.query.category = if cat.is_empty() || cat == "all" {
                Vec::new()
            } else {
                cat.split('/').map(|x| x.trim().to_owned()).collect()
            };
        }
        if p.contains_key("fits") {
            c.query.fits_only = flag(p, "fits");
        }
        if p.contains_key("inactive") {
            c.query.include_inactive = flag(p, "inactive");
        }
        if let Some(v) = view {
            c.query.view = v;
        }
        match string_param(p, "on_rail") {
            Ok(Some("unplace")) => c.unplace = true,
            Ok(Some(_)) => c.unplace = false,
            _ => {}
        }
        if p.contains_key("on_rail") {
            return Outcome::Done;
        }
        c.cursor = None;
        self.part_refresh();
        Outcome::Done
    }

    /// Replace part… on a strip's accessory row by a number its list does not offer: the strip edit's own refusal where
    /// it has one (a part that says another kind: "RV-CV-2 is a cover, not an end plate.", doc 08 §4).
    fn accessory_pick_refusal(&self, target: &PartTarget, text: &str) -> Option<Outcome> {
        let session = &self.project.as_ref()?.session;
        let edit = match target {
            PartTarget::AccessoryPart { strip, index } => ew_api::output::StripEdit::AccessoryPart {
                strip: *strip,
                index: *index,
                part: text.to_owned(),
            },
            PartTarget::Choice { strip, of } => ew_api::output::StripEdit::Choice {
                strip: *strip,
                of: *of,
                part: Some(text.to_owned()),
            },
            _ => return None,
        };
        match session.strip_edit(&edit) {
            Err(e @ ew_api::output::StripEditError::Invalid(_)) => {
                Some(crate::shell::refusals::strip_refusal(e))
            }
            _ => None,
        }
    }

    /// The offer `index` (1-based), else the held part whose copy ID `part` is, else the offer the part text names, else
    /// the active row.
    fn part_offer_param(&self, p: &Map<String, Value>) -> Result<PartOffer, Outcome> {
        let c = self
            .part_chooser()
            .ok_or(Outcome::refused(key!("reason-no-part-dialog")))?;
        if let Some(v) = p.get("index") {
            let i = v
                .as_u64()
                .and_then(|i| usize::try_from(i).ok())
                .filter(|i| *i >= 1)
                .ok_or_else(|| failed(key!("error-bad-param"), &["index"]))?;
            return (c.offers.get(i - 1))
                .filter(|_| i <= c.shown())
                .cloned()
                .ok_or(Outcome::refused(key!("reason-part-choose-none")));
        }
        // A part named by its number is found among every offer, those that cannot stand there too: a script names a
        // part, not a row of the list.
        if let Some(text) = string_param(p, "part")? {
            // A held part by its copy's ID, as Save and use for names the part just saved: another maker's part of the
            // same number is not this one.
            let held = text.parse::<Uuid>().ok().map(PartPick::Held);
            if let Some(o) = c.offers.iter().find(|o| Some(&o.pick) == held.as_ref()) {
                return Ok(o.clone());
            }
            let hits: Vec<&PartOffer> = c
                .offers
                .iter()
                .filter(|o| matches_text(text, &o.part_number, &o.manufacturer, &o.description))
                .collect();
            return match hits.as_slice() {
                [one] => Ok((*one).clone()),
                [] => Err((self.accessory_pick_refusal(&c.target, text))
                    .unwrap_or_else(|| failed(key!("error-part-unknown"), &[text]))),
                many => Err(failed(
                    key!("error-accessory-part-ambiguous"),
                    &[&many
                        .iter()
                        .map(|o| format!("{} ({}) \u{b7} {}", o.part_number, o.manufacturer, o.description))
                        .collect::<Vec<_>>()
                        .join("; ")],
                )),
            };
        }
        c.cursor
            .and_then(|i| c.offers.get(i))
            .cloned()
            .ok_or(Outcome::refused(key!("reason-part-choose-none")))
    }

    /// `part.pick {index?, part?, add?}` (Enter): commits the choice and records a library part as recently used; `part`
    /// a held part's copy ID or a text that names one offer (its number); `add` adds the part to the device instead of
    /// replacing its part ("Add it to -Q1 instead").
    pub(crate) fn act_part_pick(&mut self, p: &Map<String, Value>) -> Outcome {
        let offer = or_return!(self.part_offer_param(p));
        // A row the list greys is refused in the words Replace is greyed with there. A script that names a part, not a
        // row, is refused the one the devices have now, which changes nothing.
        let greyed = |c: &PartChooser| {
            let row = c.offers.iter().position(|o| *o == offer)?;
            if p.contains_key("part") {
                c.already_has(row)
            } else {
                c.greyed(row)
            }
        };
        if !flag(p, "add")
            && let Some(said) = self.part_chooser().and_then(greyed)
        {
            return Outcome::Refused {
                reason: ew_api::Text::bare(said.as_str()),
            };
        }
        // What the right side said: the dialog's plan of the row picked, with the rail's choice and the added parts
        // taken off as their boxes stand, the one Apply commits.
        let planned = (self.part_chooser())
            .filter(|c| !flag(p, "add") && !c.adds())
            .and_then(|c| c.offers.iter().position(|o| *o == offer))
            .and_then(|row| self.planned_plan(row));
        let Some(c) = self.part_chooser() else {
            return Outcome::Done;
        };
        let Some(project) = &self.project else {
            return Outcome::Done;
        };
        let adds = flag(p, "add") || c.adds();
        let pick_target = if adds {
            match &c.target {
                PartTarget::Devices { devices, .. } => PartTarget::Devices {
                    devices: devices.clone(),
                    mode: AssignMode::Append,
                },
                other => other.clone(),
            }
        } else {
            c.target.clone()
        };
        // A cabinet chosen for an enclosure's device changes the enclosure with its plate and its surfaces, one step,
        // its card first (doc 12 §3.1).
        if !adds
            && let PartTarget::Devices { devices, .. } = &pick_target
            && let [device] = devices.as_slice()
            && let Some(plan) = project.session.enclosure_part_plan(*device, &offer.pick)
        {
            return match plan {
                Ok(plan) => self.enclosure_part_card(plan),
                Err(e) => api_refusal(e),
            };
        }
        let plan = planned.filter(|_| !adds);
        let mut cmd = match (
            &plan,
            project.session.part_pick_command(&pick_target, &offer.pick),
        ) {
            (Some(plan), _) => plan.command.clone(),
            (None, Ok(cmd)) => cmd,
            (None, Err(e)) => return api_refusal(e),
        };
        if c.unplace && plan.is_none() {
            // A command that cannot be written with `unplace` is refused, never committed without it.
            match cmd.parse::<AssignPart>() {
                Ok(Some(assign)) => match AnyCommand::of(&AssignPart {
                    on_rail: OnRail::Unplace,
                    ..assign
                }) {
                    Ok(made) => cmd = made,
                    Err(e) => return crate::shell::tools::command_failed(&e, &cmd.params),
                },
                Ok(None) => {}
                Err(e) => return crate::shell::tools::command_failed(&e, &cmd.params),
            }
        }
        // The drawing of a device whose new part draws otherwise: drawn anew, or as it was; then the added parts the
        // step takes off.
        let stays = (plan.as_ref())
            .and_then(|plan| plan.drawn.as_ref())
            .map(|d| strings::render(&drawing_words(c.tag.as_deref().unwrap_or_default(), d)));
        let taken: Vec<String> = (plan.iter().flat_map(|plan| &plan.added))
            .filter(|r| !r.taken.is_empty())
            .map(|r| r.number.clone())
            .collect();
        let taken = (!taken.is_empty()).then(|| {
            strings::format(
                if taken.len() == 1 {
                    key!("toast-part-taken-off")
                } else {
                    key!("toast-part-taken-off-many")
                },
                &[&strings::and_list(&taken)],
            )
        });
        // What was done: the devices and the part they have now (doc 07 §5.11); an added part says so in the command's
        // own notices.
        let chosen = match &pick_target {
            PartTarget::Devices { devices, .. } if !devices.is_empty() && !adds => Some(strings::format(
                if devices.len() == 1 {
                    key!("toast-part-chosen")
                } else {
                    key!("toast-part-chosen-many")
                },
                &[
                    // More than a toast has room for are counted: what follows them (the part, what went with the
                    // old one) is read.
                    &if devices.len() > TOAST_DEVICES {
                        strings::format(key!("part-choose-target-devices"), &[&devices.len().to_string()])
                    } else {
                        self.device_words(devices.iter().copied()).join(", ")
                    },
                    &offer.part_number,
                ],
            )),
            // A strip's accessory or end bracket: the row and the part it has now.
            PartTarget::Choice { .. } | PartTarget::AccessoryPart { .. } => Some(
                strings::sentence_start(&strings::format(
                    key!("toast-accessory-part-chosen"),
                    &[&c.target_text, &offer.part_number],
                ))
                .into_owned(),
            ),
            _ => None,
        };
        // An accessory replaced on every strip that carries it: a card listing the strips first, applied in one step.
        if let PartTarget::StripAccessories { from } = &pick_target {
            let rows = (project.session.accessory_strips(*from).into_iter())
                .map(|(_, tag)| crate::preview::PreviewNotice::line(ew_api::Text::bare(tag.as_str())))
                .collect();
            self.dialog = None;
            let origin = crate::shell::CardOrigin::Bulk {
                rows,
                lead: None,
                made: None,
                title: None,
            };
            return self.preview_host_card_as(&cmd, key!("reason-accessory-replace"), origin);
        }
        // The device a part is added to, with the numbers of its added parts before: the new one is the number that
        // was not there.
        let adding = match &pick_target {
            PartTarget::Devices { devices, .. } if adds => {
                devices.first().map(|d| (*d, project.session.added_numbers(*d)))
            }
            _ => None,
        };
        // A strip's accessory or end bracket: what its new length does on the layout, said in the toast too, and the
        // step named Replace part.
        let strip = match &pick_target {
            PartTarget::Choice { strip, .. } | PartTarget::AccessoryPart { strip, .. } => Some(*strip),
            _ => None,
        };
        let follows = strip
            .and_then(|s| project.session.layout_plan(&cmd, &[s]))
            .map(|plan| {
                (plan.sentences().iter())
                    .map(|t| strings::sentence(&strings::render(t)))
                    .collect()
            })
            .unwrap_or_else(Vec::new);
        let before = self.history_cursor();
        let out = self.run_commit(&cmd);
        self.name_step(before, strip.map(|_| key!("action-part-replace")));
        if matches!(out, Outcome::Done) {
            self.dialog = None;
            // A closed port and the plug it has now, which the project holds from here on.
            let plugged: Vec<String> = (self.project_session().into_iter())
                .flat_map(|s| s.closed_words(&ew_api::plugs::closes_of(&cmd)))
                .map(|t| strings::render(&t))
                .collect();
            // What the choice did, and beside the part, with Undo (doc 07 §5.11: wires that take another size, a card
            // that joins a station).
            let mut sentences = self.notice_sentences();
            sentences.splice(
                0..0,
                chosen
                    .into_iter()
                    .chain(plugged)
                    .chain(taken)
                    .chain(stays)
                    .chain(follows),
            );
            if !sentences.is_empty() {
                let mut offers = Vec::new();
                // Place contact arms a contact of the part just added, never one of the device's own part.
                if let Some((dev, before)) = adding
                    && let Some(project) = &self.project
                    && let Some(n) =
                        (project.session.added_numbers(dev).into_iter()).find(|n| !before.contains(n))
                    && let Some((fn_id, _slot)) = (project.session.unplaced_contacts(dev).into_iter())
                        .find(|(f, _)| project.session.function_added(*f) == Some(n))
                {
                    offers.push(Some(
                        crate::notifications::Offer::steps(
                            "place_contact",
                            key!("toast-place-contact"),
                            crate::notifications::Validity::Session { epoch: project.epoch },
                            vec![("place.pick", serde_json::json!({ "function": fn_id.to_string() }))],
                        )
                        .once(),
                    ));
                }
                offers.push(self.undo_offer());
                self.notes
                    .push(crate::notifications::Note::of("edit", sentences).offering(offers));
            }
            if let Some(item) = offer.item {
                self.settings.record_part_use(&item_text(item));
                self.save_settings();
            }
        }
        out
    }

    /// The dialog's plan of row `row` (0-based), made the active row ([`Self::sync_part_plan`]): `None` where the choice
    /// is not a replacement planned so.
    fn planned_plan(&mut self, row: usize) -> Option<std::sync::Arc<ew_api::part_replace::ReplacePlan>> {
        if let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = &mut self.dialog {
            c.cursor = Some(row);
        }
        self.sync_part_plan();
        self.state().part_plan.as_ref()?.plan.clone()
    }

    /// `part.placeholder {description?}` (Type not known yet… in the part dialog, doc 07 §3.3; also in the command search
    /// and the Parts row's menu, where the part dialog of the selection opens first): gives the dialog's devices a
    /// placeholder part described by `description` in the dialog's mode, as Choose would give them a part, and closes
    /// the dialog; without `description` the dialog's field for it opens. A bridge's or an accessory's part is refused: a
    /// placeholder is a device's.
    pub(crate) fn act_part_placeholder(&mut self, p: &Map<String, Value>) -> Outcome {
        let description = match string_param(p, "description") {
            Ok(d) => d.map(str::to_owned),
            Err(e) => return e,
        };
        // Without the dialog (the command search, the Parts row's menu): the part dialog of the selection opens.
        if self.part_chooser().is_none() {
            let out = self.act_part_choose(&Map::new());
            if out != Outcome::Done {
                return out;
            }
        }
        // Without a description its field opens, to be named.
        let Some(description) = description else {
            if let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = &mut self.dialog {
                c.naming = true;
            }
            return Outcome::Done;
        };
        let Some(c) = self.part_chooser() else {
            return Outcome::refused(key!("reason-no-part-dialog"));
        };
        let PartTarget::Devices { devices, mode } = &c.target else {
            return Outcome::refused(key!("reason-part-placeholder-target"));
        };
        let Some(project) = &self.project else {
            return Outcome::Done;
        };
        let cmd = match project.session.placeholder_command(devices, *mode, &description) {
            Ok(cmd) => cmd,
            Err(e) => return api_refusal(e),
        };
        let out = self.run_commit(&cmd);
        if matches!(out, Outcome::Done) {
            self.dialog = None;
        }
        out
    }

    /// `part.favourite {index?}`: toggles a library part among the favourites.
    pub(crate) fn act_part_favourite(&mut self, p: &Map<String, Value>) -> Outcome {
        let offer = or_return!(self.part_offer_param(p));
        let Some(item) = offer.item else {
            return Outcome::refused(key!("reason-part-favourite-local"));
        };
        self.settings.toggle_favourite_part(&item_text(item));
        self.save_settings();
        if let (Some(Dialog::Parts(PartsDialog::PartChoose(c))), Some(Value::Number(n))) =
            (&mut self.dialog, p.get("index"))
        {
            c.cursor = n
                .as_u64()
                .map(|i| usize::try_from(i).unwrap_or(1).saturating_sub(1));
        }
        self.part_refresh();
        Outcome::Done
    }
}

/// A part card's changed members in words, the one place that words a card's rows (never as JSON, never by an
/// identifier): each declared field that changes by its word on the sheet with its values as the sheet shows them
/// ("Mounts on: TS 35 × 7.5", a part by its number, [`declared_changes`]); the sections' interfaces and PLC fields as
/// [`section_changes`] says them; the pins made again as their designations, and what a pin carries and gives where
/// that changes ([`pin_changes`]); the pieces as what the part is drawn as
/// ([`ew_api::part_pieces::drawn_as`]: pins alone that changed are the pins' row); the documents each with what
/// happened to it ([`document_changes`]); any other member by its label. `session` words a reference to a part by its
/// number.
pub(super) fn card_fields(
    session: Option<&ew_api::Session>,
    fields: &[ew_api::FieldChange],
) -> Vec<(ew_api::Text, ew_api::Text, ew_api::Text)> {
    let text = |v: &Option<Value>| {
        ew_api::Text::bare(
            v.as_ref()
                .map_or_else(|| String::new().into(), |v| value_words(session, v)),
        )
    };
    let pins = fields.iter().any(|f| f.member == "cp_pattern");
    fields
        .iter()
        .flat_map(|f| {
            if f.member == "cp_pattern" {
                let mut rows = vec![(
                    strings::keyed(key!("part-field-cps"), Vec::new()),
                    ew_api::Text::bare(designations(f.old.as_ref())),
                    ew_api::Text::bare(designations(f.new.as_ref())),
                )];
                rows.extend(pin_changes(f.old.as_ref(), f.new.as_ref()));
                return rows;
            }
            if f.member == "documents" {
                return document_changes(f.old.as_ref(), f.new.as_ref());
            }
            if f.member == "function_template" {
                let drawn = |v: &Option<Value>| {
                    ew_api::part_pieces::drawn_as(session, v.as_ref())
                        .unwrap_or_else(|| ew_api::Text::bare(String::new()))
                };
                let (old, new) = (drawn(&f.old), drawn(&f.new));
                if pins || old != new {
                    return vec![(member_text("function_template[].fndef"), old, new)];
                }
            }
            let mut rows = declared_changes(session, &f.member, f.old.as_ref(), f.new.as_ref());
            if f.member == "sections" {
                rows.extend(section_changes(f.old.as_ref(), f.new.as_ref()));
            }
            // Where a part's data came from (a file's hash, a date) is nothing a person reads.
            if rows.is_empty() && f.member != "meta" {
                rows.push((member_text(&f.member), text(&f.old), text(&f.new)));
            }
            rows
        })
        // A value that reads the same before and after is no change a person sees.
        .filter(|(_, old, new)| old != new)
        .collect()
}

/// What each pin carries and gives, `old` and `new` the stored pins: a row per value ("+24V \u{b7} Gives"). Both choose
/// the colour of the wires at the pin.
fn pin_changes(old: Option<&Value>, new: Option<&Value>) -> Vec<(ew_api::Text, ew_api::Text, ew_api::Text)> {
    let words = |text: Option<String>| {
        let text = text.filter(|t| !t.is_empty());
        text.map_or_else(
            || strings::keyed(key!("symbol-role-none"), Vec::new()),
            ew_api::Text::bare,
        )
    };
    let role = |p: &PinRow| (!p.role.is_empty()).then(|| role_words(&p.role));
    let held = pattern_rows(old);
    let mut out = Vec::new();
    for pin in pattern_rows(new) {
        let was = held.iter().find(|p| p.idx == pin.idx);
        for (field, old, new) in [
            (
                key!("part-field-cp-pattern-potential-role"),
                was.and_then(role),
                role(&pin),
            ),
            (
                key!("part-field-cp-pattern-output-voltage"),
                was.map(|p| p.gives.clone()),
                Some(pin.gives.clone()),
            ),
        ] {
            let of = vec![pin.name.as_str().into(), strings::keyed(field, Vec::new()).into()];
            out.push((
                strings::keyed(key!("part-card-field-of"), of),
                words(old),
                words(new),
            ));
        }
    }
    out
}

/// The declared fields of part member `member` that differ between its values `old` and `new`, each by its word with
/// both values as the sheet shows them; a table (Comes with, Doors, Holes) as one row of its rows' cells.
fn declared_changes(
    session: Option<&ew_api::Session>,
    member: &str,
    old: Option<&Value>,
    new: Option<&Value>,
) -> Vec<(ew_api::Text, ew_api::Text, ew_api::Text)> {
    use ew_api::part_fields::PART_FIELDS;
    let wrap = |v: Option<&Value>| {
        let mut m = serde_json::Map::new();
        m.insert(member.to_owned(), v.cloned().unwrap_or(Value::Null));
        Value::Object(m)
    };
    let (a, b) = (wrap(old), wrap(new));
    let at = |v: &'_ Value, path: &str| -> Option<Value> {
        path.split('.')
            .try_fold(v, |v, m| v.get(m))
            .filter(|v| !v.is_null())
            .cloned()
    };
    let ours = |path: &str| {
        path == member || path.starts_with(&format!("{member}.")) || path.starts_with(&format!("{member}[]."))
    };
    let mut out = Vec::new();
    let mut tables: Vec<&str> = Vec::new();
    for f in PART_FIELDS.iter().filter(|f| ours(f.path)) {
        if let Some((table, _)) = f.path.split_once("[].") {
            if tables.contains(&table) {
                continue;
            }
            tables.push(table);
            let columns: Vec<&str> = (PART_FIELDS.iter())
                .filter_map(|c| c.path.strip_prefix(table)?.strip_prefix("[]."))
                .collect();
            let rows = |v: &Value| -> ew_api::TextArg {
                let items = at(v, table);
                let items = items
                    .as_ref()
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                strings::joined(
                    items
                        .iter()
                        .map(|item| {
                            strings::joined(
                                (columns.iter())
                                    .filter_map(|c| {
                                        let cell = item.get(*c).filter(|v| !v.is_null())?;
                                        let words =
                                            field_value_words(session, &format!("{table}[].{c}"), cell);
                                        (!says_nothing(&words)).then_some(words)
                                    })
                                    .collect(),
                                " \u{b7} ",
                            )
                        })
                        .collect(),
                    "; ",
                )
            };
            let (x, y) = (rows(&a), rows(&b));
            if x != y {
                out.push((
                    strings::keyed(Key::run_time(f.word), Vec::new()),
                    ew_api::Text::bare(x),
                    ew_api::Text::bare(y),
                ));
            }
            continue;
        }
        let (x, y) = (at(&a, f.path), at(&b, f.path));
        if x != y {
            let words = |v: Option<Value>| {
                ew_api::Text::bare(v.map_or_else(
                    || String::new().into(),
                    |v| field_value_words(session, f.path, &v),
                ))
            };
            out.push((
                strings::keyed(Key::run_time(f.word), Vec::new()),
                words(x),
                words(y),
            ));
        }
    }
    out
}

/// A part's documents that differ between `old` and `new`, a row each under the group's word: the document by its title
/// and kind, and what happened to it (added, taken off, another file, title, kind or address). Never a file's hash or
/// its name.
fn document_changes(
    old: Option<&Value>,
    new: Option<&Value>,
) -> Vec<(ew_api::Text, ew_api::Text, ew_api::Text)> {
    // Which documents are one: by what they hold, then by title and kind, then by title.
    const ONE: [fn(&Value) -> Value; 3] = [
        |d| {
            d.get("url")
                .or_else(|| d.pointer("/file/sha256"))
                .cloned()
                .unwrap_or_default()
        },
        |d| serde_json::json!([d.get("title"), d.get("kind")]),
        |d| serde_json::json!(d.get("title")),
    ];
    let list = |v: Option<&Value>| v.and_then(Value::as_array).cloned().unwrap_or_default();
    let (mut old, mut new) = (list(old), list(new));
    old.retain(|d| new.iter().position(|n| n == d).map(|i| new.remove(i)).is_none());
    let mut pairs = Vec::new();
    for by in ONE {
        old.retain(|a| match new.iter().position(|b| by(a) == by(b)) {
            Some(i) => {
                pairs.push((a.clone(), new.remove(i)));
                false
            }
            None => true,
        });
    }
    let title = |d: &Value| {
        d.get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    // A stored part leaves out the kind `document`.
    fn kind_of(d: &Value) -> &str {
        d.get("kind").and_then(Value::as_str).unwrap_or("document")
    }
    let kind = |d: &Value| strings::field_choice_arg("part", "documents[].kind", kind_of(d));
    // A title that is its kind's word says the kind already.
    let named = |d: &Value| {
        let word = strings::field_choice_text("part", "documents[].kind", kind_of(d));
        if title(d).eq_ignore_ascii_case(&word) {
            ew_api::Text::bare(title(d))
        } else {
            strings::keyed(key!("part-document-card"), vec![title(d).into(), kind(d)])
        }
    };
    let word = |key, args| ew_api::TextArg::from(strings::keyed(key, args));
    let label = || {
        let group = ew_api::part_fields::Group::Documents.word();
        strings::keyed(Key::run_time(group), Vec::new())
    };
    let changed = pairs.iter().filter_map(|(a, b)| {
        let mut happened = Vec::new();
        if a.get("url") != b.get("url") {
            happened.push(word(key!("part-document-other-address"), Vec::new()));
        } else if a.pointer("/file/sha256") != b.pointer("/file/sha256") {
            happened.push(word(key!("part-document-other-file"), Vec::new()));
        }
        if title(a) != title(b) {
            happened.push(word(key!("part-document-other-title"), vec![title(b).into()]));
        }
        if a.get("kind") != b.get("kind") {
            happened.push(word(key!("part-document-other-kind"), vec![kind(b)]));
        }
        (!happened.is_empty()).then(|| (named(a), strings::joined(happened, ", ")))
    });
    let taken_off = (old.iter()).map(|d| (named(d), word(key!("part-document-removed"), Vec::new())));
    let added = (new.iter()).map(|d| (named(d), word(key!("part-document-added"), Vec::new())));
    (changed.chain(taken_off).chain(added))
        .map(|(document, happened)| (label(), document, ew_api::Text::bare(happened)))
        .collect()
}

/// A value of the part member at `path` as the sheet shows it: a choice by its word, a length with its unit, a yes or
/// no, a part by its number; else [`value_words`].
fn field_value_words(session: Option<&ew_api::Session>, path: &str, v: &Value) -> ew_api::TextArg {
    use ew_api::output::FieldType;
    let Some((text, ty)) = session.and_then(|s| s.part_value_text(path, v)) else {
        return value_words(session, v);
    };
    match ty.inner() {
        FieldType::Enum { .. } => strings::field_choice_arg("part", path, &text),
        // A part's length, which no project owns: the window's mark.
        FieldType::Nm => {
            let mm = v
                .as_i64()
                .map_or(text, |nm| strings::mm(i128::from(nm), strings::LengthOf::Library));
            strings::joined(vec![mm.into(), " mm".into()], "")
        }
        FieldType::Bool | FieldType::MlText | FieldType::Text => value_words(session, v),
        _ if text.is_empty() => value_words(session, v),
        _ => text.into(),
    }
}

/// Whether `arg` says nothing: an empty value, or a list of such.
fn says_nothing(arg: &ew_api::TextArg) -> bool {
    match arg {
        ew_api::TextArg::Plain(s) => s.is_empty(),
        ew_api::TextArg::List(l) => l.items.iter().all(says_nothing),
        _ => false,
    }
}

/// A member's value as the part card says it, never as JSON and never by an identifier, as an argument worded where the
/// card is drawn: a text in several languages in the reader's language, a yes or no by key, a list its items joined, a
/// reference to a part by the part's number, a group of members each by its word with its value.
fn value_words(session: Option<&ew_api::Session>, v: &Value) -> ew_api::TextArg {
    match v {
        Value::Null => String::new().into(),
        Value::String(s) => s.clone().into(),
        Value::Bool(b) => {
            strings::keyed(if *b { key!("props-yes") } else { key!("props-no") }, Vec::new()).into()
        }
        Value::Number(n) => n.to_string().into(),
        Value::Array(items) => strings::joined(
            items
                .iter()
                .map(|v| value_words(session, v))
                .filter(|w| !says_nothing(w))
                .collect(),
            ", ",
        ),
        Value::Object(m) if m.contains_key("library") && m.contains_key("item") => session
            .and_then(|s| s.part_value_text("accessories[].part", v))
            .map(|(t, _)| t)
            .unwrap_or_default()
            .into(),
        Value::Object(m)
            if !m.is_empty() && m.values().all(Value::is_string) && m.keys().all(|k| k.len() <= 5) =>
        {
            serde_json::from_value::<ew_api::symbols::MlText>(v.clone())
                .map_or_else(|_| String::new().into(), ew_api::TextArg::Ml)
        }
        Value::Object(m) => strings::joined(
            m.iter()
                .map(|(k, v)| (k, value_words(session, v)))
                .filter(|(_, w)| !says_nothing(w))
                .map(|(k, w)| strings::joined(vec![member_text(k).into(), w], " "))
                .collect(),
            ", ",
        ),
    }
}

/// A member of a part as the part card names it: its declared word, else its field label as the grid makes it, by key,
/// worded where the card is drawn.
fn member_text(member: &str) -> ew_api::Text {
    declared_text(member).unwrap_or_else(|| strings::field_label_text("part", member))
}

/// The designations of a CP pattern, joined by commas; empty for none.
fn designations(pattern: Option<&Value>) -> String {
    pattern
        .and_then(Value::as_array)
        .map(|cps| {
            cps.iter()
                .filter_map(|c| c.get("designation").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

/// Whole numbers as runs ("1-32, 40"), as the Allowed slots field takes them.
fn runs(numbers: &[u64]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < numbers.len() {
        let mut j = i;
        while j + 1 < numbers.len() && numbers[j + 1] == numbers[j] + 1 {
            j += 1;
        }
        out.push(if j > i {
            format!("{}-{}", numbers[i], numbers[j])
        } else {
            numbers[i].to_string()
        });
        i = j + 1;
    }
    out.join(", ")
}

/// A scalar of a part section in words: a string as it is, a number as its digits; empty for anything else.
fn scalar(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// The interfaces of a bus section by their (interface, port label), in list order, the first of each pair.
fn interfaces(bus: Option<&Value>) -> Vec<((String, String), Value)> {
    let mut out: Vec<((String, String), Value)> = Vec::new();
    for p in bus
        .and_then(|b| b.get("ports"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let key = (scalar(p.get("interface")), scalar(p.get("port_label")));
        if !out.iter().any(|(k, _)| *k == key) {
            out.push((key, p.clone()));
        }
    }
    out
}

/// An interface's socket count in words ("8 ports", "1 port"); one where it counts none.
fn ports_words(p: &Value) -> ew_api::Text {
    let n = p
        .get("ports")
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(1);
    strings::counted(crate::count_key!("part-change-ports"), n, Vec::new())
}

/// An interface in words: its bus, its role and its socket count ("PROFINET, Device, 8 ports").
fn interface_words(p: &Value) -> ew_api::Text {
    let choice = |member: &str| {
        strings::field_choice_arg("function", &format!("bus_port.{member}"), &scalar(p.get(member)))
    };
    ew_api::Text::bare(strings::joined(
        vec![choice("bus"), choice("role"), ports_words(p).into()],
        ", ",
    ))
}

/// The changes of a part's `sections` in words (never as JSON): per interface of the bus
/// section that comes, goes or changes, "Interface X1: 8 ports → 6 ports" (its socket count alone when nothing else
/// of it changes, else its bus, role and count); per field of the PLC section Parts shows ("Channels: 8 →
/// 16", "Pin pattern: {n+1} → X2:{n+1}"), the I/O ranges and bit map that follow the channels left out; anything else
/// as one line "Other part data".
fn section_changes(
    old: Option<&Value>,
    new: Option<&Value>,
) -> Vec<(ew_api::Text, ew_api::Text, ew_api::Text)> {
    let bare = |s: String| ew_api::Text::bare(s);
    let mut out = Vec::new();
    let empty = Value::Null;
    let (old, new) = (old.unwrap_or(&empty), new.unwrap_or(&empty));
    let (a, b) = (interfaces(old.get("bus")), interfaces(new.get("bus")));
    let mut keys: Vec<&(String, String)> = a.iter().map(|(k, _)| k).collect();
    keys.extend(
        b.iter()
            .map(|(k, _)| k)
            .filter(|k| !a.iter().any(|(x, _)| x == *k)),
    );
    let strip = |p: &Value| {
        let mut p = p.clone();
        if let Some(m) = p.as_object_mut() {
            m.remove("ports");
        }
        p
    };
    for key in keys {
        let x = a.iter().find(|(k, _)| k == key).map(|(_, p)| p);
        let y = b.iter().find(|(k, _)| k == key).map(|(_, p)| p);
        if x == y {
            continue;
        }
        let label = if key.1.is_empty() {
            key.0.clone()
        } else {
            format!("{} {}", key.0, key.1)
        };
        let only_ports = matches!((x, y), (Some(x), Some(y)) if strip(x) == strip(y));
        let words = |p: Option<&Value>| match p {
            None => bare(String::new()),
            Some(p) if only_ports => ports_words(p),
            Some(p) => interface_words(p),
        };
        out.push((
            strings::keyed(key!("part-change-interface"), vec![label.as_str().into()]),
            words(x),
            words(y),
        ));
    }
    let (p, q) = (old.get("plc").unwrap_or(&empty), new.get("plc").unwrap_or(&empty));
    let plc: [(&str, Key<'static>); 9] = [
        ("/role", key!("part-plc-role")),
        ("/channels/kind", key!("part-plc-kind")),
        ("/channels/count", key!("part-plc-count")),
        ("/more_channels/0/kind", key!("part-plc-kind2")),
        ("/more_channels/0/count", key!("part-plc-count2")),
        ("/channels/data_type", key!("part-plc-data_type")),
        ("/channels/designation", key!("part-plc-designation")),
        ("/pin_of", key!("part-plc-pin_of")),
        ("/limits/max_modules", key!("part-plc-max_modules")),
    ];
    for (path, key) in plc {
        let (x, y) = (p.pointer(path), q.pointer(path));
        if x != y {
            // A role or a channel kind is a choice of the form, in its words ("Station", "DI").
            let words = |v: Option<&Value>| match path {
                "/role" | "/channels/kind" | "/more_channels/0/kind" => {
                    ew_api::Text::bare(strings::choice_arg(&scalar(v)))
                }
                _ => bare(scalar(v)),
            };
            out.push((strings::keyed(key, Vec::new()), words(x), words(y)));
        }
    }
    // The supply pins of every group, as the form lists them.
    for (member, key) in [("l_plus", key!("part-plc-l_plus")), ("m", key!("part-plc-m"))] {
        let pins = |v: &Value| -> String {
            let list: Vec<String> = v
                .get("supply_groups")
                .and_then(Value::as_array)
                .map(|g| {
                    g.iter()
                        .map(|g| scalar(g.pointer(&format!("/cps/{member}"))))
                        .collect()
                })
                .unwrap_or_default();
            list.join(", ")
        };
        if pins(p) != pins(q) {
            out.push((strings::keyed(key, Vec::new()), bare(pins(p)), bare(pins(q))));
        }
    }
    let slots = |v: &Value| -> Vec<u64> {
        v.get("allowed_slots")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_u64).collect())
            .unwrap_or_default()
    };
    if slots(p) != slots(q) {
        out.push((
            strings::keyed(key!("part-plc-slots"), Vec::new()),
            bare(runs(&slots(p))),
            bare(runs(&slots(q))),
        ));
    }
    // What the PLC form does not show, beside the members that follow the channels (the other sections' fields are
    // declared, [`declared_changes`]).
    let rest = |v: &Value| {
        let mut v = v.get("plc").cloned().unwrap_or(Value::Null);
        if let Some(plc) = v.as_object_mut() {
            for k in [
                "role",
                "channels",
                "more_channels",
                "pin_of",
                "limits",
                "allowed_slots",
                "io",
                "bit_of",
                "supply_groups",
            ] {
                plc.remove(k);
            }
        }
        v
    };
    if rest(old) != rest(new) {
        out.push((
            strings::keyed(key!("part-change-other"), Vec::new()),
            bare(String::new()),
            strings::keyed(key!("part-change-other-changed"), Vec::new()),
        ));
    }
    out
}
