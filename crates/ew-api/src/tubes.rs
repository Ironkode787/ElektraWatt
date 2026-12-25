// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tube workshop's offers (doc 11 §2.4 rules 2 and 8, §7): the tube parts the Tube tool's list and Fluid
//! settings…' Default tube offer ([`Session::tube_offers`]), the fitting parts that fit a tube end
//! ([`Session::fitting_offers`], the tube table's Fitting cells), and Propose fittings…' proposal
//! ([`Session::propose_fittings`]) with the one command of its Apply ([`FittingProposal::command`]). The open ends and
//! the order of the parts that fit are `ew_derive`'s; this module reads the project's, My parts' and the installed
//! libraries' parts for them.

use std::collections::BTreeSet;

use ew_commands::commands::{FixAll, FixCommand, KindName, SetFields, SetManyFields};
use ew_commands::{AnyCommand, Command as _};
use ew_derive::{fits, fitting_order};
use ew_ids::{Id, Uuid};
use ew_mltext::natural_cmp;
use ew_units::Nm;
use serde_json::{Value, json};

pub use ew_derive::{FittingFrom, NotProposed};

use crate::Session;
use crate::plugs::PlugOffer;

/// One tube part the Tube tool's list and Fluid settings…' Default tube offer (doc 11 §2.4 rule 2).
#[derive(Clone, PartialEq, Debug)]
pub struct TubeOffer {
    /// The part copy's ID (the ID its copy has, or will have, in the project).
    pub part: Uuid,
    /// The part number.
    pub number: String,
    /// The outer diameter, nm.
    pub od: Option<i64>,
    /// The inner diameter, nm.
    pub id: Option<i64>,
    /// The material's printed abbreviation (`PU`).
    pub material: Option<&'static str>,
    /// Whether the project holds it (In this project), else a library's (Libraries).
    pub held: bool,
    /// The name of the library it comes from ("Generic", "My parts"); `None` for one no library installed names.
    pub library: Option<crate::Text>,
    /// The library documents a tube drawn with it embeds; empty for a part the project holds.
    pub copies: Vec<Value>,
}

/// The project's default tube as the Tube tool's list and Fluid settings… read it (doc 11 §2.4 rules 2 and 3, §7): the
/// part it names and the size and material it gives, its own values over the part's.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct DefaultTube {
    /// The part's copy ID; `None` for a default of a size without a part.
    pub part: Option<Uuid>,
    /// The part's number.
    pub number: Option<String>,
    /// The outer diameter, nm.
    pub od: Option<i64>,
    /// The inner diameter, nm.
    pub id: Option<i64>,
    /// The material's printed abbreviation (`PU`).
    pub material: Option<&'static str>,
}

/// One fitting part offered for a tube end (doc 11 §2.4 rule 8): a group of Propose fittings…, a tube table's Fitting
/// cell.
#[derive(Clone, PartialEq, Debug)]
pub struct FittingOffer {
    /// The part copy's ID (the ID its copy has, or will have, in the project).
    pub part: Uuid,
    /// The part number.
    pub number: String,
    /// Whether it is an elbow (`form: elbow`), else straight.
    pub elbow: bool,
    /// The thread it screws into, or takes (`G1/8`); empty for one without a thread.
    pub thread: String,
    /// Whether that thread is internal, for an end that screws in itself.
    pub internal: bool,
    /// The outer diameters of the tubes it takes, nm, its own first.
    pub ods: Vec<i64>,
    /// Where it comes from: the project, My parts or an installed library.
    pub from: FittingFrom,
    /// The name of the library it comes from ("My parts", "Generic"); `None` for a part the project holds.
    pub library: Option<crate::Text>,
    /// The library documents setting it embeds; empty for a part the project holds.
    pub copies: Vec<Value>,
    /// Its fitting data, which `fits` and `fitting_order` read.
    data: ew_schema::FittingData,
}

/// The open ends of one thread and one tube size in Propose fittings…' preview, with the fitting parts that fit them,
/// the winner first.
#[derive(Clone, PartialEq, Debug)]
pub struct FittingGroup {
    /// The ports' thread as the first port's data writes it (`G1/8`).
    pub thread: String,
    /// Whether that thread is external: the ends screw in themselves, and their fitting has the internal one.
    pub external: bool,
    /// The tubes' outer diameter, nm.
    pub od: i64,
    /// The ends: the line and whether its end a (`fitting_a`), else its end b.
    pub ends: Vec<(Uuid, bool)>,
    /// The fitting parts that fit, in the order of doc 11 §5.4; empty where none does ("make one in Parts").
    pub offers: Vec<FittingOffer>,
}

/// The tees of one set of tube sizes in Propose fittings…' preview (doc 11 §2.8 rule 21), with the parts that take
/// these tubes, the winner first.
#[derive(Clone, PartialEq, Debug)]
pub struct TeeGroup {
    /// The outer diameters of the tubes, nm, the smallest first.
    pub ods: Vec<i64>,
    /// The tees.
    pub tees: Vec<Uuid>,
    /// The parts that fit; empty where none does.
    pub offers: Vec<FittingOffer>,
}

/// The closed ports of one size without a part in Propose fittings…' preview (doc 11 §8.4 rule 9), with the plugs that
/// fit them, the winner first.
#[derive(Clone, PartialEq, Debug)]
pub struct PlugGroup {
    /// What the ports take.
    pub size: ew_derive::PortSize,
    /// The ports.
    pub ports: Vec<(Uuid, u16)>,
    /// The plugs that fit, in their order; empty where none does.
    pub offers: Vec<PlugOffer>,
}

/// Propose fittings…' preview (doc 11 §2.4 rule 8): the open ends by group, smaller tubes first, the closed ports without
/// a part by size, and the ends listed instead, each with its reason.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct FittingProposal {
    /// The groups.
    pub groups: Vec<FittingGroup>,
    /// The groups of tees without a part, after those of the ends.
    pub tees: Vec<TeeGroup>,
    /// The tubes without a size at a tee without a part, by their names: that tee is in no group.
    pub unsized_tubes: Vec<crate::Text>,
    /// The groups of closed ports, threads before push-in ports; empty for a proposal of some tubes.
    pub plugs: Vec<PlugGroup>,
    /// The closed ports without a part whose own part names no size for them, as `DT:port`.
    pub unsized_plugs: Vec<String>,
    /// The ends listed, not guessed: the port as `DT:port` and why.
    pub listed: Vec<(String, NotProposed)>,
}

impl FittingProposal {
    /// How many groups get a fitting, the ends' and the tees': where the closed ports' groups begin.
    fn fitted(&self) -> usize {
        self.groups.len() + self.tees.len()
    }

    /// The one command of Apply: on every end of each group, on every tee, then on every port of each group of closed
    /// ports, the part `chosen` names for it (an index into its offers; `None` for a group left without), with the
    /// library documents they bring: a `fields.set_many`, with plugs in a `check.fix_all` that holds their
    /// `fluid.port.close` too; `None` when it sets nothing.
    pub fn command(&self, chosen: &[Option<usize>]) -> Option<AnyCommand> {
        let fittings = self.set_fittings(chosen);
        let mut fixes: Vec<FixCommand> = Vec::new();
        for (group, choice) in self.plugs.iter().zip(chosen.iter().skip(self.fitted())) {
            let Some(offer) = choice.and_then(|i| group.offers.get(i)) else {
                continue;
            };
            for (function, idx) in &group.ports {
                fixes.push(crate::plugs::as_fix(&offer.closes(*function, *idx)));
            }
        }
        if fixes.is_empty() {
            return fittings.and_then(|f| AnyCommand::of(&f).ok());
        }
        if let Some(f) = fittings {
            fixes.insert(
                0,
                FixCommand {
                    cmd: SetManyFields::NAME.to_owned(),
                    params: json!(f),
                },
            );
        }
        AnyCommand::of(&FixAll { fixes }).ok()
    }

    /// The fittings of [`Self::command`].
    fn set_fittings(&self, chosen: &[Option<usize>]) -> Option<SetManyFields> {
        let mut edits = Vec::new();
        let mut copies = Vec::new();
        let mut seen = BTreeSet::new();
        // Each group's parts and where they go: the line or tee and its member.
        let ends = (self.groups.iter()).map(|g| {
            let at = (g.ends.iter()).map(|(line, at_a)| {
                (
                    KindName::Connection,
                    *line,
                    if *at_a { "fitting_a" } else { "fitting_b" },
                )
            });
            (&g.offers, at.collect::<Vec<_>>())
        });
        let tees = (self.tees.iter()).map(|g| {
            let at = g.tees.iter().map(|t| (KindName::Junction, *t, "fitting"));
            (&g.offers, at.collect::<Vec<_>>())
        });
        for ((offers, places), choice) in ends.chain(tees).zip(chosen) {
            let Some(offer) = choice.and_then(|i| offers.get(i)) else {
                continue;
            };
            for (kind, record, path) in places {
                edits.push(SetFields {
                    kind,
                    targets: vec![Id::from_uuid(record)],
                    path: path.to_owned(),
                    value: json!({ "copy": offer.part.to_string() }),
                    copies: Vec::new(),
                });
            }
            // A document two parts bring is embedded once.
            for doc in &offer.copies {
                if seen.insert(doc.get("id").map(Value::to_string).unwrap_or_default()) {
                    copies.push(doc.clone());
                }
            }
        }
        (!edits.is_empty()).then_some(SetManyFields { edits, copies })
    }

    /// The fittings Apply sets with `chosen`: one at each end and each tee of the groups a part is chosen for.
    pub fn ends_set(&self, chosen: &[Option<usize>]) -> usize {
        let ends = self.groups.iter().map(|g| (g.offers.len(), g.ends.len()));
        let tees = self.tees.iter().map(|g| (g.offers.len(), g.tees.len()));
        ends.chain(tees)
            .zip(chosen)
            .filter(|((offers, _), c)| c.is_some_and(|i| i < *offers))
            .map(|((_, n), _)| n)
            .sum()
    }

    /// The closed ports Apply gives a plug with `chosen`.
    pub fn plugs_set(&self, chosen: &[Option<usize>]) -> usize {
        self.plugs
            .iter()
            .zip(chosen.iter().skip(self.fitted()))
            .filter(|(g, c)| c.is_some_and(|i| i < g.offers.len()))
            .map(|(g, _)| g.ports.len())
            .sum()
    }
}

impl Session {
    /// The tube parts the Tube tool's list offers (doc 11 §2.4 rule 2): those the project holds, then My parts' and the
    /// installed libraries' that it does not hold, each group by outer diameter, inner diameter and part number in
    /// natural order.
    pub fn tube_offers(&self) -> Vec<TubeOffer> {
        let mut offers: Vec<TubeOffer> = self
            .layout_part_offers("tube")
            .into_iter()
            .map(|o| {
                let tube = o.sections.fluid.as_ref().and_then(|f| f.tube.as_ref());
                TubeOffer {
                    part: o.part,
                    number: o.number,
                    od: tube.and_then(|t| t.od).map(|n| n.0),
                    id: tube.and_then(|t| t.id).map(|n| n.0),
                    material: tube
                        .and_then(|t| t.material.as_ref())
                        .map(ew_schema::TubeMaterial::code),
                    held: o.copies.is_empty(),
                    library: self.library_words(o.library),
                    copies: o.copies,
                }
            })
            .collect();
        offers.sort_by(|a, b| {
            b.held
                .cmp(&a.held)
                .then(a.od.cmp(&b.od))
                .then(a.id.cmp(&b.id))
                .then_with(|| natural_cmp(&a.number, &b.number))
        });
        offers
    }

    /// The project's default tube; `None` where it names no size and no part.
    pub fn default_tube(&self) -> Option<DefaultTube> {
        let q = self.query();
        let spec = &q.project().settings.fluid.default_tube;
        if spec.od.is_none() && spec.part.is_none() {
            return None;
        }
        let parts = q.table::<ew_schema::LibCopy<ew_schema::Part>>();
        let copy = spec.part.as_ref().and_then(|p| parts.get(p.copy));
        let tube = copy.and_then(|c| c.item.sections.fluid.as_ref()?.tube.as_ref());
        Some(DefaultTube {
            part: spec.part.as_ref().map(|p| p.copy.as_uuid()),
            number: copy.map(|c| c.item.part_number.as_str().to_owned()),
            od: spec.od.or(tube.and_then(|t| t.od)).map(|n| n.0),
            id: spec.id.or(tube.and_then(|t| t.id)).map(|n| n.0),
            material: spec
                .material
                .as_ref()
                .or(tube.and_then(|t| t.material.as_ref()))
                .map(ew_schema::TubeMaterial::code),
        })
    }

    /// Whether a medium of the project names a default tube, a size or a part, its own or a line kind's (doc 11 §2.4
    /// rules 2 and 3).
    pub fn medium_names_tube(&self) -> bool {
        let q = self.query();
        let names = |t: &ew_schema::TubeSpec| t.od.is_some() || t.part.is_some();
        q.table::<ew_schema::Medium>()
            .iter()
            .any(|(_, m)| names(&m.default_tube) || m.line_kind_tubes.iter().any(|t| names(&t.tube)))
    }

    /// Every tube's ID, its tag (empty without one) and whether its length is an estimate, in the tube list's order:
    /// what Fluid settings…' toast counts (doc 11 §7).
    pub fn tube_states(&self) -> Vec<(Uuid, String, bool)> {
        let q = self.query();
        q.get::<ew_derive::TubeRows>(())
            .iter()
            .map(|r| {
                let estimate = matches!(r.length, ew_derive::TubeLength::Estimate { .. });
                (r.id.as_uuid(), r.tag.clone(), estimate)
            })
            .collect()
    }

    /// Where an offered part comes from.
    pub(crate) fn fitting_from(&self, o: &crate::output::LayoutPartOffer) -> FittingFrom {
        if o.copies.is_empty() {
            FittingFrom::Project
        } else if crate::eplan::find_user_parts_library(self.libraries()) == Some(o.library) {
            FittingFrom::Mine
        } else {
            FittingFrom::Library
        }
    }

    /// Every fitting part offered: the project's, then My parts' and the installed libraries' that it does not hold.
    fn fitting_parts(&self) -> Vec<FittingOffer> {
        self.layout_part_offers("fitting")
            .into_iter()
            .filter_map(|o| {
                let f = o.sections.fluid.as_ref()?.fitting.as_ref()?;
                let held = o.copies.is_empty();
                let from = self.fitting_from(&o);
                Some(FittingOffer {
                    part: o.part,
                    number: o.number,
                    elbow: matches!(f.form, Some(ew_schema::FittingForm::Elbow)),
                    thread: f
                        .port_thread
                        .as_ref()
                        .map(|t| t.as_str().to_owned())
                        .unwrap_or_default(),
                    internal: f.connection == Some(ew_schema::FittingSide::InternalThread),
                    ods: (f.tube_od.iter()).chain(&f.further_tubes).map(|n| n.0).collect(),
                    from,
                    library: (!held).then(|| self.library_words(o.library)).flatten(),
                    copies: o.copies,
                    data: f.clone(),
                })
            })
            .collect()
    }

    /// The fitting parts that fit an end of `thread`, an `external` one or an internal, and the tube size `od` (nm), in
    /// the order of doc 11 §5.4 (straight before elbow, the project's before My parts' before a library's, then the
    /// part number).
    pub fn fitting_offers(&self, thread: &str, external: bool, od: i64) -> Vec<FittingOffer> {
        in_order(&self.fitting_parts(), |f| fits(f, thread, external, Nm(od)))
    }

    /// The fitting parts that fit the end `end` (0 the From end, 1 the To end) of tube `tube`, as the tube table's
    /// Fitting cell offers them; empty for an end whose port names no thread or whose tube no size.
    pub fn tube_end_offers(&self, tube: Uuid, end: usize) -> Vec<FittingOffer> {
        let q = self.query();
        let rows = q.get::<ew_derive::TubeRows>(());
        let Some(row) = rows.iter().find(|r| r.id.as_uuid() == tube) else {
            return Vec::new();
        };
        let Some(e) = [&row.from, &row.to].get(end).copied() else {
            return Vec::new();
        };
        match (&e.what.thread, row.props.od.as_ref()) {
            (Some(thread), Some(od)) => self.fitting_offers(thread.as_str(), e.what.goes_in(), od.value.0),
            _ => Vec::new(),
        }
    }

    /// The joint line `line` is, in words ("-201R1 is screwed into port A of -201M1: no tube.", doc 11 §2.8 rule 11);
    /// `None` for a tube and for every other line.
    pub fn joint_said(&self, line: Uuid) -> Option<crate::Text> {
        let q = self.query();
        let j = ew_derive::port_mounted(&q, q.connections().get(Id::from_uuid(line))?)?;
        let tag = |at| Some(ew_derive::short_tag(&q, ew_derive::port_device(&q, at)?));
        let port = ew_derive::port_name(&q, j.port);
        Some(ew_derive::joint_words(
            j.pushed,
            tag(j.end)?.into(),
            port,
            tag(j.port)?.into(),
        ))
    }

    /// Whether Screw it in applies to line `line` (doc 11 §2.8 rule 13): a tube from port to port with one end that
    /// goes into the other.
    pub fn screws_in(&self, line: Uuid) -> bool {
        let q = self.query();
        (q.connections().get(Id::from_uuid(line)))
            .is_some_and(|c| ew_derive::own_tube(c) && ew_derive::could_be_joint(&q, c).is_some())
    }

    /// The symbol Turn it round is offered on for the symbol or the device `picked` (doc 11 §2.8 rule 15): it draws the
    /// two fluid ports of one function, and for a device it is the only one that does. One whose ports do not lie
    /// opposite each other is told so when it is asked to turn.
    pub fn turns_round(&self, picked: Uuid) -> Option<Uuid> {
        let q = self.query();
        let of = |r: &ew_schema::Representation| {
            let drawn = |f: &Id<_>| {
                q.functions()
                    .get(*f)
                    .is_some_and(|f| f.device == Some(Id::from_uuid(picked)))
            };
            r.functions.iter().any(drawn)
        };
        let mut offered = (q.reps().iter())
            .filter(|(id, r)| id.as_uuid() == picked || of(r))
            .filter(|(_, r)| ew_derive::turnable(&q, r) != Err(ew_derive::NoTurn::Ports))
            .map(|(id, _)| id.as_uuid());
        offered.next().filter(|_| offered.next().is_none())
    }

    /// The line the end `end` (0 the From end, 1 the To end) of tube `tube` is the end of, and whether its end a: where
    /// the tube table's Fitting cell of that end writes (`fitting_a`, else `fitting_b`); `None` for a tube the project
    /// does not have.
    pub fn tube_end(&self, tube: Uuid, end: usize) -> Option<(Uuid, bool)> {
        let q = self.query();
        let rows = q.get::<ew_derive::TubeRows>(());
        let row = rows.iter().find(|r| r.id.as_uuid() == tube)?;
        let e = [&row.from, &row.to].get(end).copied()?;
        ew_derive::tube_end_line(&q, row, e).map(|(line, at_a)| (line.as_uuid(), at_a))
    }

    /// Propose fittings… on the tubes `tubes` (every tube where empty; doc 11 §2.4 rule 8): the open ends grouped by
    /// thread (without case) and tube size, smaller tubes first, each group with the parts that fit, and the ends
    /// listed instead; on every tube, the closed ports without a part too (§8.4 rule 9).
    pub fn propose_fittings(&self, tubes: &[Uuid]) -> FittingProposal {
        let q = self.query();
        let tubes: Vec<Id<ew_schema::Connection>> = tubes.iter().map(|t| Id::from_uuid(*t)).collect();
        let (open, listed) = ew_derive::tube_ends(&q, &tubes);
        let parts = self.fitting_parts();
        let mut groups: Vec<FittingGroup> = Vec::new();
        for end in open {
            let at = (end.line.as_uuid(), end.at_a);
            match groups.iter_mut().find(|g| {
                (g.od, g.external) == (end.od.0, end.external) && g.thread.eq_ignore_ascii_case(&end.thread)
            }) {
                Some(g) => g.ends.push(at),
                None => groups.push(FittingGroup {
                    offers: in_order(&parts, |f| fits(f, &end.thread, end.external, end.od)),
                    thread: end.thread,
                    external: end.external,
                    od: end.od.0,
                    ends: vec![at],
                }),
            }
        }
        groups.sort_by(|a, b| {
            (a.od.cmp(&b.od))
                .then_with(|| natural_cmp(&a.thread, &b.thread))
                .then(a.external.cmp(&b.external))
        });
        let mut tees: Vec<TeeGroup> = Vec::new();
        let (open_tees, unsized_tubes) = ew_derive::open_tees(&q, &tubes);
        for tee in open_tees {
            let ods: Vec<i64> = tee.ods.iter().map(|n| n.0).collect();
            match tees.iter_mut().find(|g| g.ods == ods) {
                Some(g) => g.tees.push(tee.junction.as_uuid()),
                None => tees.push(TeeGroup {
                    offers: in_order(&parts, |f| ew_derive::fits_tee(f, &tee.ods)),
                    tees: vec![tee.junction.as_uuid()],
                    ods,
                }),
            }
        }
        tees.sort_by(|a, b| a.ods.cmp(&b.ods));
        let (mut plugs, mut unsized_plugs): (Vec<PlugGroup>, Vec<String>) = (Vec::new(), Vec::new());
        if tubes.is_empty() {
            let bare = (ew_derive::all_closed_ports(&q).into_iter())
                .filter(|p| p.part.is_none() && p.kind != ew_schema::ClosureKind::Silencer)
                .filter(|p| p.device.is_none_or(|d| ew_derive::is_fitted(&q, d)));
            let offers = self.plug_offers();
            for p in bare {
                let Some(size) = ew_derive::port_size(&q, p.function, &p.port) else {
                    unsized_plugs.push(p.text);
                    continue;
                };
                let at = (p.function.as_uuid(), p.idx);
                match plugs.iter_mut().find(|g| g.size == size) {
                    Some(g) => g.ports.push(at),
                    None => plugs.push(PlugGroup {
                        offers: crate::plugs::plugs_that_fit(&offers, &size),
                        size,
                        ports: vec![at],
                    }),
                }
            }
            plugs.sort_by(|a, b| a.size.cmp(&b.size));
        }
        FittingProposal {
            groups,
            tees,
            unsized_tubes: unsized_tubes.into_iter().map(crate::Text::bare).collect(),
            plugs,
            unsized_plugs,
            listed: listed.into_iter().map(|l| (l.port, l.why)).collect(),
        }
    }
}

/// The parts of `parts` whose data `fit`, in the order of doc 11 §5.4.
fn in_order(parts: &[FittingOffer], fit: impl Fn(&ew_schema::FittingData) -> bool) -> Vec<FittingOffer> {
    let mut out: Vec<FittingOffer> = parts.iter().filter(|o| fit(&o.data)).cloned().collect();
    out.sort_by_cached_key(|o| fitting_order(&o.data, o.from, &o.number));
    out
}
