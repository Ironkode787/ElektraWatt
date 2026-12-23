// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Preview tab (FR-UI-022): the one card of the window (every origin: the property
//! grid's, the parts import's, the Pages navigator's reorder and the renumber dialogs' `bulk`) shown in a dockable tab
//! of the bottom dock, with its Summary, Entities, Tags, Xrefs and Pages; but the find pane's replace, whose card shows
//! inside the find pane (doc 16-panels §7.6) and opens no tab.
//!
//! **One preview, one model.** The card stays the property grid's state ([`crate::properties::Card`]); this module
//! keeps only what the tab adds: the card's labelled records (`Session::preview_entities`, one call per card, kept with
//! the card's key), its tag and cross-reference changes in display order and the folios of its affected pages. A card is
//! known by its key ([`card_key`]: the revision it was made on, its command and parameters, its origin), so a stale
//! card's rebuild (a new revision) is a new card and a card that comes back unchanged is not fetched twice.
//!
//! **Opening and closing.** A new card shows the tab (`Layout::with_bottom`, then `Layout::showing`) and leaves the
//! focus where it was. When the last card ends (Apply, Cancel), a tab the cards opened closes (an empty tab
//! took the canvas's height), while a tab that was in the layout before the first card (the user opened it by hand)
//! stays, showing "No preview is open"; closing the tab while a card is open cancels the card (the shell's
//! `sync_preview`).
//!
//! **Lists.** Each list of the describe text prints at most [`MAX_LIST`] lines, then `more <list word> <n>`; the
//! window virtualises them. Order: entities by `Session::preview_entities`' order; tags by their old text in natural
//! order; cross-references grouped by the folio of the representation's page in page order, then by their old text;
//! pages in page order. Nothing here reads a clock or a path.

use ew_api::commands::{Command as _, UpdateLibraryCopies};
use ew_api::output::PreviewEntity;

use crate::properties::Card;
use crate::{key, strings};

/// The most lines each list of the `preview` section prints before its `more` line.
pub const MAX_LIST: usize = 20;

/// What identifies a card: the revision it was prepared on, the command, its parameters as JSON text, the origin word.
pub type CardKey = (u64, String, String, &'static str);

/// The key of `card`.
pub fn card_key(card: &Card) -> CardKey {
    (
        card.preview.base_rev,
        card.preview.name.clone(),
        card.preview.command.to_string(),
        card.origin.word(),
    )
}

/// The changed fields of a record of `kind` (its top-level members) in words for the Preview tab's row: each by its label in a sentence (`part_number` → "part number"); a library copy's content hash
/// (`sha256`) is no field to a reader: it is left out when another field changed, and reads "content" when it is the
/// only change.
pub fn field_words(kind: &str, fields: &[String]) -> Vec<String> {
    let hash = |f: &String| f == "sha256";
    if !fields.is_empty() && fields.iter().all(hash) {
        return vec![crate::strings::text(key!("preview-field-content")).to_owned()];
    }
    // Each field by the property grid's label in the UI language, in a sentence ("kenmerk").
    fields
        .iter()
        .filter(|f| !hash(f))
        .map(|f| crate::strings::in_sentence(&crate::strings::field_label(kind, f)))
        .collect()
}

/// A changed record's line as the Preview tab and the history's popup show it, in the UI language: its change word,
/// its kind in a sentence, its label, and its changed fields in words in brackets (` (part number, quantity)`), empty
/// for none. A record said by what it does (a wire's way, `PreviewEntity::words`) is its words alone, in the label's
/// place.
pub fn change_line(e: &PreviewEntity) -> [String; 4] {
    if let Some(words) = &e.words {
        return [
            String::new(),
            String::new(),
            crate::strings::render(words),
            String::new(),
        ];
    }
    let (change, kind) = entity_words(e);
    let fields = field_words(&e.kind, &e.fields);
    let fields = if fields.is_empty() {
        String::new()
    } else {
        format!(" ({})", fields.join(", "))
    };
    [change.to_owned(), kind, e.label.clone(), fields]
}

/// A changed record's line in words (W52 F6): its change word ("changed", "gewijzigd") and its kind in a
/// sentence ("device", "apparaat") in the UI language.
pub fn entity_words(e: &PreviewEntity) -> (&'static str, String) {
    let change = crate::strings::text(match e.change {
        "added" => key!("preview-change-added"),
        "removed" => key!("preview-change-removed"),
        _ => key!("preview-change-changed"),
    });
    (change, crate::properties::kind_plural(&e.kind, 1))
}

/// Counts in words joined by `sep` (" · "): the first always, each other only when it is not zero (a
/// preview read "0 cross-reference texts").
pub(crate) fn counted(parts: &[(crate::strings::CountKey, usize)], sep: &str) -> String {
    parts
        .iter()
        .enumerate()
        .filter(|(i, (_, n))| *i == 0 || *n > 0)
        .map(|(_, (key, n))| crate::strings::format_count(*key, *n))
        .collect::<Vec<_>>()
        .join(sep)
}

/// How many items the card of `command` counts in its `preview`: its summary, its Changes list and the status bar. An
/// item is a changed record, but for `library.update`, whose item is a library copy, what a person updates and what the
/// sentence after Apply counts ([`ew_api::copies_updated`]); the records under a copy (a part's functions and
/// representations) belong to it.
pub(crate) fn item_count(command: &str, preview: &ew_api::Preview) -> usize {
    if command == UpdateLibraryCopies::NAME {
        ew_api::copies_updated(preview)
    } else {
        preview.diff().len()
    }
}

/// The words of [`item_count`] in the summary of the card of `command`: a library copy is a library item, as Update…'s
/// button and the sentence after Apply name it; any other item is an item.
pub(crate) fn item_words(command: &str) -> crate::strings::CountKey {
    if command == UpdateLibraryCopies::NAME {
        crate::count_key!("preview-library-items")
    } else {
        crate::count_key!("preview-records")
    }
}

/// `entities`, the records of `preview`, as the Changes list of the card of `command` lists them: one line per item
/// ([`item_count`]).
pub(crate) fn item_entities(
    command: &str,
    preview: &ew_api::Preview,
    mut entities: Vec<PreviewEntity>,
) -> Vec<PreviewEntity> {
    if command == UpdateLibraryCopies::NAME {
        let copies = ew_api::updated_copies(preview);
        entities.retain(|e| copies.contains(&e.id));
    }
    entities
}

/// The lead of the card of a Save of his own parts that the project holds (doc 07 §5.9): that nothing is saved yet,
/// what Apply saves to My parts, every part by its number, and the copies of this project that change with them.
pub(crate) fn part_save_lead(p: &crate::properties::PartCard) -> String {
    // Its yes is Save alone where it asks only to say that a cabinet keeps its sizes.
    let lead = if p.keeps_only {
        crate::count_key!("part-save-lead-keeps")
    } else {
        crate::count_key!("part-save-lead")
    };
    let saves = crate::strings::format_counted(lead, p.saves.len(), &[&p.saves.join(", ")]);
    if p.held.is_empty() {
        return saves;
    }
    let held = crate::strings::format_counted(
        crate::count_key!("part-save-held"),
        p.held.len(),
        &[&p.held.join(", ")],
    );
    format!("{saves} {held}")
}

/// What a card's count of items is made of, in the UI language: the count, then each kind's count in words, the
/// largest first, then by kind ("43 items: 18 connections, 12 symbols, 1 page").
pub(crate) fn records_made_of(entities: &[PreviewEntity]) -> String {
    let mut kinds: Vec<(&str, usize)> = Vec::new();
    for e in entities {
        match kinds.iter_mut().find(|(k, _)| *k == e.kind) {
            Some((_, n)) => *n += 1,
            None => kinds.push((&e.kind, 1)),
        }
    }
    kinds.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let parts: Vec<String> = kinds
        .iter()
        .map(|(kind, n)| format!("{n} {}", crate::properties::kind_plural(kind, *n)))
        .collect();
    crate::strings::format(
        key!("preview-records-made-of"),
        &[
            &crate::strings::format_count(crate::count_key!("preview-records"), entities.len()),
            &parts.join(", "),
        ],
    )
}

/// One cross-reference text change: the folio of the representation's page (empty when it has none), the text before
/// and after.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct XrefChange {
    /// The folio of the page the text is printed on.
    pub folio: String,
    /// The text before.
    pub before: String,
    /// The text after.
    pub after: String,
}

/// One wire or tube whose printed number a card changes: the number before and after, and its two ends.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct WireChange {
    /// The number before.
    pub before: String,
    /// The number after.
    pub after: String,
    /// The wire's two ends, each as the card's model names it (`-102F1:2`, `-102K1:A1`); `None` where the card's model has
    /// no such wire. [`WireChange::ends_words`] says them.
    pub ends: Option<[String; 2]>,
}

impl WireChange {
    /// The wire's two ends in the window's language, "from -102F1:2 to -102K1:A1"; empty where there are none.
    pub fn ends_words(&self) -> String {
        self.ends.as_ref().map_or_else(String::new, |[a, b]| {
            strings::format(key!("preview-wire-ends"), &[a, b])
        })
    }
}

/// A notice of the Preview pane: its words by key, worded where the pane draws them ([`PreviewNotice::words`]), so an
/// open card follows a language switch; for one that says a change from one value to another (a channel's new address,
/// a page's new folio), its words before the change's arrow and after it ([`PreviewNotice::change`]), which the pane
/// draws apart.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PreviewNotice {
    /// The words by key; for a notice of a list, what the list holds ("Devices").
    pub(crate) words: ew_api::Text,
    /// Whether it stands under the notice before it, which heads it (an updated part's changes under its name): the pane
    /// indents it.
    pub under: bool,
    /// The list it names, every item whole ("-101F1", "-101G1", …): the pane shows the items its row has room for and
    /// how many more, and the whole list when the row is opened.
    pub items: Vec<String>,
}

impl PreviewNotice {
    /// A notice of words alone.
    pub(crate) fn line(words: ew_api::Text) -> PreviewNotice {
        PreviewNotice {
            words,
            under: false,
            items: Vec::new(),
        }
    }

    /// Whether the pane shows it whole, wrapped, never cut to its row: the work the command loses
    /// ([`ew_api::lost_work`]), which a person reads before Apply.
    pub fn whole(&self) -> bool {
        ew_api::lost_work(&self.words)
    }

    /// A notice that names a list: what the list holds, and its items.
    pub(crate) fn list(words: ew_api::Text, items: Vec<String>) -> PreviewNotice {
        PreviewNotice {
            items,
            ..PreviewNotice::line(words)
        }
    }

    /// The notice in full: its words, and the whole list after them.
    pub fn text(&self) -> String {
        if self.items.is_empty() {
            self.words()
        } else {
            strings::format(
                key!("preview-notice-list"),
                &[&self.words(), &self.items.join(", ")],
            )
        }
    }
}

/// `items` shortened to the first `shown` of them and how many more there are ("101, 102 and 7 more"), the one
/// way a list too long for its place is cut: whole items, never half of one.
pub fn shortened(items: &[String], shown: usize) -> String {
    match items.get(shown..) {
        Some(rest) if !rest.is_empty() => strings::format(
            key!("list-and-more"),
            &[&items[..shown].join(", "), &rest.len().to_string()],
        ),
        _ => items.join(", "),
    }
}

/// The Preview tab's state: the lists of the card it was made for.
#[derive(Default, Debug)]
pub struct PreviewPane {
    pub(crate) key: Option<CardKey>,
    pub(crate) entities: Vec<PreviewEntity>,
    pub(crate) tags: Vec<(String, String)>,
    pub(crate) xrefs: Vec<XrefChange>,
    /// The wire numbers that change, old → new, with their wires' ends, in natural order of the new number.
    pub(crate) wires: Vec<WireChange>,
    /// The tube numbers that change, as the wires'.
    pub(crate) tubes: Vec<WireChange>,
    pub(crate) pages: Vec<(String, Option<String>)>,
    /// What the command says it changes beyond its records (`Outcome::notices`): the re-address preview's old to new
    /// address per channel (`channel 3 of -201U5: Q10.3 → Q2.3`), a freeze's count.
    pub(crate) notices: Vec<PreviewNotice>,
    /// Whether the card chain opened the tab (it was not in the layout when the first card came): the tab then closes
    /// when the last card is applied or cancelled; a tab the user opened by hand stays.
    pub(crate) opened_by_card: bool,
}

impl PreviewPane {
    /// The records the card changes (`Session::preview_entities`).
    pub fn entities(&self) -> &[PreviewEntity] {
        &self.entities
    }

    /// The tag changes `(before, after)`, by the old tag in natural order.
    pub fn tags(&self) -> &[(String, String)] {
        &self.tags
    }

    /// The cross-reference text changes, grouped by folio in page order.
    pub fn xrefs(&self) -> &[XrefChange] {
        &self.xrefs
    }

    /// The wire numbers that change, each with its wire's ends, by the new number in natural order (doc 08 §5.4, doc 16
    /// §7.6).
    pub fn wires(&self) -> &[WireChange] {
        &self.wires
    }

    /// The tube numbers that change, each with its tube's ends, by the new number in natural order.
    pub fn tubes(&self) -> &[WireChange] {
        &self.tubes
    }

    /// The folios of the pages whose content changes, in page order, each with the folio the card gives it when that
    /// is another ("106 → 104").
    pub fn pages(&self) -> &[(String, Option<String>)] {
        &self.pages
    }

    /// The command's notices, in its order.
    pub fn notices(&self) -> &[PreviewNotice] {
        &self.notices
    }

    /// The words of the command's notices in full, in its order.
    pub fn notice_words(&self) -> Vec<String> {
        self.notices.iter().map(PreviewNotice::text).collect()
    }

    /// Forgets the card's lists.
    pub(crate) fn clear(&mut self) {
        *self = PreviewPane::default();
    }
}

#[cfg(test)]
mod tests {
    use super::field_words;

    fn words(fields: &[&str]) -> Vec<String> {
        field_words(
            "part",
            &fields.iter().map(|f| (*f).to_owned()).collect::<Vec<_>>(),
        )
    }

    /// The importer's own member of a part (`eplan.accessories`, `eplan.variants`) reads in words, not as
    /// the name of the importer.
    #[test]
    fn the_eplan_member_of_a_part_reads_as_accessories_and_variants() {
        assert_eq!(words(&["eplan"]), ["accessories and variants"]);
    }

    /// A command's notice is lower-case, to stand after a title in a toast; on the row of its own the Preview pane draws
    /// it on (Move to page's pairs kept, a channel's new address), it starts with a capital in either language.
    #[test]
    fn a_notice_on_its_own_row_starts_with_a_capital() {
        use crate::strings::{keyed, set_locale};
        let wire = keyed(crate::key!("refusal-words-wire"), vec!["101.8".into()]);
        let pair = super::PreviewNotice::line(keyed(
            crate::key!("notice-rep-move-keep-pair"),
            vec![wire.into(), "1L2-1".into()],
        ));
        let change = super::PreviewNotice::line(keyed(
            crate::key!("notice-plc-readdress"),
            vec![
                "3".into(),
                "-201U5".into(),
                keyed(crate::key!("notice-change"), vec!["Q10.3".into(), "Q2.3".into()]).into(),
            ],
        ));
        for language in ["en", "nl"] {
            assert!(set_locale(language));
            let words = pair.words();
            assert!(words.starts_with(char::is_uppercase), "{words}");
            let (before, after) = change.change().expect("a change");
            assert!(before.starts_with(char::is_uppercase), "{before}");
            assert_eq!(after, "Q2.3");
        }
        assert!(set_locale("en"));
    }

    #[test]
    fn field_words_drop_the_content_hash_name_a_lone_one_content_and_read_underscores_as_spaces() {
        assert_eq!(
            words(&["description", "sha256", "version"]),
            ["description", "version"]
        );
        assert_eq!(words(&["sha256"]), ["content"]);
        assert_eq!(words(&["part_number", "tag"]), ["part number", "tag"]);
        assert!(words(&[]).is_empty());
    }
}
