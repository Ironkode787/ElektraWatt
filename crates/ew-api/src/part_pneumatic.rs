// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the sheet reads for a pneumatic part (doc 07 §5.14): a cylinder's piston and stroke from its type (§5.14.3, the
//! one rule of [`ew_schema::CylinderData::sizes_of_type`]) with the marks that show the reading, its mode of operation
//! from its piece while none is typed (rule 5), and the rows the table Ports begins with (§5.14.1 rule 1).

use ew_derive::part_fields::{PneuKind, is_fluid, pneumatic_kind};
use ew_derive::{PortEnd, part_closes, port_size_member};
use ew_schema::{CylinderData, FluidPortData, FluidPortRole, Part, PortConnection};
use ew_units::Nm;
use serde_json::json;

use crate::Session;
use crate::part_editor::PartSheet;
use crate::part_pieces::PieceRow;

/// A cylinder's piston diameter, which its type gives.
pub const PISTON: &str = "sections.fluid.cylinder.piston";
/// A cylinder's stroke, which its type gives.
pub const STROKE: &str = "sections.fluid.cylinder.stroke";
/// A cylinder's mode of operation, which its piece draws while none is typed.
pub const ACTING: &str = "sections.fluid.cylinder.acting";
/// The table Ports.
pub const PORTS: &str = "sections.fluid.ports";

/// Nanometres in a millimetre.
const MM: i128 = 1_000_000;

/// What a type reads at a size: the piston at [`PISTON`], the stroke at [`STROKE`].
fn at(path: &str, sizes: (u32, u32)) -> Option<u32> {
    match path {
        PISTON => Some(sizes.0),
        STROKE => Some(sizes.1),
        _ => None,
    }
}

impl PartSheet {
    /// The text a cylinder's type is read from (§5.14.3 rule 1): its Type, else its part number.
    pub(crate) fn type_text(&self) -> &str {
        let t = self.text("type_designation").trim();
        if t.is_empty() {
            self.text("part_number").trim()
        } else {
            t
        }
    }

    /// The pneumatic kind of the part as the sheet last read it (doc 07 §5.14 rule 3), of the kind its Kind field says.
    pub fn pneumatic_kind(&self) -> Option<PneuKind> {
        pneumatic_kind(&self.of_kind(), &self.fndefs)
    }

    /// The type a cylinder is read from and what it reads (§5.14.3): `None` for a part of another kind (rule 3) or
    /// without a type; the reading `None` for a type that reads nothing.
    pub fn type_reading(&self) -> Option<(String, Option<(u32, u32)>)> {
        let text = self.type_text();
        (self.pneumatic_kind() == Some(PneuKind::Cylinder) && !text.is_empty())
            .then(|| (text.to_owned(), CylinderData::sizes_of_type(text)))
    }

    /// The mark of a cylinder's piston or stroke at `path` (§5.14.3 rule 6): "Read from its type …" only where the
    /// field holds a value filled from the type ([`PartSheet::type_filled`]), "Its type … reads 32 mm." where it holds
    /// another value; where the type reads nothing and the size is empty, the sentence that says how a type is read.
    /// `None` elsewhere.
    pub fn type_says(&self, path: &str) -> Option<crate::Text> {
        let (text, reading) = self.type_reading()?;
        let size = crate::output::parse_mm(self.row_text(path)?);
        let filled = match path {
            PISTON => self.type_filled[0],
            STROKE => self.type_filled[1],
            _ => false,
        };
        match reading {
            Some(sizes) => {
                let read = at(path, sizes)?;
                match size {
                    None => None,
                    Some(s) if s == i128::from(read) * MM => filled.then(|| text!("part-type-read", text)),
                    Some(_) => Some(text!("part-type-reads", text, format!("{read} mm"))),
                }
            }
            None => {
                (matches!(path, PISTON | STROKE) && size.is_none()).then(|| text!("part-type-reads-nothing"))
            }
        }
    }

    /// What Solenoids shows under Pneumatics, not typed (doc 07 §5.14 rule 4): the solenoids the valve's pieces give,
    /// else those the part holds, joined (`14, 12`); `None` for a part of a kind with no solenoids that holds none, and
    /// empty for a valve worked by a lever, a push button or a pilot.
    pub fn solenoids_shown(&self) -> Option<String> {
        let held = || {
            (self.original.sections.fluid.iter())
                .flat_map(|f| f.solenoids.iter().map(|s| s.as_str().to_owned()))
                .collect::<Vec<_>>()
        };
        let solenoids = match self.solenoids_drawn() {
            Some(drawn) => drawn,
            None => held(),
        };
        let valve = matches!(
            self.pneumatic_kind(),
            Some(PneuKind::Valve | PneuKind::TerminalValve)
        );
        (valve || !solenoids.is_empty()).then(|| solenoids.join(", "))
    }

    /// The mode of operation a cylinder's piece draws (doc 07 §5.14 rule 5), as the file spells it, while none is typed:
    /// `double` for a piece with ports A and B, `single` for one with port A alone; `None` where one is typed, or the
    /// part is no cylinder, gripper or drive.
    pub fn acting_drawn(&self) -> Option<&'static str> {
        if !matches!(
            self.pneumatic_kind(),
            Some(PneuKind::Cylinder | PneuKind::Gripper)
        ) || !self.row_text(ACTING).is_none_or(|t| t.trim().is_empty())
        {
            return None;
        }
        ew_derive::part_fields::acting_drawn(&self.of_kind(), &self.fndefs).map(|a| match a {
            ew_schema::CylinderActing::Single => "single",
            _ => "double",
        })
    }

    /// The text of the cell `member` in row `row` of the table Ports.
    fn port_text(&self, row: usize, member: &str) -> Option<&str> {
        self.row_text(&format!("{PORTS}[{row}].{member}")).map(str::trim)
    }

    /// What row `row` of the table Ports is by its texts (doc 11 §2.8 rules 1 and 2), its size as far as it reads.
    fn port_row(&self, row: usize) -> Option<PortEnd> {
        let text = |member: &str| self.port_text(row, member).filter(|t| !t.is_empty());
        let mm = |member: &str| i64::try_from(crate::output::parse_mm(text(member)?)?).ok();
        let word = text("connection").and_then(|w| serde_json::from_value(json!(w)).ok());
        let data = FluidPortData {
            designation: text("designation").unwrap_or("?").parse().ok()?,
            connection: word,
            thread: text("thread").and_then(|t| t.parse().ok()),
            push_in_od: mm("push_in_od").map(Nm),
            barb_id: mm("barb_id").map(Nm),
            position: None,
            qn: None,
            extra: Default::default(),
        };
        Some(PortEnd::read(Some(&data), part_closes(&self.fndefs)))
    }

    /// What row `row` of the table Ports is read as while its Connection is empty, as the file spells it (doc 11 §2.8
    /// rule 25); `None` where it is said, or nothing tells it.
    pub fn port_read_as(&self, row: usize) -> Option<String> {
        let end = self.port_row(row).filter(|e| !e.said)?;
        serde_json::to_value(end.what?).ok()?.as_str().map(str::to_owned)
    }

    /// Whether the cell `member` in row `row` of the table Ports applies: a size a row's Connection does not read does
    /// not, and is shown dimmed without an entry, with what it holds.
    pub fn port_cell_applies(&self, row: usize, member: &str) -> bool {
        if !matches!(member, "thread" | "push_in_od" | "barb_id") {
            return true;
        }
        let end = self.port_row(row).unwrap_or_default();
        !end.said || end.what.as_ref().and_then(port_size_member) == Some(member)
    }

    /// The line under the table Ports for each port that goes into another part's port (doc 11 §2.8 rule 26).
    pub fn ports_that_go_in(&self) -> Vec<crate::Text> {
        let rows = self.table(PORTS).map_or(0, |t| t.rows.len());
        (0..rows)
            .filter_map(|row| {
                let end = self.port_row(row).filter(PortEnd::goes_in)?;
                let name = self.port_text(row, "designation")?;
                Some(if end.what == Some(PortConnection::Stem) {
                    text!("part-port-pushes-in", name)
                } else {
                    text!("part-port-screws-in", name)
                })
            })
            .collect()
    }

    /// Piece `i`, whose ports were `before` ([`fluid_ports`]), has its pins named anew: each row of the table Ports goes
    /// with its port to the new name, with the thread and the flow it holds. Not where another piece draws the old name
    /// still, nor onto a name that has a row of its own.
    pub(crate) fn ports_renamed(&mut self, i: usize, before: &[(String, bool)]) {
        let Some(now) = self.pieces.get(i).map(fluid_ports) else {
            return;
        };
        let others = self.pieces.iter().enumerate().filter(|(k, _)| *k != i);
        let others: Vec<String> = others.flat_map(|(_, p)| fluid_ports(p)).map(|(n, _)| n).collect();
        let renamed: Vec<(&String, &String)> = (before.iter().zip(&now))
            .map(|((old, _), (new, _))| (old, new))
            .filter(|(old, new)| old != new && !others.contains(old))
            .collect();
        let Some(t) = self.tables.iter_mut().find(|t| t.path == PORTS) else {
            return;
        };
        let Some(c) = t.columns.iter().position(|(m, _)| *m == "designation") else {
            return;
        };
        let held: Vec<String> = t.rows.iter().map(|r| r[c].trim().to_owned()).collect();
        for (row, name) in t.rows.iter_mut().zip(&held) {
            let to = renamed.iter().find(|(old, _)| *old == name).map(|(_, new)| *new);
            if let Some(to) = to.filter(|to| !held.contains(to) || renamed.iter().any(|(old, _)| old == to)) {
                to.clone_into(&mut row[c]);
            }
        }
    }

    /// The table Ports begins as the ports the pieces draw (§5.14.1 rule 1), each named in its Port cell, in their
    /// function definitions' order: a valve for a terminal's working ports 2 and 4 alone (1, 3 and 5 are the
    /// terminal's), a valve terminal's 2 and 4 with no position. A drawn port without a row gets one after the row of
    /// the drawn port before it; a row added so that holds nothing but its port goes when no piece draws that port any
    /// more; a row he gave stays. Save writes no row of its port alone.
    pub(crate) fn ports_follow(&mut self) {
        let pieces: &[PieceRow] = if self.drawn_as_pieces() { &self.pieces } else { &[] };
        let inside = pieces
            .iter()
            .any(|p| p.what == ew_schema::starter::FN_VALVE_SOLENOID);
        let mut drawn: Vec<String> = Vec::new();
        if pieces.is_empty() && !self.terminal.kind.is_empty() {
            drawn = vec!["2".to_owned(), "4".to_owned()];
        }
        for p in pieces {
            for (name, working) in fluid_ports(p) {
                if (!inside || working) && !drawn.contains(&name) {
                    drawn.push(name);
                }
            }
        }
        let Some(t) = self.tables.iter_mut().find(|t| t.path == PORTS) else {
            return;
        };
        let Some(c) = t.columns.iter().position(|(m, _)| *m == "designation") else {
            return;
        };
        let bare = |row: &[String]| row.iter().enumerate().all(|(k, x)| k == c || x.trim().is_empty());
        let before = std::mem::replace(&mut self.ports_drawn, drawn.clone());
        let mut k = 0;
        while k < t.rows.len() {
            let gone = t.origin.get(k).copied().flatten().is_none()
                && bare(&t.rows[k])
                && before.contains(&t.rows[k][c])
                && !drawn.contains(&t.rows[k][c]);
            if gone {
                t.rows.remove(k);
                t.origin.remove(k);
            } else {
                k += 1;
            }
        }
        let mut at = 0;
        for name in drawn {
            match t.rows.iter().position(|r| r[c].trim() == name) {
                Some(k) => at = k + 1,
                None => {
                    let mut row = vec![String::new(); t.columns.len()];
                    row[c] = name;
                    t.rows.insert(at, row);
                    t.origin.insert(at, None);
                    at += 1;
                }
            }
        }
    }
}

/// The ports piece `p` draws: its starter function's points of a fluid discipline, each by the name the piece gives
/// that pin, else by the point's designation (§5.14.1 rule 1: a cylinder whose pins are a maker's 1 and 2), and whether
/// it is a valve's working port, by its role.
pub(crate) fn fluid_ports(p: &PieceRow) -> Vec<(String, bool)> {
    crate::output::starter_fndef_by_key(&p.what)
        .map(|d| {
            (d.item.cps.iter().enumerate())
                .filter(|(_, c)| is_fluid(&c.discipline))
                .map(|(k, c)| {
                    let name = (p.pins.get(k).map(|n| n.trim()))
                        .filter(|n| !n.is_empty())
                        .unwrap_or(c.designation.as_str());
                    let working = matches!(
                        c.port_role,
                        Some(FluidPortRole::Working2 | FluidPortRole::Working4)
                    );
                    (name.to_owned(), working)
                })
                .collect()
        })
        .unwrap_or_default()
}

impl Session {
    /// The sheet Choose part…'s New part… opens for the device of function `function` (doc 07 §5.14 rule 11): where a
    /// pneumatic card is for its function's category (rule 2), that card's sheet, with the function as its first piece
    /// and the symbol that draws the device as that piece's symbol, so the part draws the device as it is drawn; a valve
    /// at a terminal's position takes the card Valve for a terminal. `None` for a device of another function, for
    /// which What is it? is asked.
    pub fn new_part_for_function(
        &self,
        function: ew_ids::Uuid,
    ) -> Option<Result<PartSheet, crate::PartDraftError>> {
        let q = self.query();
        let f = q.functions().get(ew_ids::Id::from_uuid(function))?;
        let def = q.fndefs().get(f.def)?;
        let category = &def.item.category;
        let mut kind = PneuKind::of_function(category.0.as_str(), category.1.as_str())?;
        let device = f.device.and_then(|d| q.devices().get(d));
        if kind == PneuKind::Valve && device.is_some_and(|d| d.parent.is_some() && d.position.is_some()) {
            kind = PneuKind::TerminalValve;
        }
        let start = crate::parts::STARTS.iter().find(|s| s.kind == Some(kind))?;
        let mut sheet = match self.start_sheet(start) {
            Ok(sheet) => sheet,
            Err(e) => return Some(Err(e)),
        };
        // A function of the starter's alone is a piece; another keeps the card's first piece.
        if let Some(key) = crate::output::starter_fndef_key(def.item_id.as_uuid()) {
            let _ = self.set_draft_field(&mut sheet, "pieces[0].what", key);
            let symbol = (q.idx().reps_of_function(f.id))
                .find_map(|r| q.reps().get(r).and_then(|r| q.symbols().get(r.symbol)))
                .map(|s| crate::part_pieces::library_address(s));
            if let Some(address) = symbol {
                let _ = self.set_draft_field(&mut sheet, "pieces[0].symbol", &address);
            }
        }
        sheet.messages.clear();
        Some(Ok(sheet))
    }

    /// A cylinder's piston and stroke read from its type (§5.14.3 rules 4 and 5), after the Type or the part number
    /// changed or the part's piece did: on a cylinder alone, each size where it is empty or holds what the type read
    /// before ([`PartSheet::type_read`]), so a size typed otherwise stays; a type that reads nothing empties a size that
    /// held the reading before it, so what stands is that type's reading (rule 4).
    pub(crate) fn read_type(&self, draft: &mut PartSheet) {
        let sizes = CylinderData::sizes_of_type(draft.type_text());
        let before = std::mem::replace(&mut draft.type_read, sizes);
        let part: Part = self.sheet_part(draft);
        if pneumatic_kind(&part, &self.part_fndefs(&self.query(), &part)) != Some(PneuKind::Cylinder) {
            return;
        }
        let nm = |s: Option<(u32, u32)>, path| s.and_then(|s| at(path, s)).map(|v| i128::from(v) * MM);
        for (i, path) in [PISTON, STROKE].into_iter().enumerate() {
            let held = draft.row_text(path).and_then(crate::output::parse_mm);
            if (held.is_none() || (draft.type_filled[i] && held == nm(before, path)))
                && held != nm(sizes, path)
            {
                let read = sizes
                    .and_then(|s| at(path, s))
                    .map(|v| v.to_string())
                    .unwrap_or_default();
                // A size of the usual form reads; a message would stay at its field.
                let _ = self.set_row_text(draft, path, &read);
                draft.type_filled[i] = sizes.is_some();
            }
        }
    }
}
