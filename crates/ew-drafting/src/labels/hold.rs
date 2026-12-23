// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A text stands where it stood (docs/design/06a-texts-window.md §5.5): [`hold`] compares a page as it printed before
//! an edit with the page after it and says where its texts stand then, and which places the program keeps for that.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Uuid;

use super::places::bx;
use super::units::{blocks, refit, stacked_marks, stagger, units};
use super::{Ground, Settled, Thing, Unit, authors_layout, own_places, places_of, settle};
use crate::consts::LABEL_CLEAR;
use crate::geom;
use crate::marks::with_marks;
use crate::model::{DraftPage, LabelId, LabelKind, Owner, PartId, Pt, Rect, Tick};

/// A page as it printed before an edit: what [`hold`] holds the texts of the page after it to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Stood {
    before: Arc<Before>,
    /// The parts whose texts the edit places anew (§5.5 rule 4).
    anew: BTreeSet<PartId>,
}

#[derive(PartialEq, Eq, Debug)]
struct Before {
    page: DraftPage,
    settled: Vec<Settled>,
}

impl Stood {
    /// The page `before` an edit, as it prints.
    pub fn on(before: &DraftPage) -> Stood {
        let mut page = with_marks(before).into_owned();
        page.stood = None;
        let settled = settle(&page);
        Stood {
            before: Arc::new(Before { page, settled }),
            anew: BTreeSet::new(),
        }
    }

    /// The same, with the texts of `parts` placed anew.
    #[must_use]
    pub fn anew(mut self, parts: impl IntoIterator<Item = PartId>) -> Stood {
        self.anew.extend(parts);
        self
    }
}

/// Where the texts of a page stand after an edit ([`hold`]).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Held {
    /// Every label where it stands, by ID.
    pub settled: Vec<Settled>,
    /// The kept places the edit changes, by label: the box relative to its part's `at`, or none where the text is free
    /// again.
    pub kept: Vec<(LabelId, Option<Rect>)>,
    /// The parts with a text that stepped aside for something the edit set on it (rule 5).
    pub stepped: BTreeSet<PartId>,
}

/// One text the program holds.
struct Line {
    id: LabelId,
    kind: LabelKind,
    /// Where it stood on the page before; `None` for a line that joins its block.
    was: Option<Rect>,
    /// Where it stands on the page after.
    at: Rect,
    /// Its symbol's own place there, and on the page before.
    own: Rect,
    own_was: Option<Rect>,
    /// It joins its part's texts at its author's place more freely than elsewhere (§5.3): its adapter gave it one.
    given: bool,
    /// It prints more than that place was made for ([`Label::overfull`](crate::Label)).
    overfull: bool,
}

impl Line {
    /// The line as a text at `at`, which is its author's place where `home` says so.
    fn text(&self, at: Rect, home: bool) -> Text {
        (self.id, self.kind, at, Stands::of(home, self.overfull))
    }

    /// The line where it stands.
    fn stands(&self) -> Text {
        self.text(self.at, self.given && self.at == self.own)
    }
}

/// Whether a text stands at its author's place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stands {
    /// Elsewhere.
    Away,
    /// There.
    Home,
    /// There, and prints more than the place was made for.
    Overfull,
}

impl Stands {
    fn of(home: bool, overfull: bool) -> Stands {
        match (home, overfull) {
            (false, _) => Stands::Away,
            (true, false) => Stands::Home,
            (true, true) => Stands::Overfull,
        }
    }

    fn home(self) -> bool {
        self != Stands::Away
    }
}

/// Lines of one part that stand one under the other: they move as one.
struct Block {
    part: PartId,
    lines: Vec<Line>,
    /// Who gives way: 0 stands as it stood, 1 has other words or lines, 2 belongs to a symbol the edit moved.
    rights: u8,
    /// How far its part moved.
    moved: Pt,
    stepped: bool,
    /// The edit covered it and no place is clear: the text placer chooses for it, beside every text that is held.
    loose: bool,
}

impl Block {
    fn owner(&self) -> Owner {
        Owner::Part(self.part)
    }

    fn bounds(&self) -> Rect {
        (self.lines.iter().map(|l| l.at))
            .reduce(Rect::union)
            .unwrap_or_default()
    }

    /// Whether every line stands at its symbol's own place.
    fn at_home(&self) -> bool {
        self.lines.iter().all(|l| l.at == l.own)
    }

    fn holds(&self, id: LabelId) -> bool {
        self.lines.iter().any(|l| l.id == id)
    }
}

/// A text among others: its label, its kind, its box, and whether it stands at its author's place.
type Text = (LabelId, LabelKind, Rect, Stands);

/// Whether text `a` is not clear of text `b`, as the placer asks it (`labels_clear`): [`LABEL_CLEAR`] apart; at its
/// author's place it only must not lie on a text of its own part, and not even that where both stand as their author
/// laid them out.
fn touch(a: Text, b: Text) -> bool {
    let own = a.0.owner == b.0.owner;
    let full = |t: Text| t.3 == Stands::Overfull;
    if own && a.3.home() && b.3.home() && authors_layout((a.1, a.2, full(a)), (b.1, b.2, full(b))) {
        return false;
    }
    if own && a.3.home() {
        geom::texts_meet(a.2, b.2)
    } else {
        b.2.overlaps(a.2.grown(LABEL_CLEAR))
    }
}

/// How the ground is asked about a text of `kind` ([`Ground::clear`]).
fn mode(kind: LabelKind, home: bool) -> (bool, bool) {
    (!(home && matches!(kind, LabelKind::PinNumber(_))), home)
}

/// What a line of `owner` at `r` is not clear of on the page of `ground` ([`Ground::things`]), but whether it reads as
/// another symbol's.
fn things<'a>(
    ground: &'a Ground<'_>,
    owner: Owner,
    r: Rect,
    mode: (bool, bool),
) -> impl Iterator<Item = Thing> + 'a {
    (ground.things(owner, r, mode)).filter(|t| !matches!(t, Thing::ReadsAs(_)))
}

/// What the hold reads of both pages.
struct Pages<'a> {
    was: Ground<'a>,
    now: Ground<'a>,
    /// The fixed texts a hand set down in this edit, as they stood before: labels by ID, set texts by owner and box.
    dragged: BTreeSet<LabelId>,
    redrawn: BTreeSet<(Uuid, Rect)>,
}

impl Pages<'_> {
    /// Whether something of the page after lies on `block` where it stands that did not lie on it before (rule 5): on
    /// one of its lines, or another symbol so near that the block reads as that one's.
    fn covered(&self, block: &Block) -> bool {
        let reads = |g: &Ground<'_>, boxes: &mut dyn Iterator<Item = Rect>| {
            boxes
                .reduce(Rect::union)
                .map_or_else(Vec::new, |r| g.reads_as(block.owner(), r))
        };
        let was = reads(&self.was, &mut block.lines.iter().filter_map(|l| l.was));
        let now = reads(&self.now, &mut block.lines.iter().map(|l| l.at));
        now.iter().any(|t| !was.contains(t)) || block.lines.iter().any(|l| self.on_line(block, l))
    }

    /// Whether something of the page after lies on `line` at its place that did not lie on it before.
    /// Where the text did not move, a wire is the same one where it runs along an old line (a wire a node splits is two
    /// wires on its old line; a wire drawn over the text another way is set on it anew); else by its ID.
    fn on_line(&self, block: &Block, line: &Line) -> bool {
        let home = line.given && line.at == line.own;
        let m = mode(line.kind, home);
        let mut now = things(&self.now, block.owner(), line.at, m).peekable();
        if now.peek().is_none() {
            return false;
        }
        let stood = line.was.unwrap_or(line.at);
        let was: Vec<Thing> = match line.was {
            Some(r) => things(&self.was, block.owner(), r, m).collect(),
            None => Vec::new(),
        };
        let fixed = |g: &Ground<'_>, i: usize| g.fixed[i].1;
        let mut of_owner: BTreeMap<Uuid, usize> = BTreeMap::new();
        now.any(|t| match t {
            Thing::Wire(i) => {
                let (w, s, _) = self.now.segs[i];
                let old = || {
                    was.iter().filter_map(|b| match b {
                        Thing::Wire(j) => Some(self.was.segs[*j]),
                        _ => None,
                    })
                };
                match geom::stretch_inside(s, line.at.grown(LABEL_CLEAR)) {
                    Some((a, b)) if stood == line.at => {
                        let mid = Pt {
                            x: (a.x + b.x) / 2,
                            y: (a.y + b.y) / 2,
                        };
                        ![a, mid, b].iter().all(|p| old().any(|o| geom::on(*p, o.1)))
                    }
                    _ => !old().any(|o| o.0 == w),
                }
            }
            Thing::Fixed(i) => {
                let owner = fixed(&self.now, i);
                let n = of_owner.entry(owner).or_default();
                *n += 1;
                let before = (was.iter())
                    .filter(|b| matches!(b, Thing::Fixed(j) if fixed(&self.was, *j) == owner))
                    .count();
                *n > before
            }
            t => !was.contains(&t),
        })
    }

    /// Whether `block` is clear of the page after and of `texts` at its symbol's own place.
    fn home_clear(&self, block: &Block, texts: &[Text]) -> bool {
        let union = (block.lines.iter().map(|l| l.own)).reduce(Rect::union);
        union.is_some_and(|r| self.now.reads_as(block.owner(), r).is_empty())
            && (block.lines.iter()).all(|l| self.line_clear(block.owner(), l, l.own, texts))
    }

    /// Whether `line` at `at` is clear of the page after and of `texts`; whether it reads as another symbol's is its
    /// block's to say.
    fn line_clear(&self, owner: Owner, line: &Line, at: Rect, texts: &[Text]) -> bool {
        let home = line.given && at == line.own;
        things(&self.now, owner, at, mode(line.kind, home))
            .next()
            .is_none()
            && !texts.iter().any(|t| touch(line.text(at, home), *t))
    }

    /// Whether the edit took away something that stood at the own place of a line of `block` on the page before (rule
    /// 6). What the person dragged away does not count, nor a text the program itself moved in this edit.
    fn left(&self, block: &Block, stood: &[Text], stays: &dyn Fn(LabelId) -> bool) -> bool {
        let union = block.lines.iter().filter_map(|l| l.own_was).reduce(Rect::union);
        if union.is_some_and(|r| !self.was.reads_as(block.owner(), r).is_empty()) {
            return true;
        }
        block.lines.iter().any(|line| {
            let Some(own) = line.own_was else { return false };
            let ground =
                things(&self.was, block.owner(), own, mode(line.kind, line.given)).any(|t| match t {
                    Thing::Fixed(i) => {
                        let (r, owner) = self.was.fixed[i];
                        !self.redrawn.contains(&(owner, r))
                    }
                    _ => true,
                });
            ground
                || stood.iter().any(|t| {
                    !block.holds(t.0)
                        && !self.dragged.contains(&t.0)
                        && !stays(t.0)
                        && touch(line.text(own, line.given), *t)
                })
        })
    }
}

/// Where the texts of `after`, the page an edit makes of the page `stood`, stand (docs/design/06a-texts-window.md
/// §5.5). Every text of a symbol that stood on the page before is held (a wire's number, a strip's designation and a
/// cable mark's texts are placed as ever, and so are the texts placed anew):
///
/// 1. It stands where it stood to its symbol, its box fitted to its present words with its block (rule 3); a line that
///    joins a block takes its place in the block's order.
/// 2. Where the edit set something on it, its block goes to its first clear place, never onto another text; with none
///    the text placer chooses for it, every held text where it is (rule 5). The blocks of the symbols the edit left
///    alone stand before those it moved.
/// 3. Where the edit took away what kept it from its symbol's own place, it goes back there (rule 6).
///
/// Then the text placer is asked, and each block it would set elsewhere is kept, until it would set none elsewhere (rule
/// 2). The same pages in any order of their lists give the same answer.
pub fn hold(after: &DraftPage, stood: &Stood) -> Held {
    let before = &stood.before.page;
    let mut page = after.clone();
    page.stood = None;
    let labels_was: BTreeMap<LabelId, usize> =
        before.labels.iter().enumerate().map(|(i, l)| (l.id, i)).collect();
    let settled: BTreeMap<LabelId, Settled> = stood.before.settled.iter().map(|s| (s.id, *s)).collect();
    // The symbols on both pages, but those whose texts are placed anew and those beyond the layout's reach.
    let was_at: BTreeMap<PartId, Pt> = before.parts.iter().map(|p| (p.id, p.at)).collect();
    let steps: BTreeMap<PartId, Pt> = (page.parts.iter())
        .filter(|p| !stood.anew.contains(&p.id))
        .filter(|p| !before.beyond.contains(&p.id.0) && !page.beyond.contains(&p.id.0))
        .filter_map(|p| Some((p.id, p.at.minus(*was_at.get(&p.id)?))))
        .collect();
    let holdable = |owner: Owner, kind: LabelKind| match owner {
        Owner::Part(p) if kind != LabelKind::StripTag => steps.contains_key(&p).then_some(p),
        _ => None,
    };
    // A kept place of a text that did not stand here before is no place it stood at.
    for l in &mut page.labels {
        if holdable(l.owner, l.kind).is_none() || !settled.contains_key(&l.id) {
            l.kept = None;
        }
    }
    let page = page;
    let was = Ground::of(before);
    let now = Ground::of(&page);
    let own_was: BTreeMap<LabelId, Rect> = {
        let mut u = units(&was, false);
        stacked_marks(&was, &mut u);
        own_places(&was, &u).into_iter().collect()
    };
    let mut free = units(&now, false);
    stacked_marks(&now, &mut free);
    stagger(&mut free);
    let own: BTreeMap<LabelId, Rect> = own_places(&now, &free).into_iter().collect();
    let given: BTreeSet<LabelId> = (free.iter())
        .filter(|u| !u.given.is_empty())
        .flat_map(|u| u.members.iter().map(|(i, _)| page.labels[*i].id))
        .collect();
    // What a hand moved: a text of a symbol that is a fixed text now, or a set text of it set down elsewhere.
    let boxes = |p: &DraftPage| -> BTreeSet<(Uuid, Rect)> {
        p.fixed_texts.iter().map(|t| (t.owner, t.rect)).collect()
    };
    let (fixed_was, fixed_now) = (boxes(before), boxes(&page));
    let set_down: BTreeSet<Uuid> = fixed_now.difference(&fixed_was).map(|t| t.0).collect();
    let by_hand = |owner: Uuid| {
        set_down.contains(&owner) && steps.get(&PartId(owner)).is_some_and(|d| *d == Pt::default())
    };
    let labels_now: BTreeMap<LabelId, usize> =
        page.labels.iter().enumerate().map(|(i, l)| (l.id, i)).collect();
    let pages = Pages {
        dragged: (settled.keys())
            .filter(|id| !labels_now.contains_key(id) && by_hand(id.owner))
            .copied()
            .collect(),
        redrawn: (fixed_was.difference(&fixed_now))
            .filter(|t| by_hand(t.0))
            .copied()
            .collect(),
        was,
        now,
    };
    let texts_was: Vec<Text> = (before.labels.iter())
        .filter(|l| matches!(l.owner, Owner::Part(_)) && l.kind != LabelKind::StripTag)
        .filter_map(|l| {
            let r = settled.get(&l.id)?.rect;
            let home = given.contains(&l.id) && own_was.get(&l.id) == Some(&r);
            Some((l.id, l.kind, r, Stands::of(home, l.overfull)))
        })
        .collect();

    // The blocks as they stood, each line at its part's new place.
    let mut of: BTreeMap<PartId, Vec<(LabelId, LabelKind, Rect)>> = BTreeMap::new();
    for l in &before.labels {
        if let (Some(p), Some(s)) = (holdable(l.owner, l.kind), settled.get(&l.id)) {
            of.entry(p).or_default().push((l.id, l.kind, s.rect));
        }
    }
    let mut held: Vec<Block> = Vec::new();
    for (part, mut lines) in of {
        lines.sort_by_key(|l| l.0);
        let step = steps[&part];
        let boxes: Vec<(LabelKind, Rect)> = lines.iter().map(|l| (l.1, l.2)).collect();
        for block in blocks(&boxes) {
            let stood: Vec<(LabelId, Rect)> = block.iter().map(|&k| (lines[k].0, lines[k].2)).collect();
            if let Some(b) = stands(
                &pages,
                &page,
                (part, step),
                &stood,
                (&labels_now, &own, &own_was, &given),
            ) {
                held.push(b);
            }
        }
    }
    let priority = |b: &Block| {
        let at = pages.now.parts[&b.part].at;
        let first = b.lines.iter().map(|l| (l.kind.priority(), l.id)).min();
        (b.rights, first.map(|f| f.0), at.y, at.x, first.map(|f| f.1))
    };
    held.sort_by_key(priority);
    join(&pages, &page, &free, &mut held, (&labels_was, &own, &given));
    held.sort_by_key(priority);

    // Rule 5: what the edit covers steps aside, those the edit left alone first.
    let texts = |held: &[Block], but: usize| -> Vec<Text> {
        (held.iter().enumerate())
            .filter(|(k, b)| *k != but && !b.loose)
            .flat_map(|(_, b)| b.lines.iter().map(Line::stands))
            .collect()
    };
    for k in 0..held.len() {
        let block = &held[k];
        let covered = pages.covered(block) || (block.rights > 0 && on_a_text(&held, k, &texts_was));
        if !covered {
            continue;
        }
        let to = first_clear(&pages, &free, &held, k, &texts(&held, k));
        let block = &mut held[k];
        let Some(to) = to else {
            block.loose = true;
            continue;
        };
        for (l, r) in block.lines.iter_mut().zip(to) {
            l.at = r;
        }
        block.stepped = true;
    }
    // Rule 6: what the edit freed goes back.
    let stays: BTreeSet<LabelId> = (held.iter())
        .filter(|b| b.moved == Pt::default())
        .flat_map(|b| b.lines.iter().map(|l| l.id))
        .collect();
    let mut keep: BTreeMap<LabelId, Option<Rect>> = page.labels.iter().map(|l| (l.id, l.kept)).collect();
    for k in 0..held.len() {
        let block = &held[k];
        if block.stepped
            || block.loose
            || block.at_home()
            || !pages.left(block, &texts_was, &|id| stays.contains(&id))
        {
            continue;
        }
        if pages.home_clear(block, &texts(&held, k)) {
            for l in &mut held[k].lines {
                l.at = l.own;
                keep.insert(l.id, None);
            }
        }
    }

    if held.iter().any(|b| b.loose) {
        choose(&page, &mut held);
    }

    // Rule 2: what the text placer would set elsewhere is kept, with its block.
    let parts: BTreeMap<PartId, Pt> = page.parts.iter().map(|p| (p.id, p.at)).collect();
    let store = |keep: &mut BTreeMap<LabelId, Option<Rect>>, b: &Block| {
        let at = parts[&b.part];
        let mut any = false;
        for l in &b.lines {
            let r = Some(l.at.moved(Pt::default().minus(at)));
            any |= keep.insert(l.id, r) != Some(r);
        }
        any
    };
    for b in held.iter().filter(|b| b.stepped) {
        if b.at_home() {
            keep.extend(b.lines.iter().map(|l| (l.id, None)));
        } else {
            store(&mut keep, b);
        }
    }
    let mut out = page.clone();
    let mut tried = BTreeSet::new();
    let mut placed = loop {
        for l in &mut out.labels {
            l.kept = keep.get(&l.id).copied().flatten();
        }
        let placed = settle(&out);
        let at: BTreeMap<LabelId, Rect> = placed.iter().map(|s| (s.id, s.rect)).collect();
        let off = |b: &Block| b.lines.iter().any(|l| at.get(&l.id) != Some(&l.at));
        let mut any = false;
        for b in held.iter().filter(|b| off(b)) {
            // (Where its own box is stored already, a neighbour's of its part is what moves it.)
            if store(&mut keep, b) {
                any = true;
            } else {
                for x in held.iter().filter(|x| x.part == b.part) {
                    any |= store(&mut keep, x);
                }
            }
        }
        if any {
            continue;
        }
        let Some((k, to)) = make_room(&pages, &free, &held, (&settled, &at), &mut tried) else {
            break placed;
        };
        let block = &mut held[k];
        for (l, r) in block.lines.iter_mut().zip(to) {
            l.at = r;
        }
        block.stepped = true;
        store(&mut keep, block);
    };
    // A text that did not move counts as it did before.
    for s in &mut placed {
        let line = held
            .iter()
            .find_map(|b| b.lines.iter().find(|l| l.id == s.id).map(|l| (b, l)));
        if let (Some((b, l)), Some(before)) = (line, settled.get(&s.id))
            && l.was.is_some_and(|r| r.moved(b.moved) == s.rect)
        {
            s.rank = before.rank;
        }
    }
    let kept = (after.labels.iter())
        .filter_map(|l| {
            let k = keep.get(&l.id).copied().flatten();
            (k != l.kept).then_some((l.id, k))
        })
        .collect::<BTreeMap<_, _>>();
    Held {
        settled: placed,
        kept: kept.into_iter().collect(),
        stepped: held.iter().filter(|b| b.stepped).map(|b| b.part).collect(),
    }
}

/// Where the text placer sets the blocks no place is clear for (rule 5), on `page` with the texts of `held` alone: those
/// that are held stand where they stand, and what the edit set down has its texts placed after them (rule 2). The place a
/// block stands at is a choice too: it stays where its lines lie on fewer texts than they would there (a block's box
/// takes in the empty room beside its short lines, so its list does not say so).
fn choose(page: &DraftPage, held: &mut [Block]) {
    let of = |id: LabelId| {
        held.iter()
            .find_map(|b| Some((b, b.lines.iter().find(|l| l.id == id)?)))
    };
    let at: BTreeMap<PartId, Pt> = page.parts.iter().map(|p| (p.id, p.at)).collect();
    let mut alone = page.clone();
    alone.labels.retain_mut(|label| {
        let Some((b, l)) = of(label.id) else { return false };
        label.kept = (!b.loose).then(|| l.at.moved(Pt::default().minus(at[&b.part])));
        true
    });
    let chosen: BTreeMap<LabelId, Rect> = settle(&alone).iter().map(|s| (s.id, s.rect)).collect();
    let on = |b: &Block, at: &dyn Fn(&Line) -> Rect| -> usize {
        let texts = (chosen.iter().filter(|(id, _)| !b.holds(**id)).map(|(_, r)| *r))
            .chain(page.fixed_texts.iter().map(|t| t.rect))
            .collect::<Vec<_>>();
        let met = |r: Rect| texts.iter().filter(|t| geom::texts_meet(**t, r)).count();
        b.lines.iter().map(|l| met(at(l))).sum()
    };
    let to = |l: &Line| chosen.get(&l.id).copied().unwrap_or(l.at);
    for b in held.iter_mut().filter(|b| b.loose) {
        if on(b, &|l| l.at) < on(b, &to) {
            continue;
        }
        for l in &mut b.lines {
            b.stepped |= to(l) != l.at;
            l.at = to(l);
        }
    }
}

/// Rule 5 for the texts that stay derived: a cable's tag or a strip's designation that the edit leaves without a clear
/// place is set on the one block in its way, where that has a clear place to step aside to and both come clear. That
/// block, and each line's box there; every such text is tried once (`tried`). `settled` and `at` are the places of the
/// texts before the edit and now.
fn make_room(
    pages: &Pages<'_>,
    free: &[Unit],
    held: &[Block],
    (settled, at): (&BTreeMap<LabelId, Settled>, &BTreeMap<LabelId, Rect>),
    tried: &mut BTreeSet<LabelId>,
) -> Option<(usize, Vec<Rect>)> {
    // The texts of a page but wires' numbers, which are placed after these and make way.
    let texts = |ground: &Ground<'_>, at: &dyn Fn(LabelId) -> Option<Rect>| -> Vec<Text> {
        (ground.page.labels.iter())
            .filter(|l| !matches!(l.owner, Owner::Wire(_)))
            .filter_map(|l| Some((l.id, l.kind, at(l.id)?, Stands::Away)))
            .collect()
    };
    let now = texts(&pages.now, &|id| at.get(&id).copied());
    let was = texts(&pages.was, &|id| settled.get(&id).map(|s| s.rect));
    for unit in free {
        let ids: BTreeSet<LabelId> = (unit.members.iter())
            .map(|(i, _)| pages.now.page.labels[*i].id)
            .collect();
        let derived = matches!(unit.owner, Owner::Mark(_)) || unit.kind == LabelKind::StripTag;
        let Some(&id) = ids.first().filter(|id| derived && !tried.contains(id)) else {
            continue;
        };
        let bounds =
            |texts: &[Text]| (texts.iter().filter(|t| ids.contains(&t.0)).map(|t| t.2)).reduce(Rect::union);
        let clear = |ground: &Ground<'_>, texts: &[Text], r: Rect, home: bool| {
            let me = (id, unit.kind, r, Stands::of(home, false));
            ground.clear(unit.owner, r, mode(unit.kind, home))
                && !texts.iter().any(|t| !ids.contains(&t.0) && touch(me, *t))
        };
        let home = |r: Rect| unit.given.first() == Some(&r);
        let Some(stands) = bounds(&now) else { continue };
        // What lay on it before the edit is no cause.
        let stood = bounds(&was) == Some(stands) && !clear(&pages.was, &was, stands, home(stands));
        if stood || clear(&pages.now, &now, stands, home(stands)) {
            continue;
        }
        tried.insert(id);
        for (r, _) in places_of(&pages.now, unit, (&[], None), &[]) {
            let me = (id, unit.kind, r, Stands::of(home(r), false));
            let on = |b: &Block| b.lines.iter().any(|l| touch(me, l.text(l.at, false)));
            let Some(k) = held.iter().position(on) else {
                continue;
            };
            let mut others: Vec<Text> = (now.iter().filter(|t| !held[k].holds(t.0) && !ids.contains(&t.0)))
                .copied()
                .collect();
            if !clear(&pages.now, &others, r, home(r)) {
                continue;
            }
            others.push(me);
            if let Some(to) = first_clear(pages, free, held, k, &others) {
                return Some((k, to));
            }
        }
    }
    None
}

/// What is known of the labels: their places in the page after's list, their symbols' own places after and before, and
/// which have a place of their author's.
type Known<'s> = (
    &'s BTreeMap<LabelId, usize>,
    &'s BTreeMap<LabelId, Rect>,
    &'s BTreeMap<LabelId, Rect>,
    &'s BTreeSet<LabelId>,
);

/// The block that `stood` (its lines, top to bottom) becomes on the page after: the lines still printed, at the places
/// rule 3 gives their present words. Where it stood at its symbol's own place its symbol says how it grows, as long as
/// that is clear of what it was clear of; else the block keeps its edges ([`refit`]) and closes up where a line went,
/// but not where a hand took one out (rule 7).
fn stands(
    pages: &Pages<'_>,
    page: &DraftPage,
    (part, step): (PartId, Pt),
    stood: &[(LabelId, Rect)],
    (labels_now, own, own_was, given): Known<'_>,
) -> Option<Block> {
    let mut lines: Vec<Line> = Vec::new();
    let mut boxes: Vec<(Rect, (Tick, Tick), crate::model::TextAlign)> = Vec::new();
    let (mut gone, mut by_hand, mut resized) = (false, false, false);
    // Whether a line went between a line and the one before it.
    let mut gaps: Vec<bool> = Vec::new();
    let mut gap = false;
    for &(id, r) in stood {
        let (Some(&i), Some(&home)) = (labels_now.get(&id), own.get(&id)) else {
            gone = true;
            if pages.dragged.contains(&id) {
                by_hand = true;
            } else {
                gap = true;
            }
            continue;
        };
        let l = &page.labels[i];
        resized |= l.size != r.size();
        boxes.push((r.moved(step), l.size, l.align));
        gaps.push(std::mem::take(&mut gap) && !lines.is_empty());
        lines.push(Line {
            id,
            kind: l.kind,
            overfull: l.overfull,
            was: Some(r),
            at: r.moved(step),
            own: home,
            own_was: own_was.get(&id).copied(),
            given: given.contains(&id),
        });
    }
    if lines.is_empty() {
        return None;
    }
    let mut block = Block {
        part,
        rights: if step != Pt::default() {
            2
        } else {
            u8::from(gone || resized)
        },
        moved: step,
        stepped: false,
        loose: false,
        lines,
    };
    if !gone && !resized {
        return Some(block);
    }
    let was_home = block.lines.iter().all(|l| l.was == l.own_was);
    if was_home && !by_hand {
        for l in &mut block.lines {
            l.at = l.own;
        }
        if !pages.covered(&block) {
            return Some(block);
        }
    }
    // The lines after one that went close up to their author's distance.
    let body = pages.now.parts.get(&part)?.bounds();
    let over = boxes.iter().map(|b| b.0.y1).max() <= Some(body.y0);
    for k in 1..boxes.len() {
        if !gaps[k] {
            continue;
        }
        let (p, s) = (boxes[k - 1].0, boxes[k].0);
        let authors = block.lines[k].own.y0 - block.lines[k - 1].own.y0;
        let closed = (s.y0 - p.y0).min(authors.max(p.h() + LABEL_CLEAR));
        let d = s.y0 - p.y0 - closed;
        let (range, d) = if over { (0..k, d) } else { (k..boxes.len(), -d) };
        for b in &mut boxes[range] {
            b.0 = b.0.moved(Pt::new(0, d));
        }
    }
    for (l, r) in block.lines.iter_mut().zip(refit(body, &boxes)) {
        l.at = r;
    }
    Some(block)
}

/// Rule 3's new lines: a label that joins the texts of a held symbol takes its place in the order of its author's
/// block. That is its author's distance from the line before it (from the line after it, for a first line), where that
/// is clear; else right under that line, with the lines after it a line further (over the body the lines before it go
/// up), where that is clear; else the lines stay and the text placer finds it a place of its own.
fn join(
    pages: &Pages<'_>,
    page: &DraftPage,
    free: &[Unit],
    held: &mut [Block],
    (labels_was, own, given): (
        &BTreeMap<LabelId, usize>,
        &BTreeMap<LabelId, Rect>,
        &BTreeSet<LabelId>,
    ),
) {
    for unit in free.iter().filter(|u| u.members.len() > 1) {
        let mut members: Vec<usize> = unit.members.iter().map(|(i, _)| *i).collect();
        members.sort_by_key(|&i| (own.get(&page.labels[i].id).map(|r| r.y0), page.labels[i].id));
        for (n, &i) in members.iter().enumerate() {
            let l = &page.labels[i];
            if labels_was.contains_key(&l.id) || held.iter().any(|b| b.holds(l.id)) {
                continue;
            }
            // The block its neighbours in the author's order stand in, and the nearest of them.
            let near = (members[..n].iter().rev())
                .map(|m| (m, true))
                .chain(members[n + 1..].iter().map(|m| (m, false)))
                .find_map(|(&m, before)| {
                    let id = page.labels[m].id;
                    let b = held.iter().position(|b| b.holds(id))?;
                    Some((b, held[b].lines.iter().position(|x| x.id == id)?, before))
                });
            let (Some((b, k, before)), Some(&home)) = (near, own.get(&l.id)) else {
                continue;
            };
            let others: Vec<Text> = (held.iter().enumerate())
                .filter(|(j, _)| *j != b)
                .flat_map(|(_, x)| x.lines.iter().map(Line::stands))
                .collect();
            let block = &mut held[b];
            let beside = &block.lines[k];
            let mut line = Line {
                id: l.id,
                kind: l.kind,
                overfull: l.overfull,
                was: None,
                at: home.moved(beside.at.top_left().minus(beside.own.top_left())),
                own: home,
                own_was: None,
                given: given.contains(&l.id),
            };
            let place = if before { k + 1 } else { k };
            let free_here = pages.line_clear(block.owner(), &line, line.at, &others)
                && block.lines.iter().all(|x| {
                    let as_drawn = x.at.top_left().minus(x.own.top_left())
                        == line.at.top_left().minus(line.own.top_left())
                        && geom::stacked(x.at, line.at);
                    as_drawn || !geom::texts_meet(x.at, line.at)
                });
            if free_here {
                block.lines.insert(place, line);
                block.rights = block.rights.max(1);
                continue;
            }
            // A line further.
            let body = pages.now.parts[&block.part].bounds();
            let over = block.bounds().y1 <= body.y0;
            let (w, h) = l.size;
            let mut to: Vec<Rect> = block.lines.iter().map(|x| x.at).collect();
            let new = if over {
                // Its bottom stands where the line it is set over ends, else at the block's bottom.
                let y1 = to
                    .get(place)
                    .map_or(block.bounds().y1, |next| next.y0 - LABEL_CLEAR);
                let mut limit = y1 - h;
                for r in to[..place].iter_mut().rev() {
                    let y = r.y0.min(limit - LABEL_CLEAR - r.h());
                    *r = Rect::sized(Pt::new(r.x0, y), r.size());
                    limit = y;
                }
                bx(line.at.x0, y1 - h, (w, h))
            } else {
                let y = (place.checked_sub(1).and_then(|p| to.get(p)))
                    .map_or(block.bounds().y0, |p| p.y1 + LABEL_CLEAR);
                let mut limit = y + h;
                for r in &mut to[place..] {
                    let y = r.y0.max(limit + LABEL_CLEAR);
                    *r = Rect::sized(Pt::new(r.x0, y), r.size());
                    limit = y + r.h();
                }
                bx(line.at.x0, y, (w, h))
            };
            line.at = new;
            let clear = pages.line_clear(block.owner(), &line, new, &others)
                && (block.lines.iter().zip(&to))
                    .all(|(x, r)| *r == x.at || pages.line_clear(Owner::Part(block.part), x, *r, &others));
            if clear {
                for (x, r) in block.lines.iter_mut().zip(to) {
                    x.at = r;
                }
                block.lines.insert(place, line);
                block.rights = block.rights.max(1);
            }
        }
    }
}

/// Whether block `k`, whose words or place the edit changed, now comes on a text that stands before it by rights and
/// that it stood clear of (`stood`: the texts of the page before).
fn on_a_text(held: &[Block], k: usize, stood: &[Text]) -> bool {
    let block = &held[k];
    (block.lines.iter()).any(|l| {
        let me = l.stands();
        held[..k].iter().flat_map(|b| &b.lines).any(|o| {
            let on = touch(me, o.stands());
            let find = |id: LabelId| stood.iter().find(|t| t.0 == id);
            on && !find(l.id)
                .zip(find(o.id))
                .is_some_and(|(a, b)| touch((a.0, a.1, a.2, me.3), *b))
        })
    })
}

/// The first clear place of block `k`'s list, its symbol's own place first, every other text where it stands: each
/// line's box there.
fn first_clear(
    pages: &Pages<'_>,
    free: &[Unit],
    held: &[Block],
    k: usize,
    others: &[Text],
) -> Option<Vec<Rect>> {
    let block = &held[k];
    if pages.home_clear(block, others) {
        return Some(block.lines.iter().map(|l| l.own).collect());
    }
    let page = pages.now.page;
    let index = |id: LabelId| page.labels.iter().position(|l| l.id == id);
    let members: Vec<usize> = block.lines.iter().filter_map(|l| index(l.id)).collect();
    // The block as its author laid it out; one the edits before put together moves as it stands.
    let authors = (free.iter())
        .find(|u| u.members.len() == members.len() && u.members.iter().all(|(i, _)| members.contains(i)));
    let union = block.bounds();
    let lead = (block.lines.iter()).min_by_key(|l| (l.kind.priority(), l.at.y0, l.id))?;
    let made;
    let unit = match authors {
        Some(u) => u,
        None => {
            made = Unit {
                members: (members.iter().zip(&block.lines))
                    .map(|(&i, l)| (i, l.at.top_left().minus(union.top_left())))
                    .collect(),
                size: union.size(),
                kind: lead.kind,
                owner: block.owner(),
                given: Vec::new(),
                along: false,
                stagger: false,
                kept: None,
                overfull: block.lines.iter().any(|l| l.overfull),
            };
            &made
        }
    };
    let of_part = |t: &&Text| t.0.owner == block.part.0;
    let name = (unit.kind == LabelKind::MarkXref)
        .then(|| (others.iter().filter(of_part)).find(|t| t.1 == LabelKind::MarkName))
        .flatten()
        .map(|t| t.2);
    let beside: Vec<Rect> = others.iter().filter(of_part).map(|t| t.2).collect();
    let lead = page.labels.get(unit.members.first()?.0)?;
    places_of(&pages.now, unit, (&[], name), &beside)
        .into_iter()
        .map(|(r, _)| r)
        .find(|&r| {
            pages.now.clear(block.owner(), r, (true, false))
                && !others
                    .iter()
                    .any(|t| touch((lead.id, unit.kind, r, Stands::Away), *t))
        })
        .and_then(|r| {
            (block.lines.iter())
                .map(|l| {
                    let (i, offset) = unit.members.iter().find(|(i, _)| page.labels[*i].id == l.id)?;
                    let size = page.labels[*i].size;
                    Some(if unit.members.len() == 1 {
                        r
                    } else {
                        Rect::sized(r.top_left().plus(*offset), size)
                    })
                })
                .collect()
        })
}
