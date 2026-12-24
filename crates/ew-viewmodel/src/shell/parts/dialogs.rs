// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! parts' dialogs and its card (ADR-0035 amendment 5, decision 4): the dialogs parts alone opens, held by
//! `Dialog::Parts`, and the card it alone opens, held by `CardOrigin::Parts`, with what the whole's matches read of each:
//! the specification of a dialog (`dialogs::spec`), its describe lines and its help topic, and a card's transcript word.

use serde_json::{Value, json};

use super::State;
use crate::describe::{on_off, user};
use crate::dialogs::{DialogAnswer, DialogButton, DialogSpec, cancel, small};
use crate::key;
use crate::properties::MacroInsert;
use crate::shell::part_chooser::PartChooser;
use crate::shell::whole::Area;
use crate::shell::{ConfirmAnswer, Pending};
use crate::strings;

/// A dialog that parts alone opens.
#[derive(Clone, PartialEq, Debug)]
pub enum PartsDialog {
    /// Remove… of Parts: the part taken out of My parts, which undo does not bring back; Remove (`parts.remove` with
    /// `confirm`) or Cancel (Escape), which returns to the part's sheet it was asked from.
    ConfirmRemovePart {
        /// Its part number.
        number: String,
    },
    /// Back of Parts with changes not saved: Save (`parts.back` with `save`), Discard (`parts.back` with `discard`)
    /// or Stay (Escape), which returns to the sheet. With `next`, what takes the place of the unsaved in Parts (another
    /// part, a new one, an import) or a way out of the project: Save saves it and Discard drops it, each then running
    /// the action.
    ConfirmLeavePart {
        /// The open part's heading, its number or New part; the file's name for the set an import brought.
        number: String,
        /// Whether it asks about the set an import brought.
        set: bool,
        /// The action that asked, when it was not Back.
        next: Option<Pending>,
    },
    /// The question of a Save that changes what is drawn or connected in the project (doc 07 §5.4): what changes, in
    /// three sections; its yes saves and changes in one step (`parts.save` with `confirm`), Cancel writes nothing.
    SavePart(Box<crate::properties::PartCard>),
    /// Choose part…: the part selection dialog, a 640-px form with the search, the filters, the result list
    /// and Choose.
    PartChoose(Box<PartChooser>),
}

impl PartsDialog {
    /// The help topic of the dialog (`help::dialog_topic`).
    pub(crate) fn help_topic(&self) -> &'static str {
        match self {
            PartsDialog::PartChoose(_) => "dialog-part-choose",
            // Remove… of Parts takes a part out of My parts: the guide that walks through your own parts.
            PartsDialog::ConfirmRemovePart { .. }
            | PartsDialog::ConfirmLeavePart { .. }
            | PartsDialog::SavePart(_) => "guide-own-parts",
        }
    }
}

/// A card that parts alone opens.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PartsCardOrigin {
    /// A macro's insertion from the Macros navigator (`macro.insert`, FR-MAC-005): the card in the Preview tab
    /// with the conflicts the user decides on before Apply; a refused preview (a prevent rule) still shows them.
    Macro(Box<MacroInsert>),
}

impl PartsCardOrigin {
    /// The transcript's word (`macro`).
    pub(in crate::shell) fn word(&self) -> &'static str {
        match self {
            PartsCardOrigin::Macro(_) => "macro",
        }
    }

    /// The macro's insertion that the card is for.
    pub(in crate::shell) fn macro_insert(&self) -> Option<&MacroInsert> {
        match self {
            PartsCardOrigin::Macro(insert) => Some(insert),
        }
    }
}

impl Area<State> {
    /// The specification of parts' dialog `dialog` (`dialogs::spec`).
    pub(crate) fn dialog_spec(&self, dialog: &PartsDialog) -> DialogSpec {
        match dialog {
            PartsDialog::ConfirmRemovePart { number } => remove_part_spec(number),
            PartsDialog::ConfirmLeavePart { number, set, next } => {
                let text = match (*set, self.import_set().is_some_and(|s| s.map.is_some())) {
                    (false, _) => key!("confirm-part-leave-text"),
                    (true, true) => key!("confirm-set-leave-text"),
                    // An EPLAN parts file has no columns to map.
                    (true, false) => key!("confirm-set-leave-text-read"),
                };
                leave_part_spec(number, *set, strings::text(text), next.as_ref())
            }
            PartsDialog::SavePart(card) => save_part_spec(card),
            // Choose (Enter, the active row) and Cancel; the list and the filters are the dialog's.
            // An empty search is said once, in the list (not here); Choose is disabled while the list is
            // empty, with its reason.
            PartsDialog::PartChoose(c) => part_choose_spec(c),
        }
    }

    /// The describe text's lines of parts' dialog `dialog` after its title, its specification `spec`.
    pub(crate) fn dialog_lines(&self, dialog: &PartsDialog, spec: &DialogSpec, lines: &mut Vec<String>) {
        match dialog {
            PartsDialog::ConfirmRemovePart { .. } | PartsDialog::ConfirmLeavePart { .. } => {
                for line in &spec.body {
                    lines.push(format!("  label \"{line}\""));
                }
            }
            // Its lead and each section on one line, the heading before its lines.
            PartsDialog::SavePart(card) => {
                for line in save_part_lines(card) {
                    lines.push(format!("  label \"{line}\""));
                }
            }
            // The query, the window of results (50 rows, never the total) and the active row's detail, then the lead of
            // what choosing the active row changes, whole: the change, then a line each, a marked one so said.
            PartsDialog::PartChoose(c) => {
                part_choose_lines(c, lines);
                let words = c.cursor.and_then(|i| self.part_replace_words(i));
                if let Some(lead) = words.filter(|w| w.follows).and_then(|w| w.lead) {
                    lines.push(format!("  lead \"{}\"", user(&lead.change)));
                    for (line, marked) in &lead.lines {
                        let mark = if *marked { " marked" } else { "" };
                        lines.push(format!("  lead-line \"{}\"{mark}", user(line)));
                    }
                }
            }
        }
    }
}

/// Taking the open part `number` of Parts out of My parts: Cancel the Primary, Remove apart; what goes and what stays
/// in one sentence.
fn remove_part_spec(number: &str) -> DialogSpec {
    DialogSpec {
        danger: Some(DialogButton::new(
            key!("dialog-remove"),
            DialogAnswer::Action("parts.remove", json!({ "confirm": true })),
        )),
        asks: true,
        ..small(
            strings::format(key!("confirm-part-remove-title"), &[number]),
            vec![strings::text(key!("confirm-part-remove-text")).to_owned()],
            cancel(),
        )
    }
}

/// Leaving Parts, or the project, with the open part `number`'s changes not saved, or (`set`) the parts read from the
/// file `number`: `text` says what Discard drops; Save the Primary, Stay, and Discard apart.
fn leave_part_spec(number: &str, set: bool, text: &str, next: Option<&Pending>) -> DialogSpec {
    let title = if set {
        key!("confirm-set-leave-title")
    } else {
        key!("confirm-part-leave-title")
    };
    let answer = |back: Value, then: ConfirmAnswer| match next {
        None => DialogAnswer::Action("parts.back", back),
        Some(_) => DialogAnswer::Confirm(then),
    };
    DialogSpec {
        title: strings::format(title, &[number]),
        body: vec![text.to_owned()],
        primary: DialogButton::new(
            key!("dialog-save"),
            answer(json!({ "save": true }), ConfirmAnswer::Save),
        ),
        secondary: vec![DialogButton::new(key!("dialog-stay"), DialogAnswer::Dismiss)],
        danger: Some(DialogButton::new(
            key!("dialog-discard"),
            answer(json!({ "discard": true }), ConfirmAnswer::Discard),
        )),
        start: Vec::new(),
        asks: true,
        form: false,
        view: false,
    }
}

/// The devices a Save changes, as its question names them: by their tags where one or two, else counted.
fn devices_named(card: &crate::properties::PartCard) -> String {
    match card.devices.len() {
        1 | 2 => card.devices.join(", "),
        n => strings::format_count(crate::count_key!("save-part-devices"), n),
    }
}

/// One line of what follows a change, as the part dialog and Save's question show it (doc 07 §5.4, §5.11): its words,
/// and whether it carries the warning mark (a drawing that changes, a wire that changes, a fault a check then reports).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FollowLine {
    /// The words.
    pub text: String,
    /// Whether it carries the warning mark.
    pub marked: bool,
}

impl FollowLine {
    /// A line without the mark.
    pub fn plain(text: impl Into<String>) -> FollowLine {
        FollowLine {
            text: text.into(),
            marked: false,
        }
    }

    /// A line with the warning mark.
    pub fn marked(text: impl Into<String>) -> FollowLine {
        FollowLine {
            text: text.into(),
            marked: true,
        }
    }
}

/// What a Save that asks first changes (doc 07 §5.4), in the sheet's words, in three sections, each a heading and its
/// lines as the part dialog draws what follows: on the pages (each device a line of its own, with the pins that take
/// other names on its page, the wires on them that stay connected and the cross-references that follow; the drawing of
/// a device that changes and each box drawn anew, a socket a bus line ends at; left out where only the layout changes),
/// on the layout where a size or a mounting changes (what moves or leaves its place, where the rail cannot make room),
/// the part (its fields that
/// change, what My parts gets, and that another project keeps its copy until it says Update), on the lists (the parts
/// list's lines that change, or that none does).
pub fn save_part_sections(card: &crate::properties::PartCard) -> Vec<(String, Vec<FollowLine>)> {
    let mut pages: Vec<FollowLine> = (card.devices.iter())
        .map(|d| {
            FollowLine::plain(
                (card.pins.iter())
                    .find(|(tag, _)| tag == d)
                    .map_or_else(|| d.clone(), |(_, line)| strings::render(line)),
            )
        })
        .collect();
    // Where the project refuses the change, what is connected would not stay so: the refusal says what. Where pins take
    // other names, each device's line says which wires stay connected.
    if card.blocked.is_none() && card.pins.is_empty() {
        pages.push(FollowLine::plain(strings::text(key!("save-part-connected"))));
    }
    // A drawing that changes is marked, as the part dialog marks it.
    pages.extend(card.drawn.iter().map(|t| FollowLine::marked(strings::render(t))));
    pages.extend(card.boxes.iter().map(|t| FollowLine::plain(strings::render(t))));
    if !card.lost.is_empty() {
        pages.push(FollowLine::marked(strings::format(
            key!("part-card-lost"),
            &[&card.lost.join(", ")],
        )));
    }
    let mut part: Vec<String> = (card.fields.iter()).map(field_changed).collect();
    // First what goes that the sheet did not show.
    if !card.replaces.is_empty() {
        let fields: Vec<String> = card.replaces.iter().map(field_changed).collect();
        part.insert(
            0,
            strings::format(key!("save-part-replaces"), &[&fields.join("; ")]),
        );
    }
    if !card.kept.is_empty() {
        part.push(strings::format(key!("part-card-kept"), &[&card.kept.join(", ")]));
    }
    // An added part the part no longer names stays on the devices that carry it.
    part.extend(card.stays.iter().map(strings::render));
    // A part of My parts: another project keeps its own copy until it takes the change.
    if !card.saves.is_empty() {
        part.push(strings::text(key!("save-part-other-projects")).to_owned());
    }
    let lists: Vec<String> = [
        card.removed
            .iter()
            .map(|r| strings::format(key!("part-card-removed"), &[&strings::render(r)]))
            .collect::<Vec<_>>(),
        card.added
            .iter()
            .map(|r| strings::format(key!("part-card-added"), &[&strings::render(r)]))
            .collect(),
        card.changed
            .iter()
            .map(|r| strings::format(key!("part-card-changed"), &[&strings::render(r)]))
            .collect(),
    ]
    .concat();
    let lists = if lists.is_empty() {
        vec![strings::text(key!("save-part-lists-none")).to_owned()]
    } else {
        lists
    };
    // On the layout, as Replace's dialog says it: what moves or leaves its place, then, marked, where the rail cannot
    // make room (a fault the layout check then reports).
    let (moves, rail) = &card.cabinet;
    let layout: Vec<FollowLine> = (moves.iter().map(|t| FollowLine::plain(strings::render(t))))
        .chain(rail.iter().map(|t| FollowLine::marked(strings::render(t))))
        .collect();
    // Where only the layout changes, the pages draw and connect as before: the section would name the devices alone,
    // which the question's heading names, and is left out.
    let pages_same = card.blocked.is_none()
        && card.pins.is_empty()
        && card.drawn.is_empty()
        && card.boxes.is_empty()
        && card.lost.is_empty();
    let mut sections = Vec::new();
    if !(pages_same && !layout.is_empty()) {
        sections.push((strings::text(key!("save-part-pages")).to_owned(), pages));
    }
    // Shown where a size or a mounting changes.
    if !layout.is_empty() {
        sections.push((strings::text(key!("part-replace-layout")).to_owned(), layout));
    }
    sections.extend([
        (
            strings::text(key!("save-part-part")).to_owned(),
            part.into_iter().map(FollowLine::plain).collect(),
        ),
        (
            strings::text(key!("save-part-lists")).to_owned(),
            lists.into_iter().map(FollowLine::plain).collect(),
        ),
    ]);
    // Each line a sentence of its own, as the part dialog's lines are; a section with nothing under it is left out, so
    // that no heading stands alone.
    (sections.into_iter())
        .filter(|(_, lines)| !lines.is_empty())
        .map(|(heading, lines)| {
            let lines = (lines.into_iter())
                .map(|l| FollowLine {
                    text: strings::sentence(&l.text),
                    ..l
                })
                .collect();
            (heading, lines)
        })
        .collect()
}

/// A member that changes in words ("Order number: O-1 → O-2").
pub(super) fn field_changed((member, old, new): &(ew_api::Text, ew_api::Text, ew_api::Text)) -> String {
    strings::format(
        key!("part-card-field"),
        &[
            &strings::render(member),
            &strings::render(old),
            &strings::render(new),
        ],
    )
}

/// The lead of a Save that asks first: that nothing is saved yet, and what its yes writes.
fn save_part_lead(card: &crate::properties::PartCard) -> String {
    if card.saves.is_empty() {
        strings::text(if card.keeps_only {
            key!("save-part-lead-here-keeps")
        } else {
            key!("save-part-lead-here")
        })
        .to_owned()
    } else {
        crate::preview::part_save_lead(card)
    }
}

/// A Save that asks first in words, its lead then each section of [`save_part_sections`] on one line, its heading
/// before its lines: a script's refusal and the transcript's dialog.
pub fn save_part_lines(card: &crate::properties::PartCard) -> Vec<String> {
    std::iter::once(save_part_lead(card))
        .chain(save_part_sections(card).into_iter().map(|(heading, lines)| {
            let lines: Vec<String> = lines.into_iter().map(|l| l.text).collect();
            strings::format(key!("part-form-message"), &[&heading, &lines.join(" ")])
        }))
        .collect()
}

/// A Save that changes what is drawn or connected (doc 07 §5.4): headed by what its yes does, its body its lead, then
/// the window draws [`save_part_sections`] as the part dialog draws what follows; Save and change… the Primary
/// (`parts.save {confirm: true}`), Cancel beside it. A Save that asks only to say that a cabinet keeps its sizes, or
/// what it replaces that the sheet did not show, changes nothing of the devices: its title and its yes say Save alone.
fn save_part_spec(card: &crate::properties::PartCard) -> DialogSpec {
    let devices = devices_named(card);
    let (title, yes) = if card.keeps_only {
        (
            strings::format(key!("save-part-title-keeps"), &[&strings::render(&card.title)]),
            strings::text(key!("save-part-yes-keeps")).to_owned(),
        )
    } else {
        (
            strings::format(
                key!("save-part-title"),
                &[&strings::render(&card.title), &devices],
            ),
            strings::format(key!("save-part-yes"), &[&devices]),
        )
    };
    DialogSpec {
        title,
        body: vec![save_part_lead(card)],
        primary: DialogButton {
            // Greyed where the project refuses the change: its words stand over the buttons in the error colour.
            disabled: card.blocked_words(),
            ..DialogButton::new(
                key!("save-part-yes"),
                DialogAnswer::Action("parts.save", json!({ "confirm": true })),
            )
            .with_label(yes)
        },
        secondary: vec![cancel()],
        danger: None,
        start: Vec::new(),
        asks: true,
        form: true,
        view: false,
    }
}

/// Choose part: a form with Choose (Replace where a part is replaced, Add where one is added), disabled while the list is
/// empty, and Cancel.
fn part_choose_spec(c: &crate::shell::part_chooser::PartChooser) -> DialogSpec {
    let label = if c.adds() {
        key!("dialog-part-add-button")
    } else if c.another || c.replacing.is_some() {
        key!("dialog-part-replace-button")
    } else {
        key!("dialog-part-choose-button")
    };
    let mut choose = DialogButton::new(label, DialogAnswer::Action("part.pick", Value::Null));
    if c.offers.is_empty() {
        choose.disabled = Some(strings::text(key!("part-choose-nothing")).to_owned());
    } else if c.cursor.is_none() {
        // No row is chosen for the person; Choose waits for one.
        choose.disabled = Some(strings::text(key!("reason-part-choose-none")).to_owned());
    } else {
        // The part in use, and an offer that cannot stand there, are greyed with their reason.
        choose.disabled = c.cursor.and_then(|i| c.greyed(i));
    }
    DialogSpec {
        secondary: vec![cancel()],
        form: true,
        view: true,
        ..small(c.title(), Vec::new(), choose)
    }
}

/// The part dialog's lines.
fn part_choose_lines(c: &crate::shell::part_chooser::PartChooser, lines: &mut Vec<String>) {
    let q = &c.query;
    lines.push(format!(
        "  query \"{}\" kind {} category {} fits {} view {} inactive {}",
        user(&q.text),
        c.kind_word(),
        c.category_word(),
        on_off(q.fits_only),
        q.view.word(),
        on_off(q.include_inactive)
    ));
    let shown = c.shown().min(crate::shell::part_chooser::PART_ROWS);
    lines.push(format!("  results showing {} to {shown}", usize::from(shown > 0)));
    for (i, o) in c.offers.iter().take(shown).enumerate() {
        let source = if o.held {
            "project".to_owned()
        } else {
            format!(
                "library \"{}\"",
                user(
                    &o.library
                        .as_ref()
                        .map_or_else(String::new, |l| strings::render(&l.1))
                )
            )
        };
        let mut line = format!(
            "  result {} \"{}\" \"{}\" \"{}\" {source} compatible {}",
            i + 1,
            user(&o.part_number),
            user(&o.manufacturer),
            user(&o.description),
            o.fit.word()
        );
        if o.favourite {
            line.push_str(" favourite");
        }
        if let Some(why) = c.misfit(i) {
            line.push_str(&format!(" greyed \"{}\"", user(&why)));
        }
        if c.is_in_use(o) {
            line.push_str(" in-use");
        }
        if c.cursor == Some(i) {
            line.push_str(" cursor");
        }
        lines.push(line);
    }
    // The parts that cannot stand there, counted while the list leaves them out.
    if c.shown() < c.offers.len() {
        lines.push(format!("  cannot {}", c.offers.len() - c.shown()));
    }
}
