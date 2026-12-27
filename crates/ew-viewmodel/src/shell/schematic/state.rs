// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The schematic area's state: the fields of the shell that only the files of this folder name.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use ew_api::output::{PotentialOffer, Uuid};

use crate::shell::FormDialog;

/// The fields of the shell that only the schematic area reads and writes (`Areas::schematic`).
#[derive(Default)]
pub(crate) struct State {
    /// The supply form whose marks float on the pointer: what the click takes, and where Escape goes back to.
    pub(in crate::shell::schematic) floating_supply: Option<FormDialog>,
    /// What the notice of a missing supply names, kept for the project and the revision it was read at.
    #[allow(clippy::type_complexity)]
    pub(in crate::shell::schematic) supply_notice: RefCell<Option<((Uuid, u64), Option<(String, usize)>)>>,
    /// The projects whose notice was closed, until the program closes.
    pub(in crate::shell::schematic) supply_notice_closed: BTreeSet<Uuid>,
    /// The reasoned potential of the one selected wire, kept for the revision and the wire it was read for.
    #[allow(clippy::type_complexity)]
    pub(in crate::shell::schematic) offer_cache: RefCell<Option<((u64, Uuid), Option<PotentialOffer>)>>,
    /// The wires whose reasoned potential was declined in this session: it is not offered again.
    pub(in crate::shell::schematic) declined_offers: BTreeSet<Uuid>,
    /// The wires a finding opened the Cable form on (`cable.from_wires`' `wires`), which may lie on several pages, while
    /// that form is open; none for a form on the selection.
    pub(in crate::shell::schematic) form_wires: Option<Vec<Uuid>>,
    /// Whether a person set the tick Pre-assembled of the open Cable form: it no longer follows the type.
    pub(in crate::shell::schematic) tick_set: bool,
    /// The cable parts of the open Cable form's list that no gland can be proposed for, each with the sentence that says
    /// why (`Session::cables_without_gland`): read when the list is made, said under the list while one is chosen.
    pub(in crate::shell::schematic) without_gland: BTreeMap<String, ew_api::Text>,
    /// The connection point the potential shown in Properties was picked at (`potential.show`), with that potential: the
    /// link of Fed from leads to the infeed there.
    pub(in crate::shell::schematic) picked_at: Option<(Uuid, Uuid, u16)>,
    /// The type the open Cable form proposed for a new cable, and why it has that size, said under it while it stands.
    pub(in crate::shell::schematic) size_from: Option<(String, String)>,
    /// The wires of the open Cable form's rows, each with its pin or terminal named SH that is on no PE, said under
    /// Cores while its row has no shield.
    pub(in crate::shell::schematic) shield_ends: Vec<(Uuid, Option<String>)>,
    /// Part numbers of the open Cable form's list that can be chosen but do not fit (`ShieldFree`, `Thinner`,
    /// `NoSize`), so `form_option_heading` separates "Fitting (n)" from "Can be chosen, but do not fit (n)".
    pub(in crate::shell::schematic) cable_other: BTreeSet<String>,
}
