// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Draw ▸ Bond (`bond.draw`): the host action that declares a bond with `bond.create`
//! (doc 03 §9.6, doc 08 §3.7) on the page shown, previewed on a card and committed by Apply in one
//! undo step.
//!
//! **What it bonds.** Either the one selected connection, whose two ends become the bond's ends and which becomes
//! its `via` (the bond cut: the wire no longer merges the two potentials, so 0 V keeps its role and colour and PE
//! stays PE), or the two connection points `a` and `b` named as the page text prints them (`-102G1:−#1`); then the
//! one drawn connection of the page that runs exactly between them is the `via`, and without one nothing is made: a bond
//! is a wire. The kind is
//! `pelv_0v_pe` unless `kind` names another of the command's kinds.
//!
//! **Reads.** The focused page's tables only; no memoised query.
//!
//! **Commit.** The card is the host card of the renumber dialogs (`CardOrigin::Bulk`, reason `reason-bond`): Apply
//! commits the kept preview (`Whole::commit`; headless one command-log line).
//!
//! Beside it, Draw ▸ Potential… (`potential.show`): the potential at the selection's one point, shown in Properties,
//! where its name, type and voltage are typed (doc 08 §14.4), and the card that offers a name.

use ew_api::commands::{CreateBond, EndpointParam};
use ew_api::output::{Id, PageTables, TableEnd, TableRep, Uuid};
use ew_api::symbols::schema::BondKind;
use serde_json::{Map, Value, json};

use super::State;
use crate::key;
use crate::shell::navigation::Focus;
use crate::shell::whole::{Area, run_handler};
use crate::shell::{Outcome, failed, string_param};
use crate::strings;
use crate::strings::Key;
use crate::tools::{EntityKind, selection_kinds};
use ew_dl::EntityRef;

/// The bond kinds `bond.create` takes, in the order the Bond submenu lists them; the first is the default.
pub const BOND_KINDS: [&str; 4] = ["pelv_0v_pe", "fe_pe", "equipotential", "shield"];

/// The command parameter of an endpoint of the page tables.
fn end_param(e: TableEnd) -> EndpointParam {
    match e {
        TableEnd::Cp { function, idx } => EndpointParam::Cp {
            function: Id::from_uuid(function),
            idx,
        },
        TableEnd::Junction { id } => EndpointParam::Junction {
            junction: Id::from_uuid(id),
        },
    }
}

/// The one point a potential is defined at on representation `rep`: a terminal's clamp its level is reached at
/// ([`PageTables::levels`]), of the first level where the symbol draws several; of another symbol the one connection
/// point it draws, over every function it shows. `None` for a symbol of more.
fn rep_point(rep: &TableRep, tables: &PageTables) -> Option<TableEnd> {
    let point = match tables.levels(rep).first() {
        Some(level) => level.reached(),
        None => match tables.drawn_by(rep).as_slice() {
            [one] => one,
            _ => return None,
        },
    };
    Some(TableEnd::Cp {
        function: point.function,
        idx: point.idx,
    })
}

/// The connection point of the page that the page text prints as `label` (quotes optional).
fn cp_by_label(t: &PageTables, label: &str) -> Result<TableEnd, Outcome> {
    let label = label.trim().trim_matches('"');
    let hits: Vec<TableEnd> = t
        .cps
        .iter()
        .filter(|c| c.label == label)
        .map(|c| TableEnd::Cp {
            function: c.function,
            idx: c.idx,
        })
        .collect();
    match hits.as_slice() {
        [one] => Ok(*one),
        [] => Err(failed(key!("error-bond-end"), &[label])),
        _ => Err(failed(key!("error-bond-end-ambiguous"), &[label])),
    }
}

impl Area<State> {
    /// `bond.draw` (Draw ▸ Bond): previews `bond.create` on the selected connection or on the CPs `a` and `b`, with
    /// `kind` (default `pelv_0v_pe`), and shows its card.
    pub(crate) fn act_bond_draw(&mut self, p: &Map<String, Value>) -> Outcome {
        let word = match string_param(p, "kind") {
            Err(e) => return e,
            Ok(None) => BOND_KINDS[0],
            Ok(Some(k)) => match BOND_KINDS.iter().find(|x| **x == k) {
                Some(k) => k,
                None => return failed(key!("error-bad-param"), &["kind"]),
            },
        };
        let Ok(kind) = serde_json::from_value::<BondKind>(Value::String(word.to_owned())) else {
            return failed(key!("error-bad-param"), &["kind"]);
        };
        let (a, b) = match (string_param(p, "a"), string_param(p, "b")) {
            (Err(e), _) | (_, Err(e)) => return e,
            (Ok(a), Ok(b)) => (a.map(str::to_owned), b.map(str::to_owned)),
        };
        let Some(tables) = self.canvas().map(|c| std::sync::Arc::clone(&c.page().tables)) else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let (end_a, end_b, via) = match (a, b) {
            (Some(a), Some(b)) => {
                let end_a = or_return!(cp_by_label(&tables, &a));
                let end_b = or_return!(cp_by_label(&tables, &b));
                if end_a == end_b {
                    return failed(key!("error-bond-same-end"), &[&a]);
                }
                let between: Vec<_> = tables
                    .connections
                    .iter()
                    .filter(|c| (c.a == end_a && c.b == end_b) || (c.a == end_b && c.b == end_a))
                    .map(|c| c.id)
                    .collect();
                let [via] = between.as_slice() else {
                    return failed(key!("error-bond-no-wire"), &[&a, &b]);
                };
                (end_a, end_b, *via)
            }
            (None, None) => {
                let kinds = selection_kinds(&self.tools.selection, &tables);
                let [(e, EntityKind::Connection)] = kinds.as_slice() else {
                    return Outcome::refused(key!("reason-bond-selection"));
                };
                let Some(c) = tables.connections.iter().find(|c| c.id == e.0) else {
                    return Outcome::refused(key!("reason-bond-selection"));
                };
                (c.a, c.b, c.id)
            }
            (Some(_), None) => return failed(key!("error-missing-param"), &["b"]),
            (None, Some(_)) => return failed(key!("error-missing-param"), &["a"]),
        };
        let command = CreateBond {
            a: end_param(end_a),
            b: end_param(end_b),
            kind,
            via: Id::from_uuid(via),
        };
        self.preview_host_card(&command, key!("reason-bond"))
    }

    /// The point of the selection a potential is defined at: a selected junction; a selected wire's
    /// `from` end (a connection point or a junction, on the wire's potential as its other end is); the wired clamp of the
    /// level a terminal's symbol draws, or the one connection point of a symbol that has one. Anything else, a fluid port
    /// among them, is refused in words.
    pub(crate) fn potential_point(&self) -> Result<TableEnd, Key<'static>> {
        let reason = key!("reason-potential-point");
        let Some(c) = self.canvas() else {
            return Err(reason);
        };
        let tables = &c.page().tables;
        let kinds = selection_kinds(&self.tools.selection, tables);
        let [(e, kind)] = kinds.as_slice() else {
            return Err(reason);
        };
        let point = match kind {
            EntityKind::Junction => Ok(TableEnd::Junction { id: e.0 }),
            EntityKind::Connection => tables
                .connections
                .iter()
                .find(|c| c.id == e.0)
                .map(|c| c.a)
                .ok_or(reason),
            EntityKind::Rep => {
                let rep = tables.reps.iter().find(|r| r.id == e.0).ok_or(reason)?;
                rep_point(rep, tables).ok_or(reason)
            }
            _ => Err(reason),
        }?;
        // A potential is electrical: a fluid port has none (Potential… on an air supply).
        let fluid = tables.cps.iter().any(|c| {
            c.fluid
                && point
                    == TableEnd::Cp {
                        function: c.function,
                        idx: c.idx,
                    }
        });
        if fluid {
            return Err(key!("reason-potential-fluid"));
        }
        Ok(point)
    }

    /// `potential.show {at?, potential?}` (Potential… on Draw ▸ Connect and in the menus): picks the potential at the
    /// connection point `at`, named as the page prints it, or of the ID `potential`, else the one picked, else the one at [`Self::potential_point`], and
    /// shows it in Properties, defined or not, with the cursor on its Name (doc 08 §14.4 rule 1).
    pub(crate) fn act_potential_show(&mut self, p: &Map<String, Value>) -> Outcome {
        let named = or_return!(string_param(p, "potential"));
        let named = match named.map(str::parse::<Uuid>) {
            None => self.potential_picked(),
            Some(Ok(id)) => Some(id),
            Some(Err(_)) => return failed(key!("error-bad-param"), &["potential"]),
        };
        let label = or_return!(string_param(p, "at"));
        let end = match label {
            Some(label) => {
                let Some(c) = self.canvas() else {
                    return Outcome::refused(key!("reason-potential-point"));
                };
                Some(or_return!(cp_by_label(&c.page().tables, label)))
            }
            None if named.is_some() => None,
            None => match self.potential_point() {
                Ok(end) => Some(end),
                Err(reason) => return Outcome::refused(reason),
            },
        };
        let picked = match end {
            Some(end) => self.project_session().and_then(|s| s.potential_at_end(end)),
            None => named.filter(|id| self.project_session().is_some_and(|s| s.is_potential(*id))),
        };
        let Some(potential) = picked else {
            return Outcome::refused(key!("reason-potential-point"));
        };
        match end {
            Some(TableEnd::Cp { function, idx }) => {
                self.state_mut().picked_at = Some((potential, function, idx));
            }
            Some(TableEnd::Junction { .. }) => self.state_mut().picked_at = None,
            None => {}
        }
        let change = crate::tools::SelectionChange::Replace(vec![EntityRef(potential)]);
        if self.tools.selection.apply(&change) {
            self.announce_selection();
        }
        self.property_grid.project_mode = None;
        let out = run_handler!(
            self,
            "props.show",
            &Map::from_iter([("on".to_owned(), json!(true))])
        );
        if out != Outcome::Done {
            return out;
        }
        self.sync_properties();
        self.property_grid.row = Some("potential_def/name".to_owned());
        self.focus = Some(Focus::Properties);
        Outcome::Done
    }

    /// The potential that is the selection: the one item of it, where its ID names a potential.
    pub(crate) fn potential_picked(&self) -> Option<Uuid> {
        let [one] = self.tools.selection.items.as_slice() else {
            return None;
        };
        self.project_session()?.is_potential(one.0).then_some(one.0)
    }

    /// The potential reasoned for the one selected wire with the Select tool (`Session::potential_offer`)
    /// and the wire; `None` for any other selection, a wire whose offer was declined, or nothing to offer. Read once
    /// per revision and wire.
    fn offer_for_selection(&self) -> Option<(Uuid, ew_api::output::PotentialOffer)> {
        if self.tools.tool.name() != "select" {
            return None;
        }
        let c = self.canvas()?;
        let kinds = selection_kinds(&self.tools.selection, &c.page().tables);
        let [(e, EntityKind::Connection)] = kinds.as_slice() else {
            return None;
        };
        if self.state().declined_offers.contains(&e.0) {
            return None;
        }
        let key = (self.revision()?, e.0);
        if let Some((k, offer)) = &*self.state().offer_cache.borrow()
            && *k == key
        {
            return offer.clone().map(|o| (e.0, o));
        }
        let offer = self.project.as_ref()?.session.potential_offer(e.0);
        *self.state().offer_cache.borrow_mut() = Some((key, offer.clone()));
        offer.map(|o| (e.0, o))
    }

    /// The reasoned potential the window offers at the selected wire: its title ("Potential 0VDC?") and why,
    /// in words ("-1K1:A2 is the return of a coil fed from 24VDC"); `None` when there is none to offer or the project is
    /// read-only.
    pub fn potential_offer(&self) -> Option<(String, String)> {
        if self.read_only_reason().is_some() {
            return None;
        }
        let (_, o) = self.offer_for_selection()?;
        // A potential named by a type's word without the type: the type is offered ("Type L1?").
        if o.type_only {
            let ptype = strings::choice_text(&o.ptype);
            return Some((
                strings::format(key!("potential-offer-title-type"), &[&ptype]),
                strings::format(key!("potential-offer-type"), &[&o.name]),
            ));
        }
        let why = match &o.fed_from {
            Some(feed) => strings::format(key!("potential-offer-coil"), &[&o.cp, feed]),
            None => strings::format(
                key!("potential-offer-role"),
                &[&o.cp, &strings::choice_text(&o.ptype)],
            ),
        };
        let title = if o.new {
            key!("potential-offer-title-new")
        } else {
            key!("potential-offer-title")
        };
        Some((strings::format(title, &[&o.name]), why))
    }

    /// `potential.offer {accept}` (the card's Accept and Decline): Accept defines the offered potential at the
    /// selected wire as a name and a type typed in Properties do, in one undo step; Decline keeps it from being offered again for that
    /// wire in this session. Without an offer it is refused in words.
    pub(crate) fn act_potential_offer(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(accept) = p.get("accept").and_then(Value::as_bool) else {
            return failed(key!("error-missing-param"), &["accept"]);
        };
        let Some((wire, offer)) = self.offer_for_selection() else {
            return Outcome::refused(key!("reason-no-potential-offer"));
        };
        if !accept {
            self.state_mut().declined_offers.insert(wire);
            return Outcome::Done;
        }
        let Some(session) = self.project_session() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let end = self.canvas().and_then(|c| {
            c.page()
                .tables
                .connections
                .iter()
                .find(|c| c.id == wire)
                .map(|c| c.a)
        });
        let Some(potential) = end.and_then(|end| session.potential_at_end(end)) else {
            return Outcome::refused(key!("reason-no-potential-offer"));
        };
        let mut values = vec![
            ("name".to_owned(), Value::String(offer.name)),
            ("ptype".to_owned(), Value::String(offer.ptype)),
        ];
        if let Some((voltage, ac_dc)) = offer.voltage {
            values.push(("voltage".to_owned(), json!(voltage)));
            values.push(("env.ac_dc".to_owned(), json!(ac_dc)));
        }
        self.commit_potential(potential, &values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ew_api::output::TableCp;

    /// A symbol of the page tables showing `functions`, a terminal's or not.
    fn rep(functions: &[u128], terminal: bool) -> TableRep {
        TableRep {
            id: Uuid::from_u128(100),
            functions: functions.iter().map(|f| Uuid::from_u128(*f)).collect(),
            device: None,
            symbol: Uuid::from_u128(200),
            symbol_key: String::new(),
            symbol_name: None,
            orient: 0,
            rep_type: "multi_line".to_owned(),
            pos: (0, 0),
            body: [0; 4],
            tag_at: None,
            ip: None,
            black_box: None,
            terminal,
            locked: false,
        }
    }

    /// Connection point `idx` of function `function`, drawn by the symbol of [`rep`].
    fn cp(function: u128, idx: u16) -> TableCp {
        TableCp {
            id: Uuid::from_u128(1000 + function * 10 + u128::from(idx)),
            function: Uuid::from_u128(function),
            idx,
            rep: Uuid::from_u128(100),
            label: String::new(),
            at: (0, 0),
            dir: None,
            connections: Vec::new(),
            potential: None,
            node: Uuid::from_u128(1000 + function * 10 + u128::from(idx)),
            taken: false,
            side: None,
            wired: false,
            infeed: false,
            level: None,
            fluid: false,
            closed: false,
            gallery: false,
            valve_port: None,
            plc_address: None,
            plc_output: false,
            fitting: false,
        }
    }

    /// The point of `rep` on a page with the connection points `cps`.
    fn point(rep: &TableRep, cps: Vec<TableCp>) -> Option<(Uuid, u16)> {
        let tables = PageTables {
            folio: String::new(),
            page: Uuid::from_u128(300),
            grid: (1, 1),
            reps: Vec::new(),
            cps,
            connections: Vec::new(),
            junctions: Vec::new(),
            items: Vec::new(),
            structure_boxes: Vec::new(),
        };
        match rep_point(rep, &tables)? {
            TableEnd::Cp { function, idx } => Some((function, idx)),
            TableEnd::Junction { .. } => None,
        }
    }

    /// A symbol showing two functions of one connection point each has two points, so Potential… takes none of them; one
    /// function's one point is the point. Of a terminal it is the wired clamp, its first where none is.
    #[test]
    fn a_symbol_has_one_point_and_a_terminal_its_wired_clamp() {
        let at = |function: u128, idx| Some((Uuid::from_u128(function), idx));
        assert_eq!(point(&rep(&[1, 2], false), vec![cp(1, 0), cp(2, 0)]), None);
        assert_eq!(point(&rep(&[1], false), vec![cp(1, 0)]), at(1, 0));
        assert_eq!(point(&rep(&[3], false), vec![cp(3, 1), cp(3, 0)]), None);
        let clamp = |idx, taken| TableCp {
            side: Some(if idx == 0 { "internal" } else { "field" }),
            taken,
            ..cp(3, idx)
        };
        let terminal = rep(&[3], true);
        assert_eq!(point(&terminal, vec![clamp(1, false), clamp(0, false)]), at(3, 0));
        assert_eq!(point(&terminal, vec![clamp(1, true), clamp(0, false)]), at(3, 1));
    }
}
