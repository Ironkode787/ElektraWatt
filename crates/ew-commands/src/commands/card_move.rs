// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Move to page of a PLC card drawn over pages of its own (doc 10 §3.6): its shares move in one command, so that the
//! preview card reads the whole move (the pages it goes to, the wires it keeps as pairs of interruption points, the
//! pages that go with it) before anything changes.

use ew_ids::Id;
use ew_mltext::MlText;
use ew_schema::{Page, Representation};
use ew_units::Pt2;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::{Command, Outcome};
use crate::commands::{DeletePages, KeepAsIps, MoveReps, MoveRepsToNewPage};
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::proxy::{MlTextS, Pt2S, UuidS};
use crate::tx::TxBuilder;

/// One share of a card on the move: the representations it draws on one page and where they go.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShareTo {
    /// The representations, at least one, all on one page.
    #[schemars(with = "Vec<UuidS>")]
    pub reps: Vec<Id<Representation>>,
    /// The page they go to; absent: a new page, as `rep.move_to_new_page` makes it with `number` and `title`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub page: Option<Id<Page>>,
    /// The displacement on `page`, as `rep.move`'s `delta`; default `[0, 0]`.
    #[serde(default, skip_serializing_if = "is_origin")]
    #[schemars(with = "Pt2S")]
    pub delta: Pt2,
    /// The new page's folio number, as `rep.move_to_new_page`'s `number`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    /// The new page's title, as `rep.move_to_new_page`'s `title`.
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub title: MlText,
}

/// Whether a share stands where it stood.
fn is_origin(d: &Pt2) -> bool {
    *d == Pt2::ORIGIN
}

/// `rep.move_shares`: the shares of a card drawn over several pages moved whole, in one undo step: each in order as
/// `rep.move` (a share with `page`) or `rep.move_to_new_page` (without) moves it, a wire whose other end stays behind
/// kept by `keep` as those keep it, and refused as they refuse. Then a page a share left that holds nothing at all (no
/// symbol, wire, junction, text or box) goes, as `page.delete` without its devices, each with a notice that names it;
/// one that still holds something and is among `retitle` takes the title `left_title`. Outcome: the moves' notices,
/// then those of the pages that go.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveShares {
    /// The shares, in page order, at least one.
    pub shares: Vec<ShareTo>,
    /// The interruption points that keep a wire whose other end stays behind, as `rep.move`'s `keep`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep: Option<KeepAsIps>,
    /// The pages left that take `left_title` when they stay.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(with = "Vec<UuidS>")]
    pub retitle: Vec<Id<Page>>,
    /// The title of a page of `retitle` that stays.
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub left_title: MlText,
}

impl Command for MoveShares {
    const NAME: &'static str = "rep.move_shares";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        if self.shares.is_empty() || self.shares.iter().any(|s| s.reps.is_empty()) {
            return tx.reject(text!("refusal-rep-move-nothing"));
        }
        // The pages the shares leave, read before anything moves.
        let mut left: Vec<Id<Page>> = Vec::new();
        for share in &self.shares {
            let page = tx.require::<Representation>(share.reps[0])?.page;
            if !left.contains(&page) {
                left.push(page);
            }
        }
        let mut notices = Vec::new();
        for share in &self.shares {
            let moved = match share.page {
                Some(page) => MoveReps {
                    reps: share.reps.clone(),
                    delta: share.delta,
                    page: Some(page),
                    steps: None,
                    items: Vec::new(),
                    routes: Vec::new(),
                    connect: Vec::new(),
                    into: None,
                    keep: self.keep.clone(),
                }
                .run(tx)?,
                None => MoveRepsToNewPage {
                    reps: share.reps.clone(),
                    title: share.title.clone(),
                    number: share.number,
                    items: Vec::new(),
                    new_section: None,
                    keep: self.keep.clone(),
                }
                .run(tx)?,
            };
            notices.extend(moved.notices);
        }
        let arrived: Vec<Id<Page>> = self.shares.iter().filter_map(|s| s.page).collect();
        let mut empty = Vec::new();
        for page in left.into_iter().filter(|p| !arrived.contains(p)) {
            if holds_nothing(tx, page) {
                notices.push(text!(
                    "notice-move-shares-page-goes",
                    crate::words::folio(tx, page).unwrap_or_default()
                ));
                empty.push(page);
            } else if self.retitle.contains(&page) {
                tx.update::<Page>(page, |p| p.title = self.left_title.clone())?;
            }
        }
        if !empty.is_empty() {
            DeletePages {
                pages: empty,
                delete_devices: false,
            }
            .run(tx)?;
        }
        Ok(Outcome {
            notices,
            ..Outcome::default()
        })
    }
}

/// Whether page `page` holds nothing at all: no symbol, wire, junction, text or box.
pub(super) fn holds_nothing(tx: &TxBuilder<'_>, page: Id<Page>) -> bool {
    tx.reps_on_page(page).is_empty()
        && tx.connections_on_page(page).is_empty()
        && tx.junctions_on_page(page).is_empty()
        && tx.page_items_on_page(page).is_empty()
        && tx.structure_boxes_on_page(page).is_empty()
}
