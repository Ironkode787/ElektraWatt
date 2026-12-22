// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Draw ▸ Bond (`bond.draw`): the host action that declares a bond with `bond.create`
//! (doc 03 §9.6, doc 08 §3.7) on the page shown, previewed on a card and committed by Apply in one
//! undo step.
//!
//! **What it bonds.** Either the one selected connection, whose two ends become the bond's ends and which becomes
//! its `via` (the bond cut: the wire no longer merges the two potentials, so 0 V keeps its role and colour and PE
//! stays PE), or the two connection points `a` and `b` named as the page text prints them (`-102G1:−#1`); then the
//! one drawn connection of the page that runs exactly between them, if there is one, is the `via`. The kind is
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
use ew_api::output::table_edit::potential_input;
use ew_api::output::{Id, InputError, PageTables, TableCp, TableEnd, TableRep, Uuid};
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

/// The one point a potential is defined at on representation `rep`: over the connection points of every
/// function it shows, its one point, or a terminal's lowest; `None` for any other symbol.
fn rep_point(rep: &TableRep, cps: &[TableCp]) -> Option<TableEnd> {
    let mut cps: Vec<(u16, TableEnd)> = cps
        .iter()
        .filter(|c| rep.functions.contains(&c.function))
        .map(|c| {
            let end = TableEnd::Cp {
                function: c.function,
                idx: c.idx,
            };
            (c.idx, end)
        })
        .collect();
    cps.sort_by_key(|(idx, _)| *idx);
    match cps.as_slice() {
        [(_, one)] => Some(*one),
        [(_, lowest), ..] if rep.terminal => Some(*lowest),
        _ => None,
    }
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
                let via = match between.as_slice() {
                    [one] => Some(*one),
                    _ => None,
                };
                (end_a, end_b, via)
            }
            (None, None) => {
                let kinds = selection_kinds(&self.tools.selection, &tables);
                let [(e, EntityKind::Connection)] = kinds.as_slice() else {
                    return Outcome::refused(key!("reason-bond-selection"));
                };
                let Some(c) = tables.connections.iter().find(|c| c.id == e.0) else {
                    return Outcome::refused(key!("reason-bond-selection"));
                };
                (c.a, c.b, Some(c.id))
            }
            (Some(_), None) => return failed(key!("error-missing-param"), &["b"]),
            (None, Some(_)) => return failed(key!("error-missing-param"), &["a"]),
        };
        let command = CreateBond {
            a: end_param(end_a),
            b: end_param(end_b),
            kind,
            via: via.map(Id::from_uuid),
        };
        self.preview_host_card(&command, key!("reason-bond"))
    }

    /// The point of the selection a potential is defined at: a selected junction; a selected wire's
    /// `from` end (a connection point or a junction, on the wire's potential as its other end is); a terminal's lowest
    /// connection point, or the one connection point of a symbol that has one. Anything else, a fluid port among them,
    /// is refused in words.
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
                rep_point(rep, &tables.cps).ok_or(reason)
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

    /// One field of a potential definition as typed (`name`, `ptype` as printed, `L+`; `voltage` as printed, `24 V
    /// DC`), as the command's value, with the `env.ac_dc` the voltage's current sets; a text the field does not take
    /// fails with the field's words (`param`, as the form labels it), a text worded where it is shown, so the supply
    /// marks' panel that keeps it follows a language switch. The supply marks' panel.
    pub(super) fn potential_field(
        &self,
        param: &str,
        path: &str,
        text: &str,
    ) -> Result<(Value, Option<Value>), ew_api::Text> {
        let Some(project) = self.project.as_ref() else {
            return Err(key!("reason-no-project").into());
        };
        let field = crate::palette::PaletteField {
            name: param.to_owned(),
            ty: "text".to_owned(),
            optional: true,
            value: String::new(),
            pages: Vec::new(),
        }
        .label();
        let (input, extra) = potential_input("potential_def", path, text);
        let value = match project.session.parse_field_input("potential_def", path, &input) {
            Ok(parsed) => parsed.value,
            // The form takes the printed forms: its refusal names them, not the stored words.
            Err(InputError::Invalid(_) | InputError::NotOneOf { .. }) if path == "ptype" => {
                return Err(strings::keyed(key!("error-potential-type"), vec![text.into()]));
            }
            Err(InputError::Invalid(_)) if path == "voltage" => {
                return Err(strings::keyed(key!("error-potential-voltage"), vec![text.into()]));
            }
            Err(InputError::Invalid(why)) => {
                return Err(strings::keyed(
                    key!("error-command-field"),
                    vec![
                        strings::command_title_arg("potential.define"),
                        field.into(),
                        ew_api::TextArg::Text(why),
                    ],
                ));
            }
            Err(InputError::NotOneOf { typed, options }) => {
                let why = crate::properties::not_one_of_words("potential_def", path, &typed, &options);
                return Err(strings::keyed(
                    key!("error-command-field"),
                    vec![
                        strings::command_title_arg("potential.define"),
                        field.into(),
                        why.into(),
                    ],
                ));
            }
            Err(InputError::UnknownPart(_) | InputError::Ambiguous { .. }) => {
                return Err(strings::keyed(key!("error-bad-param"), vec![field.into()]));
            }
        };
        Ok((value, extra.map(|(_, ac_dc)| ac_dc)))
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
    /// in words ("-1K1:A2 returns a coil fed from 24VDC"); `None` when there is none to offer or the project is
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
        let values = [
            ("name".to_owned(), Value::String(offer.name)),
            ("ptype".to_owned(), Value::String(offer.ptype)),
        ];
        self.commit_potential(potential, &values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            side: None,
            wired: false,
            level: None,
            fluid: false,
            valve_port: None,
            plc_address: None,
            plc_output: false,
            fitting: false,
        }
    }

    /// A symbol showing two functions of one connection point each has two points,
    /// so Potential… takes none of them; one function's one point is the point, a terminal's lowest likewise.
    #[test]
    fn a_symbol_of_several_functions_counts_every_functions_points() {
        let cps = [cp(1, 0), cp(2, 0), cp(3, 1), cp(3, 0)];
        assert_eq!(rep_point(&rep(&[1, 2], false), &cps), None);
        assert_eq!(
            rep_point(&rep(&[1], false), &cps),
            Some(TableEnd::Cp {
                function: Uuid::from_u128(1),
                idx: 0
            })
        );
        assert_eq!(rep_point(&rep(&[3], false), &cps), None);
        assert_eq!(
            rep_point(&rep(&[3], true), &cps),
            Some(TableEnd::Cp {
                function: Uuid::from_u128(3),
                idx: 0
            })
        );
    }
}
