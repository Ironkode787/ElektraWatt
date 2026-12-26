// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Move to page… (doc 06 §3.4): the selected symbols onto another page of its kind, and the preview card a move opens
//! first, which a PLC card's Move to page shares when it keeps a wire to what stays behind as a pair of interruption
//! points or leaves selected texts and boxes on the page.

use ew_api::DynCommand;
use ew_api::commands::{Command as _, CreateSection, KeepAsIps, MoveReps, MoveRepsToNewPage, MoveShares};
use ew_api::output::{Id, PageRow, Uuid};
use ew_api::symbols::MlText;
use ew_units::Pt2;
use serde_json::{Map, Value};

use crate::key;
use crate::shell::CardOrigin;
use crate::shell::Frame;
use crate::shell::{Outcome, Whole, failed, string_param};
use crate::strings;
use crate::tools::{EntityKind, selection_kinds};

/// The key of the notice by which a move names a pair of interruption points it makes.
const PAIR: &str = "notice-rep-move-keep-pair";

/// A cross-page move as [`Frame::move_card`] shows it: its command, whose members give the card's lead.
pub(super) enum PageMove<'a> {
    /// `rep.move` onto another page.
    ToPage(&'a MoveReps),
    /// `rep.move_to_new_page`.
    ToNewPage(&'a MoveRepsToNewPage),
    /// `rep.move_shares` of a PLC card over pages, with its lead: the card and the pages it goes to.
    Shares(&'a MoveShares, ew_api::Text),
}

impl Frame {
    /// The folio `rep.move_to_new_page` gives the page it makes after the page `after` (`number`), where
    /// a made page of that page's kind goes ([`Frame::new_page_proposal`]), with the section it makes for it where
    /// no section is for the kind (`new_section`); neither where the proposal is no number.
    pub(super) fn new_page_folio(&self, after: Uuid) -> (Option<u32>, Option<CreateSection>) {
        let kind = self
            .page_rows()
            .iter()
            .find(|r| r.id == after)
            .map(|r| ew_api::output::page_kind_name(&r.kind));
        let (folio, _) = self.new_page_proposal(Some(&format!("p:{after}")), kind.as_deref());
        let Ok(number) = folio.parse::<u32>() else {
            return (None, None);
        };
        let section = kind
            .and_then(|k| self.new_section_for(&k, number))
            .map(|(_, section)| section);
        (Some(number), section)
    }
}

impl Frame {
    /// Gives `cmd`, a move onto another page, its place there ([`ew_api::Session::landing`]): clear of what stands on
    /// that page, where its devices keep their location. The line for its card where the page has no room for it; the
    /// refusal where only the boxes of another location have.
    pub(super) fn stand_clear(&mut self, cmd: &mut MoveReps) -> Result<Option<ew_api::Text>, Outcome> {
        let folio = (self.page_rows().iter())
            .find(|r| Some(r.id) == cmd.page.map(|p| p.as_uuid()))
            .map(|r| r.folio.clone());
        let (Some(folio), Some(project)) = (folio, self.project.as_mut()) else {
            return Ok(None);
        };
        let Some(landing) = project.session.landing(cmd) else {
            let why = strings::keyed(key!("reason-move-other-location"), vec![folio.into()]);
            return Err(Outcome::Refused { reason: why });
        };
        cmd.delta = landing.delta;
        Ok((!landing.clear).then(|| strings::keyed(key!("preview-move-no-room"), vec![folio.into()])))
    }
}

impl Whole {
    /// What a cross-page move keeps a wire to what stays behind with, as a pair of interruption points: the forms of
    /// the page shown (`keep` of `rep.move` and `rep.move_to_new_page`); `None` where the page has none.
    pub(super) fn move_keep(&mut self) -> Option<KeepAsIps> {
        let (source, target, copies) = self.ip_forms().ok()?;
        let target = target.as_ref().unwrap_or(&source);
        Some(KeepAsIps {
            source: Id::from_uuid(source.copy),
            target: Id::from_uuid(target.copy),
            copies,
            alone: false,
        })
    }
}

impl Frame {
    /// A cross-page move (`rep.move` or `rep.move_to_new_page` as `page_move`, with its `keep` of
    /// [`Whole::move_keep`]): when the move keeps a wire to what stays behind as a pair of interruption points, or
    /// leaves selected texts and boxes on the page (`leaving`: the page left, its folio and the selected items/boxes,
    /// judged against the move's own preview), or finds no room on the page it goes to (`crowded`,
    /// [`Self::stand_clear`]'s line), or gives a device another location, or `always`, the preview card that lists the
    /// pairs and those lines under its lead, which says how many symbols move to which page (Apply moves); `None`
    /// otherwise, the caller then commits the move as it is, `keep` in it.
    pub(super) fn move_card(
        &mut self,
        page_move: PageMove<'_>,
        leaving: Option<(Uuid, &str, Vec<Uuid>)>,
        crowded: Option<ew_api::Text>,
        always: bool,
    ) -> Option<Outcome> {
        // What moves where: the card's summary leads with it and says what its count of items is made of.
        let (cmd, lead): (&dyn DynCommand, Option<ew_api::Text>) = match page_move {
            PageMove::ToNewPage(new) => (
                new,
                Some(strings::counted(
                    crate::count_key!("preview-move-lead-new"),
                    new.reps.len(),
                    vec![new.number.map(|n| n.to_string()).unwrap_or_default().into()],
                )),
            ),
            PageMove::ToPage(to) => {
                let lead = to.page.map(|page| {
                    let folio = self
                        .page_rows()
                        .iter()
                        .find(|r| r.id == page.as_uuid())
                        .map(|r| r.folio.clone())
                        .unwrap_or_default();
                    strings::counted(
                        crate::count_key!("preview-move-lead"),
                        to.reps.len(),
                        vec![folio.into()],
                    )
                });
                (to, lead)
            }
            PageMove::Shares(shares, lead) => (shares, Some(lead)),
        };
        let (notices, relocated, left) = (self.project.as_mut())
            .and_then(|p| {
                let preview = p.session.preview(cmd).ok()?;
                let left = leaving
                    .as_ref()
                    .map_or(0, |(page, _, ids)| p.session.items_staying(&preview, *page, ids));
                Some((
                    preview.outcome().notices.clone(),
                    p.session.relocated(&preview),
                    left,
                ))
            })
            .unwrap_or_default();
        let stays = (left > 0)
            .then(|| {
                let (_, folio, _) = leaving.as_ref()?;
                Some(strings::counted(
                    crate::count_key!("preview-move-stays"),
                    left,
                    vec![(*folio).into()],
                ))
            })
            .flatten();
        let relocated = relocated.into_iter().map(|r| {
            let place = |l: String| if l.is_empty() { "none".to_owned() } else { l };
            strings::keyed(
                key!("preview-move-relocated"),
                vec![
                    r.devices.join(", ").into(),
                    place(r.from).into(),
                    place(r.to).into(),
                ],
            )
        });
        let warned: Vec<ew_api::Text> = crowded.into_iter().chain(relocated).collect();
        let pairs = notices.iter().any(|n| n.key() == PAIR);
        let reason = match (pairs, &stays) {
            (true, _) => key!("reason-move-keeps-wires"),
            (false, Some(_)) => key!("reason-move-leaves-items"),
            (false, None) if always || !warned.is_empty() => key!("reason-move-preview"),
            (false, None) => return None,
        };
        // The section made for the new page is among the command's notices, which the card shows.
        let rows = (warned.into_iter().chain(stays))
            .map(crate::preview::PreviewNotice::line)
            .collect();
        let origin = CardOrigin::Bulk {
            rows,
            lead,
            made: None,
            title: None,
        };
        Some(self.preview_host_card_as(cmd, reason, origin))
    }
}

impl Whole {
    /// The pages the selected symbols can move to (Move to page…): the other pages of the kind of the page shown, in page
    /// order; multi-line and single-line diagrams are one kind.
    pub(crate) fn pages_to_move_to(&self) -> Vec<&PageRow> {
        let rows = self.page_rows();
        let here = self.canvas().map(|c| c.page().tables.page);
        let Some(from) = rows.iter().find(|r| Some(r.id) == here) else {
            return Vec::new();
        };
        let same = |r: &&PageRow| {
            r.id != from.id && (r.kind == from.kind || r.kind.is_schematic() && from.kind.is_schematic())
        };
        rows.iter().filter(same).collect()
    }

    /// `edit.move_to_page {page}` (Page ▸ Move to page…, which asks for the page when it is left out): the selected
    /// symbols of the page shown onto the page of folio `page` ([`Self::pages_to_move_to`]), clear of what stands
    /// there ([`Frame::stand_clear`]) (`new`: a new page where a made page of this one's kind goes, its folio as New
    /// page proposes it, [`Frame::new_page_folio`]), one undo step. Its preview card comes first
    /// ([`Frame::move_card`]): what moves where, the pairs of interruption points that keep a wire to what stays
    /// behind, the selected texts and boxes that stay on the page; Apply moves and shows the page
    /// ([`Frame::moved_to`]).
    pub(crate) fn act_move_to_page(&mut self, p: &Map<String, Value>) -> Outcome {
        let folio = match string_param(p, "page") {
            Ok(Some(f)) => f.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["page"]),
            Err(e) => return e,
        };
        let Some(page) = self.canvas().map(|c| c.page()) else {
            return Outcome::refused(key!("reason-no-pages"));
        };
        let here = page.tables.page;
        let reps: Vec<Id<_>> = crate::tools::transform::selected_reps(&self.tools.selection, page)
            .into_iter()
            .map(|e| Id::from_uuid(e.0))
            .collect();
        if reps.is_empty() {
            return Outcome::refused(key!("reason-move-select-symbols"));
        }
        // The selected texts and boxes that actually stay on `here` are read from the move's own preview.
        let selected_items: Vec<Uuid> = selection_kinds(&self.tools.selection, &page.tables)
            .iter()
            .filter(|(_, k)| matches!(k, EntityKind::Item | EntityKind::StructureBox))
            .map(|(e, _)| e.0)
            .collect();
        let from_folio = page.folio.clone();
        let leaving = (!selected_items.is_empty()).then_some((here, from_folio.as_str(), selected_items));
        let (number, new_section) = if folio == "new" {
            self.new_page_folio(here)
        } else {
            (None, None)
        };
        let keep = self.move_keep();
        // Its question says that a preview follows (the action `previews`): every move shows its card first.
        let (to_new, mut to_page);
        let mut crowded = None;
        let page_move = if folio == "new" {
            to_new = MoveRepsToNewPage {
                reps,
                title: MlText::default(),
                number,
                new_section,
                keep,
            };
            PageMove::ToNewPage(&to_new)
        } else {
            let to = (self.pages_to_move_to().into_iter()).find(|r| r.folio == folio);
            let Some(to) = to.map(|r| r.id) else {
                return failed(key!("error-bad-param"), &["page"]);
            };
            to_page = MoveReps {
                reps,
                delta: Pt2::ORIGIN,
                page: Some(Id::from_uuid(to)),
                steps: None,
                items: Vec::new(),
                routes: Vec::new(),
                connect: Vec::new(),
                into: None,
                keep,
            };
            crowded = match self.stand_clear(&mut to_page) {
                Ok(line) => line,
                Err(refused) => return refused,
            };
            PageMove::ToPage(&to_page)
        };
        // With `always` the card opens (or the preview refuses), so `None` does not come back.
        self.move_card(page_move, leaving, crowded, true)
            .unwrap_or(Outcome::Done)
    }
}

impl Frame {
    /// The page a move's card leaves on show after its Apply (`rep.move`'s page, the page `rep.move_to_new_page`
    /// made), as a move made at once shows it; `None` for another card.
    pub(super) fn moved_to(&self, card: &crate::properties::Card) -> Option<String> {
        let command = &card.edit.command;
        match command.name.as_str() {
            MoveReps::NAME => {
                let Ok(Some(moved)) = command.parse::<MoveReps>() else {
                    return None;
                };
                let page = moved.page?;
                self.page_rows()
                    .iter()
                    .find(|r| r.id == page.as_uuid())
                    .map(|r| r.folio.clone())
            }
            MoveRepsToNewPage::NAME => self.made_folios(card).into_iter().next(),
            MoveShares::NAME => self
                .shares_moved_to(card)
                .map(|(_, on)| on)
                .unwrap_or_default()
                .into_iter()
                .next(),
            _ => None,
        }
    }

    /// The pages a move of `card` to new pages (`rep.move_to_new_page`, `rep.move_shares`) makes and the PLC cards it
    /// moves there, which stand on them as [`Whole::keep_cards_inside`] keeps them; `None` for another card.
    pub(super) fn cards_to_new_pages(
        &self,
        card: &crate::properties::Card,
    ) -> Option<(Vec<String>, Vec<Uuid>)> {
        let command = &card.edit.command;
        let reps: Vec<Uuid> = match command.name.as_str() {
            MoveRepsToNewPage::NAME => (command.parse::<MoveRepsToNewPage>().ok()??.reps.iter())
                .map(|r| r.as_uuid())
                .collect(),
            MoveShares::NAME => (command.parse::<MoveShares>().ok()??.shares.iter())
                .filter(|s| s.page.is_none())
                .flat_map(|s| s.reps.iter().map(|r| r.as_uuid()))
                .collect(),
            _ => return None,
        };
        Some((self.made_folios(card), self.cards_of(&reps)))
    }

    /// The PLC cards that the representations `reps` draw, each once.
    pub(super) fn cards_of(&self, reps: &[Uuid]) -> Vec<Uuid> {
        let Some(session) = self.project_session() else {
            return Vec::new();
        };
        let q = session.query();
        let mut cards: Vec<Uuid> = (reps.iter())
            .filter_map(|r| q.reps().get(Id::from_uuid(*r)))
            .filter_map(|r| q.functions().get(*r.functions.first()?)?.device)
            .map(|d| d.as_uuid())
            .filter(|d| session.device_card_pins(*d).is_some_and(|c| c.is_card()))
            .collect();
        cards.sort_unstable();
        cards.dedup();
        cards
    }

    /// The folios of the pages the move of `card` makes, in page order, read from its preview.
    fn made_folios(&self, card: &crate::properties::Card) -> Vec<String> {
        let Some(preview) = card.preview.result.as_ref().ok() else {
            return Vec::new();
        };
        let rows = self.page_rows();
        (self
            .project_session()
            .map(|s| s.preview_folios(preview))
            .unwrap_or_default())
        .into_iter()
        .filter(|(id, _)| !rows.iter().any(|r| r.id == *id))
        .map(|(_, folio)| folio)
        .collect()
    }

    /// The card a `rep.move_shares` card moves and the folios of the pages it is drawn on after it, in order: the page
    /// its first share goes to, then the pages it makes; `None` for another card.
    pub(super) fn shares_moved_to(&self, card: &crate::properties::Card) -> Option<(Uuid, Vec<String>)> {
        let Ok(Some(moved)) = card.edit.command.parse::<MoveShares>() else {
            return None;
        };
        let session = self.project_session()?;
        let q = session.query();
        let rep = q.reps().get(*moved.shares.first()?.reps.first()?)?;
        let device = q.functions().get(*rep.functions.first()?)?.device?.as_uuid();
        let to = moved.shares.first()?.page.and_then(|page| {
            (self.page_rows().iter())
                .find(|r| r.id == page.as_uuid())
                .map(|r| r.folio.clone())
        });
        Some((device, to.into_iter().chain(self.made_folios(card)).collect()))
    }
}
