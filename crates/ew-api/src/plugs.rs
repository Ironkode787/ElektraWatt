// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The plugs of closed ports (doc 11 §8.4 rules 7 and 8): the plug parts offered for a port ([`Session::plug_offers`]),
//! the commands that close ports each with the plug that fits ([`Session::close_ports`]), and what the window says of
//! them ([`Session::closed_words`]). What a plug is and which one fits is `ew_derive`'s.

use std::collections::BTreeMap;

use ew_commands::Command as _;
use ew_commands::commands::{ClosePort, ClosureKindParam, ClosureParam, FixAll, FixCommand};
use ew_derive::{FittingFrom, Q};
use ew_ids::{Id, Uuid};
use ew_l10n::{List, TextArg};
use serde_json::Value;

pub use ew_derive::PortSize;

use crate::{AnyCommand, Session, Text};

/// One plug part offered for a closed port.
#[derive(Clone, PartialEq, Debug)]
pub struct PlugOffer {
    /// The part copy's ID (the ID its copy has, or will have, in the project).
    pub part: Uuid,
    /// The part number.
    pub number: String,
    /// What it closes; `None` for a part whose data name no size.
    pub size: Option<PortSize>,
    /// Where it comes from: the project, My parts or an installed library.
    pub from: FittingFrom,
    /// The name of the library it comes from; `None` for a part the project holds.
    pub library: Option<Text>,
    /// The library documents closing a port with it embeds; empty for a part the project holds.
    pub copies: Vec<Value>,
}

impl PlugOffer {
    /// The command that closes port `idx` of function `function` with it.
    pub fn closes(&self, function: Uuid, idx: u16) -> ClosePort {
        close(function, idx, Some(self))
    }
}

/// `command` as a part of a `check.fix_all`, which closes several ports in one step.
pub fn as_fix(command: &ClosePort) -> FixCommand {
    FixCommand {
        cmd: ClosePort::NAME.to_owned(),
        params: serde_json::json!(command),
    }
}

/// The ports `command` closes: a `fluid.port.close`, or those among a `check.fix_all`'s.
pub fn closes_of(command: &AnyCommand) -> Vec<ClosePort> {
    let one = |c: &AnyCommand| {
        c.parse::<ClosePort>()
            .ok()
            .flatten()
            .filter(|c| c.closure.is_some())
    };
    match command.parse::<FixAll>() {
        Ok(Some(all)) => (all.fixes.into_iter())
            .filter_map(|f| {
                one(&AnyCommand {
                    name: f.cmd,
                    params: f.params,
                })
            })
            .collect(),
        _ => one(command).into_iter().collect(),
    }
}

/// The command that closes port `idx` of function `function` with the plug `with`, or without a part.
fn close(function: Uuid, idx: u16, with: Option<&PlugOffer>) -> ClosePort {
    ClosePort {
        function: Id::from_uuid(function),
        idx,
        closure: Some(ClosureParam {
            kind: ClosureKindParam::Plug,
            part: with.map(|o| Id::from_uuid(o.part)),
        }),
        copies: with.map(|o| o.copies.clone()).unwrap_or_default(),
    }
}

/// The plugs of `offers` that fit a port of `size`, in their order.
pub(crate) fn plugs_that_fit(offers: &[PlugOffer], size: &PortSize) -> Vec<PlugOffer> {
    (offers.iter())
        .filter(|o| o.size.as_ref() == Some(size))
        .cloned()
        .collect()
}

impl Session {
    /// Every plug part offered: the project's, then My parts', then the installed libraries', each by part number.
    pub fn plug_offers(&self) -> Vec<PlugOffer> {
        let mut out: Vec<PlugOffer> = (self.layout_part_offers("port_plug").into_iter())
            .map(|o| PlugOffer {
                part: o.part,
                from: self.fitting_from(&o),
                library: (!o.copies.is_empty())
                    .then(|| self.library_words(o.library))
                    .flatten(),
                size: ew_derive::plug_size(&o.sections),
                number: o.number,
                copies: o.copies,
            })
            .collect();
        out.sort_by_cached_key(|o| (o.from, ew_mltext::natural_key(&o.number), o.part));
        out
    }

    /// Port `idx` of function `function`, if it is closed.
    pub fn closed_port(&self, function: Uuid, idx: u16) -> Option<ew_derive::ClosedPort> {
        (ew_derive::closed_ports(&self.query(), Id::from_uuid(function)).into_iter()).find(|c| c.idx == idx)
    }

    /// The size of port `idx` of function `function`.
    pub(crate) fn size_of_port(&self, function: Uuid, idx: u16) -> Option<PortSize> {
        let q = self.query();
        let f = Id::from_uuid(function);
        let cps = q.get::<ew_derive::FunctionCps>(f);
        let port = &cps.iter().find(|c| c.idx == idx)?.designation;
        ew_derive::port_size(&q, f, port)
    }

    /// The commands that close `ports`, each with the plug that fits (rule 7), without a part where none does (rule 8).
    pub fn close_ports(&self, ports: &[(Uuid, u16)]) -> Vec<ClosePort> {
        let offers = self.plug_offers();
        (ports.iter())
            .map(|(function, idx)| {
                let fits = self
                    .size_of_port(*function, *idx)
                    .and_then(|size| offers.iter().find(|o| o.size.as_ref() == Some(&size)));
                close(*function, *idx, fits)
            })
            .collect()
    }

    /// `command` with the plug that fits for each port it plugs without a part (a check's fix, which knows no library).
    pub fn with_plugs(&self, command: AnyCommand) -> AnyCommand {
        let bare = |c: &ClosePort| {
            (c.closure.as_ref()).is_some_and(|c| c.kind == ClosureKindParam::Plug && c.part.is_none())
        };
        let ports: Vec<(Uuid, u16)> = (closes_of(&command).iter())
            .filter(|c| bare(c))
            .map(|c| (c.function.as_uuid(), c.idx))
            .collect();
        if ports.is_empty() {
            return command;
        }
        let plugged = self.close_ports(&ports);
        let with = |name: &str, params: &Value| {
            let c = AnyCommand {
                name: name.to_owned(),
                params: params.clone(),
            };
            let port = c.parse::<ClosePort>().ok().flatten().filter(|c| bare(c))?;
            (plugged.iter()).find(|p| (p.function, p.idx) == (port.function, port.idx))
        };
        if let Some(close) = with(&command.name, &command.params) {
            return AnyCommand {
                params: serde_json::json!(close),
                ..command
            };
        }
        match command.parse::<FixAll>() {
            Ok(Some(all)) => {
                let fixes = (all.fixes.into_iter())
                    .map(|f| with(&f.cmd, &f.params).map_or(f, as_fix))
                    .collect();
                AnyCommand {
                    params: serde_json::json!(FixAll { fixes }),
                    ..command
                }
            }
            _ => command,
        }
    }

    /// The ports the previewed command `made` closes that are open now, as the commands that would close them.
    pub fn closed_by(&self, made: &crate::Preview) -> Vec<ClosePort> {
        let (now, after) = (self.query(), Q::new(made.candidate()));
        let held = ew_derive::all_closed_ports(&now);
        (ew_derive::all_closed_ports(&after).iter())
            .filter(|c| !held.iter().any(|h| (h.function, h.idx) == (c.function, c.idx)))
            .map(|c| ClosePort {
                function: c.function,
                idx: c.idx,
                closure: Some(ClosureParam {
                    kind: ClosureKindParam::Plug,
                    part: c.part.as_ref().map(|p| p.copy),
                }),
                copies: Vec::new(),
            })
            .collect()
    }

    /// What the window says of the ports `closed` closed, once they are: per plug part the ports it closes ("Plugged
    /// ports 2 and 4 of -201K1-Q3 with EW-GEN-STP-2."), then those without a part, each with why no part fitted.
    pub fn closed_words(&self, closed: &[ClosePort]) -> Vec<Text> {
        let q = self.query();
        // By the part's number, or by what no part fits: per device its ports.
        #[derive(PartialEq, Eq, PartialOrd, Ord)]
        enum With {
            Part(String),
            NoneFits(PortSize),
            NoSize,
        }
        type Ports = BTreeMap<(ew_mltext::NaturalKey, String), Vec<String>>;
        let mut by: BTreeMap<With, Ports> = BTreeMap::new();
        for c in closed {
            let Some(closure) = &c.closure else { continue };
            let number = (closure.part)
                .and_then(|p| q.parts().get(p))
                .map(|p| p.item.part_number.as_str().to_owned());
            let with = match (number, self.size_of_port(c.function.as_uuid(), c.idx)) {
                (Some(number), _) => With::Part(number),
                (None, Some(size)) => With::NoneFits(size),
                (None, None) => With::NoSize,
            };
            let cps = q.get::<ew_derive::FunctionCps>(c.function);
            let port = (cps.iter().find(|p| p.idx == c.idx)).map(|p| p.designation.clone());
            let tag = (q.functions().get(c.function))
                .and_then(|f| f.device)
                .map(|d| ew_derive::short_tag(&q, d))
                .unwrap_or_default();
            by.entry(with)
                .or_default()
                .entry((ew_mltext::natural_key(&tag), tag))
                .or_default()
                .push(port.unwrap_or_else(|| c.idx.to_string()));
        }
        by.into_iter()
            .map(|(with, ports)| {
                let places = places(ports.into_iter().map(|((_, tag), ports)| (tag, ports)));
                match with {
                    With::Part(number) => text!("ports-plugged-with", places, number),
                    With::NoneFits(size) => text!("ports-plugged-none-fits", places, size.words()),
                    With::NoSize => text!("ports-plugged-no-size", places),
                }
            })
            .collect()
    }
}

/// Devices with ports of theirs in words: "ports 2 and 4 of -201K1-Q3, port 2 of -201K1-Q4".
fn places(of: impl Iterator<Item = (String, Vec<String>)>) -> Text {
    let mut items: Vec<TextArg> = Vec::new();
    for (tag, mut ports) in of {
        ports.sort_by(|a, b| ew_mltext::natural_cmp(a, b));
        let ports: Vec<TextArg> = ports.into_iter().map(TextArg::Plain).collect();
        let one = ports.len() == 1;
        let ports = Text::bare(List::new(ports, Text::bare(", "), text!("ports-and")));
        // The first one starts the sentence in Dutch.
        items.push(
            match (items.is_empty(), one) {
                (true, true) => text!("ports-first-one", ports, tag),
                (true, false) => text!("ports-first", ports, tag),
                (false, true) => text!("ports-next-one", ports, tag),
                (false, false) => text!("ports-next", ports, tag),
            }
            .into(),
        );
    }
    Text::bare(List::new(items, Text::bare(", "), Text::bare(", ")))
}
