// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the part dialog gives a part to: the terminals of a strip and the cells of a grid, and the dialog's refresh.

use super::{Target, parse_items};
use crate::key;
use crate::navigators::table::{accessory_index, derived_of, strip_route};
use crate::shell::Frame;
use crate::shell::parts::State;
use crate::shell::parts::dialogs::PartsDialog;
use crate::shell::what_picker::purposes;
use crate::shell::whole::Area;
use crate::shell::{Dialog, Outcome, failed};
use crate::strings;
use crate::strings::Key;
use ew_api::output::{NavKind, NavRole, Uuid, accessory_part_kinds};
use ew_api::{AssignMode, PartOffer, PartTarget};
use serde_json::Value;

impl Area<State> {
    /// The strip editor's target of `part.choose` (`bridge_part`, `accessory_part`, or the Part cell of marked
    /// terminal rows for `parts`), from its cursor and marks; `None` when the strip editor does not offer it.
    pub(super) fn strip_part_target(&self, want: Option<&str>) -> Option<Target> {
        self.strip_editor_shown().ok()?;
        let nav = self.generic(NavKind::Strips)?;
        let table = nav.table()?;
        let (ci, cursor) = nav.cursor_key().and_then(|k| nav.node_of(&k))?;
        let column = nav
            .table_mode
            .as_ref()
            .and_then(|m| m.column.clone())
            .and_then(|c| table.columns.iter().position(|x| x.key == c));
        let route = column.and_then(|c| strip_route(table, cursor, c)).map(|r| r.1);
        let strip_node = |i: u32| table.nodes.get(i as usize);
        let want = want.or(match route.as_deref() {
            Some(p) if p.starts_with("bridge_part:") => Some("bridge_part"),
            Some(p) if p.starts_with("accessory_part:") || p.starts_with("choice:") => Some("accessory_part"),
            _ => None,
        })?;
        let mut terminals: Vec<Uuid> = nav
            .marked()
            .iter()
            .filter_map(|k| nav.node_of(k))
            .filter(|(_, n)| n.role == NavRole::Terminal)
            .filter_map(|(_, n)| n.records.first().copied())
            .collect();
        if terminals.is_empty() && cursor.role == NavRole::Terminal {
            terminals.extend(cursor.records.first().copied());
        }
        let strip_label = cursor
            .parent
            .and_then(strip_node)
            .map_or_else(String::new, |s| crate::navigators::strip_label(&s.label));
        let _ = ci;
        match want {
            "bridge_part" => {
                if terminals.is_empty() {
                    return None;
                }
                let bridge = table
                    .columns
                    .iter()
                    .position(|c| c.key == "bridge")
                    .and_then(|i| cursor.cells.get(i).cloned())
                    .unwrap_or_default();
                Some(Target {
                    target: PartTarget::BridgePart { terminals },
                    text: strings::format(
                        key!("part-choose-target-bridge"),
                        &[&format!("{strip_label} {bridge}")],
                    ),
                    tag: None,
                    function: None,
                    kinds: accessory_part_kinds("bridge")
                        .iter()
                        .map(|k| (*k).to_owned())
                        .collect(),
                    replacing: None,
                    accessory: None,
                })
            }
            "accessory_part" => {
                if cursor.role != NavRole::Accessory {
                    return None;
                }
                let strip = cursor.parent.and_then(strip_node)?.records.first().copied()?;
                // The kind by the row's word; an End bracket row's is the rail's, which Add accessory does not offer.
                let kind = (ew_api::output::ACCESSORY_KINDS.iter().chain(&["end_clamp"]))
                    .find(|k| strings::render(&ew_api::output::accessory_kind_word(k)) == cursor.label)
                    .copied()
                    .unwrap_or("partition");
                let kinds = || {
                    accessory_part_kinds(kind)
                        .iter()
                        .map(|k| (*k).to_owned())
                        .collect()
                };
                // What the part says it is decides what is offered (doc 08 §4); an end bracket keeps its row's rule.
                let said = || (kind != "end_clamp").then(|| kind.to_owned());
                // A row the terminals' parts bring, or an End bracket row: the strip's choice of its part.
                if let Some(of) = derived_of(cursor) {
                    return Some(Target {
                        target: PartTarget::Choice { strip, of },
                        text: strings::format(
                            key!("part-choose-target-accessory"),
                            &[&cursor.label.to_lowercase(), &strip_label],
                        ),
                        tag: None,
                        function: None,
                        kinds: kinds(),
                        replacing: None,
                        accessory: said(),
                    });
                }
                let index = accessory_index(cursor)?;
                let pos = table
                    .columns
                    .iter()
                    .position(|c| c.key == "pos")
                    .and_then(|i| cursor.cells.get(i).cloned())
                    .unwrap_or_default();
                Some(Target {
                    target: PartTarget::AccessoryPart { strip, index },
                    text: strings::format(
                        key!("part-choose-target-accessory"),
                        &[&format!("{} {pos}", cursor.label.to_lowercase()), &strip_label],
                    ),
                    tag: None,
                    function: None,
                    kinds: kinds(),
                    replacing: None,
                    accessory: said(),
                })
            }
            _ => {
                if terminals.is_empty() {
                    return None;
                }
                let function = self
                    .project
                    .as_ref()
                    .and_then(|p| p.session.main_function(terminals[0]))
                    .map(|f| f.0);
                let tag = self.tag_of(terminals[0]);
                Some(Target {
                    text: if terminals.len() == 1 {
                        tag.clone()
                    } else {
                        strings::format(
                            key!("part-choose-target-devices"),
                            &[&terminals.len().to_string()],
                        )
                    },
                    target: PartTarget::Devices {
                        devices: terminals,
                        mode: AssignMode::ReplaceAll,
                    },
                    tag: Some(tag),
                    function,
                    kinds: Vec::new(),
                    replacing: None,
                    accessory: None,
                })
            }
        }
    }

    /// The closed port `port` (`<function>:<index>`) as `part.choose`'s target; `None` for a port that is not closed.
    pub(super) fn port_plug_target(&self, port: &str) -> Option<Target> {
        let (function, idx) = port.split_once(':')?;
        let (function, idx) = (function.parse::<Uuid>().ok()?, idx.parse::<u16>().ok()?);
        let closed = self.project_session()?.closed_port(function, idx)?;
        let tag = closed
            .device
            .map(|d| self.tag_of(d.as_uuid()))
            .unwrap_or_default();
        Some(Target {
            text: strings::format(key!("part-choose-target-port"), &[&closed.port, &tag]),
            target: PartTarget::Port { function, idx },
            tag: None,
            function: None,
            kinds: Vec::new(),
            replacing: None,
            accessory: None,
        })
    }

    /// The property grid's devices as `part.choose`'s target.
    pub(super) fn grid_part_target(&self, use_: Option<usize>, add: bool) -> Result<Option<Target>, Outcome> {
        let Some(sheet) = self.property_grid.sheet() else {
            return Ok(None);
        };
        let Some(section) = sheet
            .sections
            .iter()
            .find(|s| s.kind == "device" && !s.targets.is_empty())
        else {
            return Ok(self.placement_part_target(sheet));
        };
        let uses = section
            .rows
            .iter()
            .find(|r| r.ty.is_part_uses())
            .map(|r| &r.value);
        // The use replaced, by its part and its number (doc 12 §2.3): the one named, else the device's own part (its
        // first use without an added-part number). Choose part… always means the device's own part: a device without
        // one is given one, its added parts kept.
        let use_at = |i: Option<usize>| -> Option<Option<(Uuid, Option<u16>)>> {
            match uses {
                Some(ew_api::output::RowValue::One { json, .. }) => {
                    let list = json.as_array().map(Vec::as_slice).unwrap_or_default();
                    let at = match i {
                        Some(i) => list.get(i),
                        None => list.iter().find(|u| u.get("added").is_none()),
                    };
                    let added = at
                        .and_then(|u| u.get("added"))
                        .and_then(Value::as_u64)
                        .and_then(|n| u16::try_from(n).ok());
                    Some(
                        at.and_then(|u| u.get("part"))
                            .and_then(|p| p.get("copy"))
                            .and_then(Value::as_str)
                            .and_then(|s| s.parse().ok())
                            .map(|copy| (copy, added)),
                    )
                }
                Some(ew_api::output::RowValue::Varies { .. }) => None,
                _ => Some(None),
            }
        };
        let mode = if add {
            AssignMode::Append
        } else {
            match (use_, use_at(use_)) {
                (None, None | Some(None)) => AssignMode::Own,
                (Some(_), None) => AssignMode::Own,
                (Some(_), Some(None)) => return Err(failed(key!("error-bad-param"), &["use"])),
                (_, Some(Some((from, added)))) => AssignMode::Replace { from, added },
            }
        };
        // A placeholder is replaced on every device that has it, every use of it (doc 07 §3.3).
        let placeholder = (mode.replaced())
            .and_then(|from| Some((from, self.project.as_ref()?.session.placeholder_users(from)?)))
            .filter(|(_, users)| !users.is_empty());
        let (devices, mode) = match placeholder {
            Some((from, users)) => (users, AssignMode::ReplaceEverywhere { from }),
            None => (section.targets.clone(), mode),
        };
        let tag = self.tag_of(devices[0]);
        // A part added to the device stands beside its function, not in its place: no fit to it (doc 07 §5.11).
        let function = (!add)
            .then(|| self.project.as_ref()?.session.main_function(devices[0]))
            .flatten()
            .map(|f| f.0);
        // A cable is offered cable parts only (every part was offered).
        let cables = self
            .project
            .as_ref()
            .map(|p| p.session.cables())
            .unwrap_or_default();
        let kinds = if devices.iter().all(|d| cables.iter().any(|(c, _, _)| c == d)) {
            vec!["cable".to_owned()]
        } else {
            Vec::new()
        };
        Ok(Some(Target {
            text: if devices.len() == 1 {
                tag.clone()
            } else {
                strings::format(key!("part-choose-target-devices"), &[&devices.len().to_string()])
            },
            target: PartTarget::Devices { devices, mode },
            tag: Some(tag),
            function,
            kinds,
            replacing: None,
            accessory: None,
        }))
    }

    /// A placement selected on a layout page as `part.choose`'s and `part.replace`'s target (doc 07 §5.11): its device,
    /// the part it realises replaced, as the device's own Replace part… does. A person at the cabinet's picture changes
    /// the part there; the placement's Realised part row only chooses among the device's parts.
    fn placement_part_target(&self, sheet: &ew_api::output::PropertySheet) -> Option<Target> {
        let session = self.project_session()?;
        let placement = sheet
            .sections
            .iter()
            .find(|s| s.kind == "placement")
            .and_then(|s| s.targets.first().copied())?;
        let (device, used) = session.placement_part(placement)?;
        let tag = self.tag_of(device);
        Some(Target {
            text: tag.clone(),
            target: PartTarget::Devices {
                devices: vec![device],
                mode: used.map_or(AssignMode::Own, |(from, added)| AssignMode::Replace {
                    from,
                    added,
                }),
            },
            tag: Some(tag),
            function: session.main_function(device).map(|f| f.0),
            kinds: Vec::new(),
            replacing: None,
            accessory: None,
        })
    }

    /// Lists the offers of the open dialog's query again (favourites and recent parts from the settings).
    pub(in crate::shell::parts) fn part_refresh(&mut self) {
        let favourites = parse_items(&self.settings.parts_favourites);
        let recent = parse_items(&self.settings.parts_recent);
        let frame: &mut Frame = self;
        let Some(project) = &frame.project else {
            return;
        };
        if let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = &mut frame.dialog {
            c.query.favourites = favourites;
            c.query.recent = recent;
            (c.query.purpose_categories, c.query.purpose_kinds) = purposes(&c.query.text);
            // A part's description in the window's language, else English, else its first.
            c.query.lang = Some(strings::rule_language().to_owned());
            // Every offer, those that cannot stand there after the others: the list shows them on request, and a part
            // named by its number is found among them.
            c.offers = project.session.part_offers(&ew_api::PartOfferQuery {
                fits_only: false,
                ..c.query.clone()
            });
            // A layout kind is offered to a device only where panel layout attaches it (`chooser_takes_kind`: an
            // enclosure or a plate to a device without a main function, never an end bracket, a rail or a duct).
            if let PartTarget::Devices { devices, .. } = &c.target {
                c.offers
                    .retain(|o| project.session.chooser_takes_kind(devices, &o.kind));
            }
            // A part's data and width with the window's decimal mark (`5G1,5`, `17,5 mm` in Dutch).
            for o in &mut c.offers {
                o.data = strings::measured(&o.data);
                o.width = strings::measured(&o.width);
            }
            // A cable's parts that do not fit it come after those that do, each with the reason (greyed, not
            // hidden).
            let cable = match &c.target {
                PartTarget::Devices { devices, .. } if devices.len() == 1 => devices
                    .first()
                    .copied()
                    .filter(|d| project.session.cables().iter().any(|(c, _, _)| c == d)),
                _ => None,
            };
            // What does not fit the devices says why, and for how many (doc 07 §4.3, `PartOffer::misfit`); a cable's
            // part that does not fit it, and a part a device would hold as its own twice, cannot stand there.
            let mut rows: Vec<(bool, Option<ew_api::Text>, PartOffer)> = std::mem::take(&mut c.offers)
                .into_iter()
                .map(|mut o| {
                    let cable_why = cable
                        .and_then(|cable| project.session.cable_part_misfit(cable, &o.pick))
                        .map(|r| {
                            let args = r.args.iter().map(|a| a.clone().into()).collect();
                            strings::keyed(Key::run_time(r.key), args)
                        })
                        // A cabinet, its plate and a cable take a part of their own kind only.
                        .or_else(|| project.session.own_kind_text(&c.target, &o.pick))
                        // A part the device has as its own already cannot be its own a second time.
                        .or_else(|| project.session.own_twice_text(&c.target, &o.pick));
                    o.stands &= cable_why.is_none();
                    let why = cable_why
                        .or_else(|| project.session.plug_misfit_text(&c.target, &o.pick))
                        .or_else(|| Some(project.session.offer_misfit_text(o.misfit.as_ref()?)));
                    (c.is_in_use(&o), why, o)
                })
                .collect();
            // The part in use first, then what can stand there, what fits only some of the devices last among them.
            rows.sort_by_key(|(in_use, why, o)| (!in_use, !o.stands, why.is_some()));
            c.standing = rows
                .iter()
                .take_while(|(in_use, _, o)| *in_use || o.stands)
                .count();
            c.notes = (rows.iter())
                .map(|(in_use, _, o)| {
                    let now = c.in_use.filter(|_| !in_use)?;
                    project.session.offer_note(&o.pick, now)
                })
                .collect();
            (c.misfits, c.offers) = rows.into_iter().map(|(_, why, o)| (why, o)).unzip();
            c.cursor = c.cursor.filter(|i| *i < c.shown());
        }
    }

    /// The terminals of strip `strip` without a part, in their order on the strip.
    pub(crate) fn strip_terminals_without_part(&self, strip: Uuid) -> Vec<Uuid> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        let q = project.session.query();
        let mut terminals: Vec<(u32, Uuid)> = q
            .devices()
            .iter()
            .filter(|(_, d)| d.parts.is_empty())
            .filter_map(|(id, d)| {
                let t = d
                    .aspects
                    .terminal
                    .as_ref()
                    .filter(|t| t.strip.as_uuid() == strip)?;
                Some((t.seq, id.as_uuid()))
            })
            .collect();
        terminals.sort_unstable();
        terminals.into_iter().map(|(_, id)| id).collect()
    }

    /// The terminals of strip `strip` (its ID) without a part as `part.choose`'s target (a strip's row).
    pub(super) fn strip_terminals_target(&self, strip: &str) -> Result<Target, Outcome> {
        let terminals = strip
            .parse()
            .map(|s| self.strip_terminals_without_part(s))
            .map_err(|_| failed(key!("error-bad-param"), &["strip"]))?;
        let Some(&first) = terminals.first() else {
            return Err(Outcome::refused(key!("reason-strip-all-parts")));
        };
        let tag = self.tag_of(first);
        Ok(Target {
            text: if terminals.len() == 1 {
                tag.clone()
            } else {
                strings::format(
                    key!("part-choose-target-devices"),
                    &[&terminals.len().to_string()],
                )
            },
            function: self
                .project
                .as_ref()
                .and_then(|p| p.session.main_function(first))
                .map(|f| f.0),
            target: PartTarget::Devices {
                devices: terminals,
                mode: AssignMode::ReplaceAll,
            },
            tag: Some(tag),
            kinds: Vec::new(),
            replacing: None,
            accessory: None,
        })
    }
}
