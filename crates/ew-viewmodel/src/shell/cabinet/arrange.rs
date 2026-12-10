// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Arrange and route (docs/design/06a-drafting.md §7.1, §7.3): the plan of the selection or the page
//! (`Session::arrange_plan`) always opens a preview card first. The card lists the symbols that move (the far moves
//! first), the wires the person drew that get a new route, and what is left as it is; unticking a row plans again with
//! that symbol where it stands, or that wire as it runs. The canvas shows the page as the plan would leave it, the
//! moved symbols tinted with their old places outlined (`Whole::arrange_page`, `Whole::arrange_moves`); the
//! window shows the page as it is while B is held. Apply stores the plan's one `layout.apply`: one undo step.
//!
//! **Reads.** One `Session::arrange_plan` and one `Session::preview_page` when the card opens and on each tick; the
//! canvas reads the card's page, nothing per frame.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ew_api::drafting::{InTheWay, Side, StripHeld};
use ew_api::output::Uuid;
use ew_api::routing::{RoutePlan, RouteScope};
use serde_json::{Map, Value};

use super::State;
use super::dialogs::CabinetOrigin;
use crate::canvas::CanvasPage;
use crate::notifications::{Note, NoteTone};
use crate::properties::{ArrangeCard, ArrangeRow, Card};
use crate::shell::CardOrigin;
use crate::shell::Frame;
use crate::shell::Outcome;
use crate::shell::whole::Area;
use crate::strings;
use crate::{count_key, key};

/// Gives each forked page of a card its own revision number for the window's tile cache: counted down from the top
/// of the range, which no revision of a project reaches.
static FORKS: AtomicU64 = AtomicU64::new(0);

impl Area<State> {
    /// `layout.arrange` (Arrange and route): the plan of the selected symbols and wires, or with nothing of the page
    /// selected of the page, as a preview card; nothing changes until Apply. Nothing to arrange: a toast says so.
    pub(crate) fn act_layout_arrange(&mut self) -> Outcome {
        let scope = self.route_selection_ids();
        let fitted = self.canvas().is_some_and(|c| c.is_fitted());
        let out = self.arrange_with(scope, Vec::new(), Vec::new(), Vec::new());
        self.tools.refit = self
            .area
            .as_ref()
            .map(|a| a.focused)
            .filter(|_| fitted && self.arrange_card().is_some());
        // The card's proposal is the whole page: it is fitted, and so fits again into what the Preview pane leaves.
        if self.arrange_card().is_some()
            && let Some(g) = self.area.as_ref().map(|a| a.focused)
            && let Some(c) = self.canvas_mut(g)
        {
            c.fit_again();
        }
        out
    }

    /// Plans Arrange and route over `scope` (empty: the page) with the rows `unticked` (symbols and wires by ID) and
    /// the wires `unlisted` kept as they stand, and opens its card; `listed` are the symbols the card listed before,
    /// which stay listed unticked. Nothing left to apply after an untick: the card closes and a toast says that.
    fn arrange_with(
        &mut self,
        scope: Vec<Uuid>,
        unticked: Vec<Uuid>,
        unlisted: Vec<Uuid>,
        listed: Vec<ArrangeRow>,
    ) -> Outcome {
        let Some(folio) = self.current_folio().map(str::to_owned) else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let frame: &mut Frame = self;
        let session = &or_return!(crate::shell::gated(&frame.project)).session;
        let range = if scope.is_empty() {
            RouteScope::Page
        } else {
            RouteScope::Selection(scope.clone())
        };
        let kept: Vec<Uuid> = unticked.iter().chain(&unlisted).copied().collect();
        let Some(plan) = session.arrange_plan(&folio, &range, &kept) else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let Some(params) = plan.params.clone() else {
            frame.property_grid.card = None;
            let why = in_the_way(session, &folio, &plan);
            if !unticked.is_empty() {
                self.notify(strings::text(key!("toast-arrange-none-left")).to_owned(), false);
            } else if why.is_empty() {
                self.notify_toned(
                    strings::text(key!("toast-arrange-nothing")).to_owned(),
                    NoteTone::Info,
                );
            } else {
                // A result toast (doc 16a §6.10): "Nothing to arrange" its title, what stands in the way its line. Where
                // several things do, the toast shows the first and how many more; its tooltip and the log show all.
                let text = strings::format(key!("arrange-blocked"), &[&why.join(" ")]);
                let brief = (why.len() > 1).then(|| {
                    let more = strings::format_count(count_key!("arrange-blocked-more"), why.len() - 1);
                    strings::format(key!("arrange-blocked"), &[&format!("{} {more}", why[0])])
                });
                self.notes.push(Note {
                    brief,
                    ..Note::new("edit", text).toned(NoteTone::Info)
                });
            }
            return Outcome::Done;
        };
        let card = arrange_card(session, &folio, scope, &plan, &unticked, &listed);
        let out = self.preview_host_card_as(
            &params,
            key!("reason-arrange"),
            CardOrigin::Cabinet(CabinetOrigin::Arrange(Box::new(card))),
        );
        self.tools.arranged = self.forked_page(&folio);
        out
    }

    /// The page the open card's preview would leave, as the canvas shows it.
    fn forked_page(&self, folio: &str) -> Option<Arc<CanvasPage>> {
        let card = self.property_grid.card.as_ref()?;
        let preview = card.preview.result.as_ref().ok()?;
        let session = &self.project.as_ref()?.session;
        let shown = self.canvas()?.page();
        let page = session.preview_page(preview, folio)?;
        let fork = FORKS.fetch_add(1, Ordering::Relaxed);
        let mut out = CanvasPage::new(
            u64::MAX - fork,
            folio,
            &shown.title,
            (page.width.0, page.height.0),
            Arc::new(page.content),
            shown.grid,
        );
        out.session = shown.session;
        Some(Arc::new(out))
    }

    /// The open Arrange and route card, while it is current.
    fn arrange_card(&self) -> Option<&ArrangeCard> {
        let card = self.property_grid.card.as_ref()?;
        let CardOrigin::Cabinet(CabinetOrigin::Arrange(a)) = &card.origin else {
            return None;
        };
        (self.revision() == Some(card.preview.base_rev)).then_some(a.as_ref())
    }

    /// The page as an open Arrange and route card would leave it, on the canvas of `group` when that shows the card's
    /// page: the window paints it in place of the page (but while B is held).
    pub fn arrange_page(&self, group: usize) -> Option<Arc<CanvasPage>> {
        let card = self.arrange_card()?;
        let canvas = self.canvas_of(group)?;
        (canvas.page().folio == card.folio).then(|| self.tools.arranged.clone())?
    }

    /// The symbols an open Arrange and route card moves on the canvas of `group`, each as its body where it stands and
    /// where it goes, in sheet nm `[x0, y0, x1, y1]`: the window tints the new place, outlines the old one faintly and
    /// joins them by a dotted line.
    pub fn arrange_moves(&self, group: usize) -> Vec<([i64; 4], [i64; 4])> {
        let (Some(card), Some(canvas)) = (self.arrange_card(), self.canvas_of(group)) else {
            return Vec::new();
        };
        let page = canvas.page();
        if page.folio != card.folio {
            return Vec::new();
        }
        let sheet = |r: [i64; 4]| {
            let (a, b) = (
                page.snapper.page_to_sheet((r[0], r[1])),
                page.snapper.page_to_sheet((r[2], r[3])),
            );
            [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]
        };
        card.shifts.iter().map(|(a, b)| (sheet(*a), sheet(*b))).collect()
    }

    /// `layout.arrange_tick {row?, all?}`: ticks or unticks row `row` of the open card's symbols and wires (in that
    /// order), or with `all` ticks (`true`) or unticks (`false`) every row of the wires you drew, and plans again with
    /// every unticked one kept as it stands. A plan made again brings in no wire you drew that the card did not list:
    /// those keep their routes too, so that an unticked row is the last word on your wires (untick all: none of them
    /// changes). Refused without an Arrange and route card or with neither parameter.
    pub(crate) fn act_layout_arrange_tick(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(card) = self.property_grid.card.as_ref().and_then(|c| match &c.origin {
            CardOrigin::Cabinet(CabinetOrigin::Arrange(a)) => Some(a.as_ref().clone()),
            _ => None,
        }) else {
            return Outcome::refused(key!("reason-arrange-tick"));
        };
        let rows: Vec<&ArrangeRow> = card.parts.iter().chain(&card.wires).collect();
        let mut unticked: Vec<Uuid> = rows.iter().filter(|r| !r.ticked).map(|r| r.id).collect();
        if let Some(all) = p.get("all").and_then(Value::as_bool) {
            unticked.retain(|id| !card.wires.iter().any(|w| w.id == *id));
            if !all {
                unticked.extend(card.wires.iter().map(|w| w.id));
            }
        } else {
            let row = p
                .get("row")
                .and_then(Value::as_u64)
                .map_or(usize::MAX, |r| usize::try_from(r).unwrap_or(usize::MAX));
            let Some(hit) = rows.get(row) else {
                return Outcome::refused(key!("reason-arrange-tick"));
            };
            if hit.ticked {
                unticked.push(hit.id);
            } else {
                unticked.retain(|id| *id != hit.id);
            }
        }
        let listed = card.parts.clone();
        let unlisted: Vec<Uuid> = self
            .project
            .as_ref()
            .and_then(|p| p.session.page_draft(&card.folio))
            .map(|d| {
                d.wires
                    .iter()
                    .filter(|w| !w.computed && !w.route.is_empty())
                    .map(|w| w.id.0)
                    .filter(|id| !card.wires.iter().any(|r| r.id == *id))
                    .collect()
            })
            .unwrap_or_default();
        self.arrange_with(card.scope, unticked, unlisted, listed)
    }

    /// `layout.arrange_as_is`: what B does while an Arrange and route card is open (the window shows the page as it is
    /// while the key is held); it changes nothing.
    pub(crate) fn act_layout_arrange_as_is(&mut self) -> Outcome {
        Outcome::Done
    }

    /// Whether B shows the page as it is: an Arrange and route card is open.
    pub(in crate::shell) fn arrange_shown(&self) -> bool {
        self.arrange_card().is_some()
    }

    /// Apply on an Arrange and route card: the plan's `layout.apply` commits as a bulk card's command does, and the
    /// toast says what moved and what was routed.
    pub(super) fn apply_arrange_card(&mut self, card: Card) -> Outcome {
        let toast = match &card.origin {
            CardOrigin::Cabinet(CabinetOrigin::Arrange(a)) => strings::format(
                key!("toast-arrange-applied"),
                &[
                    &strings::render(&crate::shell::wiring::route_folio(&a.folio)),
                    &strings::format_count(count_key!("arrange-moved"), a.moved),
                    &strings::format_count(count_key!("arrange-routed"), a.routed),
                ],
            ),
            _ => String::new(),
        };
        let fresh = self.revision() == Some(card.preview.base_rev) && card.preview.result.is_ok();
        let out = self.apply_bulk_card(card);
        if fresh && out == Outcome::Done {
            self.notify(toast, true);
        }
        out
    }
}

/// The words of a move by `d` ticks: "6 steps right, 31 steps up".
fn move_words(d: ew_api::drafting::Pt) -> ew_api::Text {
    let step = ew_api::drafting::consts::TICKS_PER_STEP;
    let (x, y) = (i64::from(d.x / step), i64::from(d.y / step));
    let mut parts: Vec<ew_api::TextArg> = Vec::new();
    let n = |v: i64| usize::try_from(v.unsigned_abs()).unwrap_or(usize::MAX);
    let count = |key, v| ew_api::TextArg::Text(strings::counted(key, n(v), Vec::new()));
    if x > 0 {
        parts.push(count(count_key!("arrange-right"), x));
    } else if x < 0 {
        parts.push(count(count_key!("arrange-left"), x));
    }
    if y < 0 {
        parts.push(count(count_key!("arrange-up"), y));
    } else if y > 0 {
        parts.push(count(count_key!("arrange-down"), y));
    }
    ew_api::Text::bare(strings::joined(parts, ", "))
}

/// The words of a symbol left against a rule (doc 06a §4.7): what was in the way of its place on `side` of its host's
/// pin, `name` naming a symbol by its ID.
fn left_words(side: Side, why: InTheWay, name: impl Fn(Uuid) -> ew_api::Text) -> ew_api::Text {
    let place: ew_api::TextArg = strings::keyed(
        match side {
            Side::Up => key!("arrange-place-up"),
            Side::Down => key!("arrange-place-down"),
            Side::Left => key!("arrange-place-left"),
            Side::Right => key!("arrange-place-right"),
        },
        Vec::new(),
    )
    .into();
    let with = |key, other: Option<Uuid>| {
        let mut args = vec![place.clone()];
        args.extend(other.map(|p| ew_api::TextArg::Text(name(p))));
        strings::keyed(key, args)
    };
    match why {
        InTheWay::Room => with(key!("arrange-in-way-room"), None),
        InTheWay::Part(p) => with(key!("arrange-in-way-part"), Some(p.0)),
        InTheWay::Edge => with(key!("arrange-in-way-edge"), None),
        InTheWay::Text(Some(p)) => with(key!("arrange-in-way-text-of"), Some(p.0)),
        InTheWay::Text(None) => with(key!("arrange-in-way-text"), None),
        InTheWay::Wire => with(key!("arrange-in-way-wire"), None),
        InTheWay::Texts => with(key!("arrange-in-way-texts"), None),
        InTheWay::Crossings => with(key!("arrange-in-way-crossings"), None),
        InTheWay::NoGain => with(key!("arrange-in-way-no-gain"), None),
    }
}

/// A symbol by its tag, else "a symbol", as a text where a name stands: its tag as it is, the fallback by key.
fn symbol_name(session: &ew_api::Session, id: Uuid) -> ew_api::Text {
    session.symbol_name(id).map_or_else(
        || strings::keyed(key!("arrange-a-symbol"), Vec::new()),
        ew_api::Text::bare,
    )
}

/// What stands in the way of a plan that changes nothing (doc 06a §4.9), one sentence each: the symbols left against a
/// rule, the strips of terminals that did not open to their card's channels, the wires without a way (with what is in it,
/// where the router found that), and the faults the page keeps; empty for a page that is in order.
fn in_the_way(session: &ew_api::Session, folio: &str, plan: &RoutePlan) -> Vec<String> {
    let name = |id: Uuid| symbol_name(session, id);
    let arg = |id: Uuid| ew_api::TextArg::Text(name(id));
    let mut out: Vec<ew_api::Text> = plan
        .left
        .iter()
        .map(|(id, side, why)| {
            strings::keyed(
                key!("arrange-blocked-symbol"),
                vec![arg(id.0), left_words(*side, *why, name).into()],
            )
        })
        .collect();
    // The symbols too far off the sheet to be arranged (doc 06a §2.1).
    for id in &plan.beyond {
        out.push(strings::keyed(
            key!("arrange-blocked-symbol"),
            vec![
                arg(id.0),
                strings::keyed(key!("arrange-beyond"), Vec::new()).into(),
            ],
        ));
    }
    // The strips of terminals that did not open to their card's channels, with what held each (doc 06a §4.4).
    for (first, why) in &plan.held {
        let strip = arg(first.0);
        out.push(match why {
            StripHeld::Order => strings::keyed(key!("arrange-held-order"), vec![strip]),
            StripHeld::Room => strings::keyed(key!("arrange-held-room"), vec![strip]),
            StripHeld::Part(p) => strings::keyed(key!("arrange-held-part"), vec![strip, arg(p.0)]),
            StripHeld::Sheet => strings::keyed(key!("arrange-held-sheet"), vec![strip]),
            StripHeld::Worse => strings::keyed(key!("arrange-held-worse"), vec![strip]),
        });
    }
    out.extend(crate::shell::wiring::route_rows(session, folio, plan));
    for w in &plan.plan.after.findings.unrouted {
        if !plan.plan.unrouted.iter().any(|(x, _)| x == w) {
            out.push(strings::keyed(
                key!("arrange-blocked-unrouted"),
                vec![crate::shell::wiring::connection_arg(session, folio, w.0)],
            ));
        }
    }
    let faults = plan.plan.after.faults;
    if faults > 0 {
        out.push(strings::counted(
            count_key!("arrange-blocked-faults"),
            faults,
            Vec::new(),
        ));
    }
    out.iter().map(strings::render).collect()
}

/// The card of `plan` on page `folio` (module documentation).
fn arrange_card(
    session: &ew_api::Session,
    folio: &str,
    scope: Vec<Uuid>,
    plan: &RoutePlan,
    unticked: &[Uuid],
    listed: &[ArrangeRow],
) -> ArrangeCard {
    let name = |id: Uuid| symbol_name(session, id);
    let wire = |id: Uuid| {
        session
            .connection_words(folio, id)
            .unwrap_or_else(|| ew_api::Text::bare(""))
    };
    let area = session.page_draft(folio).map(|d| d.area).unwrap_or_default();
    let far = |d: ew_api::drafting::Pt| ew_api::drafting::far_move(area, d);
    // The symbols that move, the far ones first, then those unticked, each group in the order of the names as they read
    // when the card opens.
    let mut parts: Vec<(bool, String, ArrangeRow)> = plan
        .moves
        .iter()
        .map(|(id, d)| {
            let row = ArrangeRow {
                id: id.0,
                name: name(id.0),
                words: move_words(*d),
                ticked: true,
                kept: false,
            };
            (!far(*d), strings::render(&row.name), row)
        })
        .collect();
    parts.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| crate::shell::natural::natural_cmp(&a.1, &b.1))
            .then_with(|| a.2.id.cmp(&b.2.id))
    });
    let mut parts: Vec<ArrangeRow> = parts.into_iter().map(|(_, _, r)| r).collect();
    for r in listed.iter().filter(|r| unticked.contains(&r.id)) {
        parts.push(ArrangeRow {
            ticked: false,
            words: strings::keyed(key!("arrange-unticked"), Vec::new()),
            ..r.clone()
        });
    }
    // The wires the person drew that get a new route, then those unticked.
    let mut wires: Vec<ArrangeRow> = plan
        .plan
        .his
        .iter()
        .map(|w| ArrangeRow {
            id: w.0,
            name: wire(w.0),
            words: strings::keyed(key!("arrange-his"), Vec::new()),
            ticked: true,
            kept: false,
        })
        .collect();
    let tables = session.page_tables(folio);
    for id in unticked {
        if tables
            .as_ref()
            .is_some_and(|t| t.connections.iter().any(|c| c.id == *id))
        {
            wires.push(ArrangeRow {
                id: *id,
                name: wire(*id),
                words: strings::keyed(key!("arrange-his-unticked"), Vec::new()),
                ticked: false,
                kept: false,
            });
        }
    }
    // Left as it is: the symbols kept in place, those without room, the wires without a way.
    let mut left: Vec<ArrangeRow> = Vec::new();
    if let Some(t) = &tables {
        for r in t
            .reps
            .iter()
            .filter(|r| r.locked && (scope.is_empty() || scope.contains(&r.id)))
        {
            left.push(ArrangeRow {
                id: r.id,
                name: name(r.id),
                words: strings::keyed(key!("arrange-kept"), Vec::new()),
                ticked: false,
                kept: true,
            });
        }
    }
    // Too far off the sheet to be arranged (doc 06a §2.1); a symbol the person locked is named once, as kept.
    for id in &plan.beyond {
        if !left.iter().any(|r| r.id == id.0) {
            left.push(ArrangeRow {
                id: id.0,
                name: name(id.0),
                words: strings::keyed(key!("arrange-beyond"), Vec::new()),
                ticked: false,
                kept: false,
            });
        }
    }
    for (id, side, why) in &plan.left {
        left.push(ArrangeRow {
            id: id.0,
            name: name(id.0),
            words: left_words(*side, *why, name),
            ticked: false,
            kept: false,
        });
    }
    let mut route = plan.clone();
    route.plan.his.clear();
    let ways = crate::shell::wiring::route_rows(session, folio, &route);
    // The bodies of the moved symbols where they stand and where they go, in page nm.
    let shifts = tables
        .as_ref()
        .map(|t| {
            plan.moves
                .iter()
                .filter_map(|(id, d)| {
                    let r = t.reps.iter().find(|r| r.id == id.0)?;
                    let (dx, dy) = ew_api::routing::Ticks::new(t.grid).move_nm(*d);
                    let b = r.body;
                    Some((b, [b[0] + dx, b[1] + dy, b[2] + dx, b[3] + dy]))
                })
                .collect()
        })
        .unwrap_or_default();
    let text = |t: ew_api::Text| ew_api::TextArg::Text(t);
    let moved = plan.moves.len();
    let across = plan.moves.iter().filter(|(_, d)| far(*d)).count();
    let mut symbols = strings::counted(count_key!("arrange-symbols"), moved, Vec::new());
    if across > 0 {
        symbols = strings::keyed(
            key!("arrange-across"),
            vec![text(symbols), across.to_string().into()],
        );
    }
    let routed = plan.plan.routes.iter().filter(|(_, r)| !r.is_empty()).count();
    let mut routes = strings::counted(count_key!("arrange-wires"), routed, Vec::new());
    // The wires the person drew that get a new route, counted in the lead.
    let yours = plan.plan.his.len();
    if yours > 0 {
        routes = strings::keyed(
            key!("arrange-yours"),
            vec![text(routes), yours.to_string().into()],
        );
    }
    let lead = strings::keyed(
        key!("arrange-lead"),
        vec![
            text(crate::shell::wiring::route_folio(folio)),
            text(symbols),
            text(routes),
        ],
    );
    let figures = |q: &ew_api::drafting::Quality| {
        text(strings::keyed(
            key!("arrange-figures"),
            vec![
                text(strings::counted(
                    count_key!("arrange-crossings"),
                    q.counts.crossings,
                    Vec::new(),
                )),
                text(strings::counted(
                    count_key!("arrange-bends"),
                    q.counts.bends,
                    Vec::new(),
                )),
                text(strings::counted(
                    count_key!("arrange-straight"),
                    q.counts.straight,
                    Vec::new(),
                )),
                text(strings::counted(
                    count_key!("arrange-through"),
                    q.counts.across_texts,
                    Vec::new(),
                )),
                text(strings::counted(
                    count_key!("arrange-faults"),
                    q.faults,
                    Vec::new(),
                )),
            ],
        ))
    };
    ArrangeCard {
        folio: folio.to_owned(),
        scope,
        lead,
        now: strings::keyed(key!("arrange-now"), vec![figures(&plan.plan.before)]),
        then: strings::keyed(key!("arrange-then"), vec![figures(&plan.plan.after)]),
        parts,
        wires,
        left,
        ways,
        shifts,
        moved,
        routed,
    }
}
