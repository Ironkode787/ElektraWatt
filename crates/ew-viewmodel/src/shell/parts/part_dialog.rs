// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The part selection dialog, and the words and presets Parts shares with it.
//!
//! **Choosing**. `part.choose {target?, use?, add?}` opens [`Dialog::PartChoose`] for the property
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

use ew_api::commands::{AssignPart, KindName, OnRail, SetFields};
use ew_api::output::{Id, NavKind, Uuid};
use ew_api::{
    AnyCommand, ApiError, AssignMode, Fit, OfferView, PartDraftError, PartOffer, PartOfferQuery, PartPick,
    PartTarget,
};
use serde_json::{Map, Value};

use crate::key;
use crate::shell::{Dialog, Outcome, ShellModel, failed, flag, string_param};
use crate::strings;
use crate::strings::Key;
use crate::tools::{Chooser, ChooserRow, ChooserValue};

mod targets;

/// The result list shows this many rows at a time.
pub const PART_ROWS: usize = 50;

/// The part selection dialog's state.
#[derive(Clone, PartialEq, Debug)]
pub struct PartChooser {
    /// What the choice is for.
    pub target: PartTarget,
    /// The target in the title's words (`F55`, `the bridge -X1031 BR1`).
    pub target_text: String,
    /// The tag the fit badge names (`F55`); `None` for a strip cell.
    pub tag: Option<String>,
    /// The query; its favourites and recent parts are read from the settings at each search.
    pub query: PartOfferQuery,
    /// The offers of the query.
    pub offers: Vec<PartOffer>,
    /// Why each offer does not fit a cable, in the offers' order; `None` where it fits.
    pub misfits: Vec<Option<String>>,
    /// The active row (0-based); `None` until the person chooses one (Enter took a first row the person had
    /// not chosen).
    pub cursor: Option<usize>,
    /// Whether Type not known yet…'s field opens with the dialog (the command search's Type not known yet…).
    pub naming: bool,
    /// Whether a device placed on a rail is taken off it rather than making room (`part.assign`'s `on_rail`, doc 12
    /// §3.5), as the right side offers where the part does not fit its place.
    pub unplace: bool,
    /// The part replaced in the whole project (Replace in this project…), by its number.
    pub replacing: Option<String>,
    /// Whether the devices' part replaced is a part, not a placeholder (Type not known yet): the title says "Another".
    pub another: bool,
    /// How many offers can stand there (doc 07 §5.11): the first ones of `offers`, the part in use first; with
    /// [`PartOfferQuery::fits_only`] the list shows these alone, and says how many cannot.
    pub standing: usize,
    /// The copy the devices use now, its row first and greyed ("in use now"); `None` where no part is replaced.
    pub in_use: Option<Uuid>,
    /// The line under each offer that lacks a value the part in use gives ([`ew_api::Session::offer_note`]), in the
    /// offers' order.
    pub notes: Vec<Option<String>>,
}

impl PartChooser {
    /// The title: "A part for -102F1", "Another part for -102F1" where a part is replaced, "Replace EW-GEN-MCB-1 in this
    /// project", or "Add a part to -102F1" where a part is added (Add part…, doc 07 §5.11).
    pub fn title(&self) -> String {
        if let Some(number) = &self.replacing {
            return strings::format(key!("dialog-part-choose-title-project"), &[number]);
        }
        if self.adds() {
            return strings::format(key!("dialog-part-add-title"), &[&self.target_text]);
        }
        let key = if self.another {
            key!("dialog-part-choose-title-another")
        } else {
            key!("dialog-part-choose-title")
        };
        strings::format(key, &[&self.target_text])
    }

    /// How many rows the list shows: those that can stand there, else every offer.
    pub fn shown(&self) -> usize {
        if self.query.fits_only {
            self.standing
        } else {
            self.offers.len()
        }
    }

    /// Whether the dialog adds a part to its devices (Add part…: `part.assign` mode `append`), not one of their own.
    pub fn adds(&self) -> bool {
        matches!(
            self.target,
            PartTarget::Devices {
                mode: AssignMode::Append,
                ..
            }
        )
    }

    /// Whether `o` is the part in use now.
    pub fn is_in_use(&self, o: &PartOffer) -> bool {
        matches!(o.pick, PartPick::Held(copy) if Some(copy) == self.in_use)
    }

    /// The kind filter's word: `all`, or the kinds joined by `|`.
    pub fn kind_word(&self) -> String {
        if self.query.kinds.is_empty() {
            "all".to_owned()
        } else {
            self.query.kinds.join("|")
        }
    }

    /// The category filter's word: `all`, or the levels joined by `/`.
    pub fn category_word(&self) -> String {
        if self.query.category.is_empty() {
            "all".to_owned()
        } else {
            self.query.category.join("/")
        }
    }

    /// The fit badge of an offer (`Fits F55's function`, `Same category`); none for `other`.
    pub fn badge(&self, o: &PartOffer) -> Option<String> {
        let fit = match o.fit {
            Fit::SameFnDef => Some(strings::format(
                key!("badge-fits-function"),
                &[self.tag.as_deref().unwrap_or_default()],
            )),
            Fit::SameCategory => Some(strings::text(key!("badge-same-category")).to_owned()),
            Fit::Other => None,
        };
        // A fitting part whose wired clamps have no size given says so (doc 07 §4.3).
        let no_size = o
            .clamps_unsized
            .then(|| strings::text(key!("badge-clamps-unsized")).to_owned());
        match (fit, no_size) {
            (Some(a), Some(b)) => Some(format!("{a} \u{b7} {b}")),
            (a, b) => a.or(b),
        }
    }

    /// The source badge of an offer: "In this project", else the library's name.
    pub fn source(o: &PartOffer) -> String {
        if o.held {
            strings::text(key!("part-choose-view-project")).to_owned()
        } else {
            o.library.as_ref().map_or_else(String::new, |l| l.1.clone())
        }
    }
}

/// What another part for the dialog's devices would change, in words (doc 07 §5.11): the right side of the dialog for
/// the row under the cursor ([`ShellModel::part_replace_words`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReplaceWords {
    /// Whether it can stand there, and the sentence that says so or why not; in the dialog that adds (Add part…), what
    /// adding it does: "-Q1 keeps EW-GEN-SW-3. AUX-N is added; its NO contact waits to be placed. Pins 1 and 2 are named
    /// 1.1 and 1.2.".
    pub stands: (bool, String),
    /// The values that differ: (what, now, then), Data, Width and Mounts on.
    pub values: Vec<(String, String, String)>,
    /// Where the new part is drawn otherwise than the old: that the pages draw the device anew as the new part draws
    /// it, else that they still draw it as before and the way to draw it as the new part ([`drawing_words`]).
    pub drawing: Option<String>,
    /// What happens on the layout, a line the rail cannot make room for marked.
    pub layout: Vec<crate::dialogs::FollowLine>,
    /// Whether the right side offers to take the device off its rail instead (making room moves other items, or the
    /// choice is taken).
    pub crowded: bool,
    /// The wires whose size or colour follows another value, with the reason.
    pub wires: Vec<String>,
    /// The parts list's lines that change.
    pub lists: Vec<String>,
    /// The link that adds an offer of another kind to the device instead of replacing its part ("Add it to -Q1
    /// instead", doc 07 §5.11), in the dialog that replaces the part of one device.
    pub add_instead: Option<String>,
    /// Whether the choice can be made, so that what follows is said; `false` for one the command refuses (a part the
    /// device has as its own already), which says only why it cannot stand there.
    pub follows: bool,
}

/// Where a device `tag`'s part draws otherwise than before (`DrawnChange`, read from the command's own preview): the
/// pages draw it anew as the part draws it, its wires on the pins of the same name; else they still draw it as before
/// (the command's notice says why) and the way on (doc 07 §5.11). The part dialog, its toast, Save's question and the
/// update card say it.
fn drawing_words(tag: &str, d: &ew_api::part_replace::DrawnChange) -> ew_api::Text {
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

/// What New bus cable… and New plug… make: a cable or a plug for a bus, and the form field it returns to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BusPart {
    /// A plug; else a bus cable.
    pub plug: bool,
    /// The Cable form's field the new part is chosen in (`part`, `plug_a`, `plug_b`).
    pub field: &'static str,
    /// A plug's cable outlet is angled; else straight.
    pub angled: bool,
    /// A plug with a programming socket.
    pub socket: bool,
}

/// A new plug's description in words: `PROFIBUS DP plug, angled cable outlet, programming socket, switchable
/// terminating resistor`, from its bus, its cable outlet, its socket and its terminating resistor.
pub(crate) fn plug_description(draft: &ew_api::PartSheet, plug: BusPart) -> String {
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

/// The words of a draft field: a declared field's word (`part_number` is "Part number", `mech.width` "Width", a table's
/// cell `accessories[0].qty` its column's), a form's member by its form (`bus.1.ports` "Ports"), `tech:<key>` a
/// technical value's name ([`ew_api::part_fields::tech_word`]: `characteristic` is "Characteristic", a key of one's own
/// as written).
pub fn field_label(field: &str) -> String {
    if let Some(key) = field.strip_prefix("tech:") {
        return strings::render(&ew_api::part_fields::tech_word(key));
    }
    if let Some(member) = field.strip_prefix("plc.") {
        return plc_label(member).to_owned();
    }
    if let Some(member) = field.strip_prefix("cable.") {
        let member = member.split('.').next().unwrap_or_default();
        return cable_label(member).to_owned();
    }
    if let Some((_, member)) = field.strip_prefix("bus.").and_then(|r| r.split_once('.')) {
        return bus_label(member).to_owned();
    }
    // A declared field, a row or a table's cell (`mech.width`, `accessories[0].qty`): its word.
    declared_word(field).unwrap_or_else(|| strings::field_label("part", field))
}

/// The word of the declared field `field` (a table's cell by its column: `accessories[0].qty` is
/// `accessories[].qty`), from the declaration of a part's fields.
pub(crate) fn declared_word(field: &str) -> Option<String> {
    declared_text(field).map(|t| strings::render(&t))
}

/// [`declared_word`] by key, worded where it is drawn.
fn declared_text(field: &str) -> Option<ew_api::Text> {
    let mut generic = String::with_capacity(field.len());
    let mut rest = field;
    while let Some((head, tail)) = rest.split_once('[') {
        generic.push_str(head);
        generic.push_str("[]");
        rest = tail.split_once(']').map_or("", |(_, t)| t);
    }
    generic.push_str(rest);
    let f = ew_api::part_fields::field(&generic)?;
    Some(strings::keyed(Key::run_time(f.word), Vec::new()))
}

/// The label of the sheet's identity field `field`: its declared word.
pub fn draft_label(field: &str) -> String {
    declared_word(field).unwrap_or_default()
}

/// The label of the sheet's PLC member `member` (`part-plc-<member>`).
pub fn plc_label(member: &str) -> &'static str {
    strings::text(Key::run_time(&format!("part-plc-{member}")))
}

/// The label of the sheet's cable member `member` (`part-cable-<member>`); the cores' own two words are the column
/// map's ([`ew_api::part_fields::cable_word`]).
pub fn cable_label(member: &str) -> String {
    match ew_api::part_fields::cable_word(member) {
        Some(word) => strings::render(&word),
        None => strings::text(Key::run_time(&format!("part-cable-{member}"))).to_owned(),
    }
}

/// The word of the cable marking `marking` (`part-cable-marking-<marking>`).
pub fn marking_word(marking: &str) -> &'static str {
    strings::text(Key::run_time(&format!("part-cable-marking-{marking}")))
}

/// The label of the sheet's bus member `member` (`part-bus-<member>`).
pub fn bus_label(member: &str) -> &'static str {
    strings::text(Key::run_time(&format!("part-bus-{member}")))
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
pub(in crate::shell) fn draft_words(e: &PartDraftError) -> String {
    match e {
        PartDraftError::Refused(key) => strings::text(Key::run_time(key)).to_owned(),
        PartDraftError::Field(m) => strings::render(&m.text),
        PartDraftError::Command(e) => crate::shell::tools::command_error_words(e),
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
pub(in crate::shell) fn matches_text(
    text: &str,
    number: &str,
    manufacturer: &str,
    description: &str,
) -> bool {
    let t = text.trim();
    let short = format!("{number} ({manufacturer})");
    t.eq_ignore_ascii_case(number)
        || t.eq_ignore_ascii_case(&short)
        || t.eq_ignore_ascii_case(&format!("{short} \u{b7} {description}"))
}

/// What a typed text names a part as being for (doc 07 §4.3): the function categories and the contact kinds
/// whose words take every word of the text, each word the start of one of theirs (or, from four letters, inside one:
/// a Dutch compound). A category's words are its `function-category-<key>` text in each shipped language and its key
/// split at its capitals ("Fluid Sensor"); a contact kind's are its `symbol-kind-<kind>` text in each. Nothing for a
/// text without words.
pub(crate) fn purposes(text: &str) -> (Vec<String>, Vec<String>) {
    let words = |t: &str| -> Vec<String> {
        t.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect()
    };
    let typed = words(text);
    if typed.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let names = |texts: Vec<String>| {
        let theirs: Vec<String> = texts.iter().flat_map(|t| words(t)).collect();
        typed.iter().all(|w| {
            theirs
                .iter()
                .any(|t| t.starts_with(w.as_str()) || (w.chars().count() >= 4 && t.contains(w.as_str())))
        })
    };
    let shipped = |key: &str| -> Vec<String> {
        strings::shipped_texts(key)
            .into_iter()
            .map(|(_, t)| t.to_owned())
            .collect()
    };
    let categories = strings::source_keys("function-category-")
        .into_iter()
        .filter(|k| {
            let mut texts = shipped(&format!("function-category-{k}"));
            let mut split = String::new();
            for c in k.chars() {
                if c.is_uppercase() && !split.is_empty() {
                    split.push(' ');
                }
                split.push(c);
            }
            texts.push(split);
            names(texts)
        })
        .map(str::to_owned)
        .collect();
    let kinds = strings::source_keys("symbol-kind-")
        .into_iter()
        .filter(|k| !k.ends_with("-help") && names(shipped(&format!("symbol-kind-{k}"))))
        .map(str::to_owned)
        .collect();
    (categories, kinds)
}

/// [`api_refusal`] for an operation on a library item that is not a part (an update, a macro's insert, a paste's
/// update): the reasons of a library not installed and an item at another version name an item, not a part.
pub(in crate::shell) fn library_item_refusal(e: ApiError) -> Outcome {
    match e {
        ApiError::OtherVersionHeld { .. } => Outcome::refused(key!("reason-lib-other-version")),
        ApiError::Library { .. } => Outcome::refused(key!("reason-lib-not-installed")),
        other => api_refusal(other),
    }
}

/// A library operation's refusal in the window's words: a refusal of the command by the window's own function for those,
/// a reference that no library holds, an item at another version or nothing to bring in by its reason (a person can
/// act on those); a copy the project does not hold or an item of the wrong kind is a failure of the program's own
/// composing, which says so.
pub(in crate::shell) fn api_refusal(e: ApiError) -> Outcome {
    match e {
        ApiError::Cmd(command) => crate::shell::tools::command_failed(&command, &Value::Null),
        ApiError::OtherVersionHeld { .. } => Outcome::refused(key!("reason-part-other-version")),
        ApiError::Library { .. } => Outcome::refused(key!("reason-part-not-installed")),
        ApiError::NotHeld(_) => failed(key!("error-lib-not-held"), &[]),
        ApiError::NotAPart(_) => failed(key!("error-lib-not-part"), &[]),
        ApiError::NotAMacro(_) => failed(key!("error-lib-not-macro"), &[]),
        ApiError::NothingToDo => Outcome::refused(key!("reason-lib-nothing-to-do")),
        ApiError::Strip(e) => crate::shell::schematic::strip_editor::strip_refusal(e),
    }
}

pub(in crate::shell) fn draft_refusal(e: PartDraftError) -> Outcome {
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
}

impl ShellModel {
    /// What choosing offer `i` (0-based) of the open part dialog would change, in words ([`ReplaceWords`]); `None` for a
    /// dialog that chooses for no devices, or a choice that cannot be planned; a choice the command refuses that the list
    /// greys with its reason (a part the device has as its own already) says only that.
    pub fn part_replace_words(&self, i: usize) -> Option<ReplaceWords> {
        let c = self.part_chooser()?;
        let offer = c.offers.get(i)?;
        let session = self.project_session()?;
        let Some(plan) = session.replace_plan(&c.target, &offer.pick, c.unplace) else {
            let why = c.misfits.get(i).cloned().flatten().filter(|_| !offer.stands)?;
            return Some(ReplaceWords {
                stands: (false, strings::format(key!("part-replace-cannot"), &[&why])),
                values: Vec::new(),
                drawing: None,
                layout: Vec::new(),
                crowded: false,
                wires: Vec::new(),
                lists: Vec::new(),
                add_instead: None,
                follows: false,
            });
        };
        let tag = c.tag.clone().unwrap_or_default();
        // Adding (Add part…): what the device keeps and what the part brings, said in the place of whether it stands.
        let added = c
            .adds()
            .then(|| self.add_words(&c.target, &offer.pick, &tag))
            .flatten();
        let stands = match c.misfits.get(i).cloned().flatten() {
            _ if let Some(words) = added => (true, words),
            Some(why) if !offer.stands => (false, strings::format(key!("part-replace-cannot"), &[&why])),
            _ => (
                true,
                strings::format(
                    match offer.fit {
                        Fit::SameFnDef => key!("part-replace-stands-function"),
                        Fit::SameCategory => key!("part-replace-stands-category"),
                        Fit::Other => key!("part-replace-stands-any"),
                    },
                    &[&tag],
                ),
            ),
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
                        x.to_owned()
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
        let (removed, added, changed) = &plan.bom;
        let mut lists = [
            removed
                .iter()
                .map(|r| strings::format(key!("part-card-removed"), &[&strings::render(r)]))
                .collect::<Vec<_>>(),
            added
                .iter()
                .map(|r| strings::format(key!("part-card-added"), &[&strings::render(r)]))
                .collect(),
            changed
                .iter()
                .map(|r| strings::format(key!("part-card-changed"), &[&strings::render(r)]))
                .collect(),
        ]
        .concat();
        // Where ways no longer hold, the wire metres are approximate until Route (doc 07 §5.11, part 4).
        lists.extend(plan.lengths.as_ref().map(strings::render));
        // A part of another kind for a device's own part: offered as an added part instead (doc 07 §5.11).
        let add_instead = (!c.adds()
            && c.in_use.is_some()
            && offer.fit == Fit::Other
            && matches!(&c.target, PartTarget::Devices { devices, .. } if devices.len() == 1))
        .then(|| strings::format(key!("part-add-instead"), &[&tag]));
        Some(ReplaceWords {
            stands,
            values,
            drawing: plan
                .drawn
                .as_ref()
                .map(|d| strings::render(&drawing_words(&tag, d))),
            // Each a sentence; that the rail cannot make room is a fault the layout check then reports: marked.
            layout: (plan.layout.iter())
                .map(|t| crate::dialogs::FollowLine::plain(strings::sentence(&strings::render(t))))
                .chain(
                    (plan.rail.iter())
                        .map(|t| crate::dialogs::FollowLine::marked(strings::sentence(&strings::render(t)))),
                )
                .collect(),
            crowded: plan.crowded || c.unplace,
            wires: plan.wires.iter().map(strings::render).collect(),
            lists,
            add_instead,
            follows: true,
        })
    }

    /// What adding `pick` to the devices of `target` does, in words, from the command's own preview ("-Q1 keeps
    /// EW-GEN-SW-3. AUX-N is added; its NO contact waits to be placed. Pins 1 and 2 are named 1.1 and 1.2.").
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
            Some(Dialog::PartChoose(c)) => Some(c),
            _ => None,
        }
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
    pub(crate) fn drawing_lines<'a>(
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
    /// its cross-references on page 103 follow"), as Save's question says it (doc 07 §5.4).
    pub(crate) fn pin_lines<'a>(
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

    /// The boxes a part's change draws anew, each in words ("Drawn anew: -201A3 on page 105, …").
    pub(crate) fn box_words(&self, boxes: &[ew_api::RedrawnBox]) -> Vec<ew_api::Text> {
        boxes
            .iter()
            .map(|b| {
                let key = if b.moved {
                    key!("part-card-box-moved")
                } else {
                    key!("part-card-box")
                };
                strings::keyed(
                    key,
                    vec![self.tag_of(b.device.as_uuid()).into(), b.folio.as_str().into()],
                )
            })
            .collect()
    }

    /// The bus symbols a part's change draws anew, each in words ("Drawn anew: -105A1 on page 105, its bus symbol with X1
    /// P3 added"): a line for the sockets it gains, one for those it loses, one when they only stand elsewhere.
    pub(crate) fn symbol_words(&self, symbols: &[ew_api::RedrawnSymbol]) -> Vec<ew_api::Text> {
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
    pub(crate) fn own_symbol_words(&self, gaps: &[ew_api::OwnSymbolGap]) -> Vec<ew_api::Text> {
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

    /// `part.choose {target?, use?, add?, strip?, cable?, bridge?}`: opens the part dialog for its target; `strip` (its
    /// ID), for the strip's terminals without a part; `bridge` (a terminal's ID), for the part of its bridge group.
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
            });
        }
        // A bridge by one of its terminals (a new bridge's toast): the part of its group, as its Bridge part cell gives.
        if let Some(terminal) = or_return!(string_param(p, "bridge")) {
            let group = terminal.parse::<Uuid>().ok().and_then(|t| {
                self.project_session()?
                    .bridges()
                    .into_iter()
                    .find(|g| g.terminals.iter().any(|(d, _)| *d == t))
            });
            let Some(group) = group else {
                return failed(key!("error-bad-param"), &["bridge"]);
            };
            let label = format!("{} {}", self.tag_of(group.strip), group.label);
            return self.open_part_chooser(Target {
                text: strings::format(key!("part-choose-target-bridge"), &[&label]),
                target: PartTarget::BridgePart {
                    terminals: group.terminals.iter().map(|(d, _)| *d).collect(),
                },
                tag: None,
                function: None,
                kinds: ew_api::output::accessory_part_kinds("bridge")
                    .iter()
                    .map(|k| (*k).to_owned())
                    .collect(),
                replacing: None,
            });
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
        rows.sort_by(|a, b| crate::shell::schematic::interruption::natural_cmp(&a.name, &b.name));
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
    pub(crate) fn remove_part_use(&mut self, index: usize) -> Outcome {
        let Some(section) = self
            .props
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
        let devices = match &t.target {
            PartTarget::Devices { devices, .. } => devices.clone(),
            _ => Vec::new(),
        };
        let in_use = match &t.target {
            PartTarget::Devices { mode, .. } => mode.replaced().filter(|from| {
                (self.project.as_ref()).is_some_and(|p| p.session.placeholder_users(*from).is_none())
            }),
            _ => None,
        };
        let chooser = PartChooser {
            target: t.target,
            target_text: t.text,
            tag: t.tag,
            query: PartOfferQuery {
                function: t.function,
                devices,
                kinds: t.kinds,
                // The parts that can stand there; the others on request (doc 07 §5.11).
                fits_only: true,
                ..PartOfferQuery::default()
            },
            offers: Vec::new(),
            misfits: Vec::new(),
            cursor: None,
            naming: false,
            unplace: false,
            replacing: t.replacing,
            another: in_use.is_some(),
            standing: 0,
            in_use,
            notes: Vec::new(),
        };
        let out = self.open_dialog(Dialog::PartChoose(Box::new(chooser)));
        self.part_refresh();
        out
    }

    /// `part.search {text?, kind?, category?, fits?, view?, inactive?}`: changes the query of the open dialog.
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
        let Some(Dialog::PartChoose(c)) = &mut self.dialog else {
            return Outcome::refused(key!("reason-no-part-dialog"));
        };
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

    /// The offer `index` (1-based), else the offer the part text names, else the active row.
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
            let hits: Vec<&PartOffer> = c
                .offers
                .iter()
                .filter(|o| matches_text(text, &o.part_number, &o.manufacturer, &o.description))
                .collect();
            return match hits.as_slice() {
                [one] => Ok((*one).clone()),
                [] => Err(failed(key!("error-part-unknown"), &[text])),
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

    /// `part.pick {index?, part?, add?}` (Enter): commits the choice and records a library part as recently used; `add`
    /// adds the part to the device instead of replacing its part ("Add it to -Q1 instead").
    pub(crate) fn act_part_pick(&mut self, p: &Map<String, Value>) -> Outcome {
        let offer = or_return!(self.part_offer_param(p));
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
        let mut cmd = match project.session.part_pick_command(&pick_target, &offer.pick) {
            Ok(cmd) => cmd,
            Err(e) => return api_refusal(e),
        };
        if c.unplace {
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
        // The drawing of a device whose new part draws otherwise: drawn anew, or as it was.
        let stays = if adds {
            None
        } else {
            project
                .session
                .replace_plan(&pick_target, &offer.pick, c.unplace)
                .and_then(|plan| {
                    plan.drawn
                        .map(|d| strings::render(&drawing_words(c.tag.as_deref().unwrap_or_default(), &d)))
                })
        };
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
                    &self.device_words(devices.iter().copied()).join(", "),
                    &offer.part_number,
                ],
            )),
            _ => None,
        };
        // The device a part is added to, with the numbers of its added parts before: the new one is the number that
        // was not there.
        let adding = match &pick_target {
            PartTarget::Devices { devices, .. } if adds => {
                devices.first().map(|d| (*d, project.session.added_numbers(*d)))
            }
            _ => None,
        };
        let out = self.run_commit(&cmd);
        if matches!(out, Outcome::Done) {
            self.dialog = None;
            // What the choice did, and beside the part, with Undo (doc 07 §5.11: wires that take another size, a card
            // that joins a station).
            let mut sentences = self.notice_sentences();
            sentences.splice(0..0, chosen.into_iter().chain(stays));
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
            if let Some(Dialog::PartChoose(c)) = &mut self.dialog {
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
        if let (Some(Dialog::PartChoose(c)), Some(Value::Number(n))) = (&mut self.dialog, p.get("index")) {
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
/// [`section_changes`] says them; the pins made again as their designations (their function template following
/// them, unlisted); any other member by its label. `session` words a reference to a part by its number.
pub(in crate::shell) fn card_fields(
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
        .filter(|f| !(pins && f.member == "function_template"))
        .flat_map(|f| {
            if f.member == "cp_pattern" {
                return vec![(
                    strings::keyed(key!("part-field-cps"), Vec::new()),
                    ew_api::Text::bare(designations(f.old.as_ref())),
                    ew_api::Text::bare(designations(f.new.as_ref())),
                )];
            }
            let mut rows = declared_changes(session, &f.member, f.old.as_ref(), f.new.as_ref());
            if f.member == "sections" {
                rows.extend(section_changes(f.old.as_ref(), f.new.as_ref()));
            }
            if rows.is_empty() {
                rows.push((member_text(&f.member), text(&f.old), text(&f.new)));
            }
            rows
        })
        // A value that reads the same before and after is no change a person sees.
        .filter(|(_, old, new)| old != new)
        .collect()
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

/// A value of the part member at `path` as the sheet shows it: a choice by its word, a length with its unit, a yes or
/// no, a part by its number; else [`value_words`].
fn field_value_words(session: Option<&ew_api::Session>, path: &str, v: &Value) -> ew_api::TextArg {
    use ew_api::output::FieldType;
    let Some((text, ty)) = session.and_then(|s| s.part_value_text(path, v)) else {
        return value_words(session, v);
    };
    match ty.inner() {
        FieldType::Enum { .. } => strings::field_choice_arg("part", path, &text),
        FieldType::Nm => strings::joined(vec![text.into(), " mm".into()], ""),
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

/// A member of a part as the part card names it: its declared word, by key, else its field label as the grid makes it from
/// the member's path (a member no field declares: its own words, which a language switch does not change).
fn member_text(member: &str) -> ew_api::Text {
    declared_text(member).unwrap_or_else(|| ew_api::Text::bare(strings::field_label("part", member)))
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
