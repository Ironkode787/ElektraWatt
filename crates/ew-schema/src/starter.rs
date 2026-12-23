// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The names of the starter content that code refers to: the system library `ew-starter` that ships under `content/`
//! (its symbols, function definitions and forms), the version requirement of a reference to one of its items, and
//! every key a program names. ew-library's content audit finds each of them in the shipped content.

use ew_ids::Uuid;

/// The ID of the system library `ew-starter`: the `library_id` of every starter document under `content/symbols`,
/// `content/symbols/qet10`, `content/fndefs` and `content/forms`. A starter item's ID is `v5(LIBRARY, meta.key)`
/// ([`ew_ids::v5::library_item_id`]) and its copy ID `ew_ids::v5::lib_copy_id(LIBRARY, item)` (doc 05 §13.2).
pub const LIBRARY: Uuid = Uuid::from_u128(0x7202fd8b_1024_4bf1_9e99_670772eaa589);

/// The key of the shipped system library of starter parts, `content/libraries/ew-starter-parts.ewlib`.
pub const PARTS_KEY: &str = "ew-starter-parts";

/// The ID of the system library of starter parts: `v5(LIBRARY, PARTS_KEY)`. A starter part is never changed; a
/// person makes his own from it (doc 07 §5.8).
pub fn parts_library() -> Uuid {
    ew_ids::v5::imported_id::<()>(LIBRARY, PARTS_KEY).as_uuid()
}

/// The item ID of the manufacturer record "Generic" of the starter parts, the maker of every generic starter part
/// (`v5(parts_library(), "manufacturer:Generic")`). It names no maker: the sheet and print leave it out of a part's
/// maker slot, where the chooser and the tables keep the word.
pub const GENERIC_MANUFACTURER: Uuid = Uuid::from_u128(0xf4260253_4a2b_5c11_a3d6_b01e2aa5efe6);

/// The `version_req` of a reference to a starter function definition, which are version `0.1`.
pub const VERSION_REQ: &str = "^0.1";

/// The suffix of a starter symbol's QElectroTech edition, drawn on QElectroTech's 10 px grid
/// (`ew.gen.blackbox@qet10`).
pub const QET10_EDITION: &str = "@qet10";

/// The starter symbol `key` for a page of the connection grid `grid`: its QElectroTech edition ([`QET10_EDITION`]) on
/// the QET 10 px grid, else `key` itself.
pub fn for_grid(key: &str, grid: ew_units::Grid) -> String {
    if grid == ew_units::Grid::QET_10PX {
        format!("{key}{QET10_EDITION}")
    } else {
        key.to_owned()
    }
}

/// The starter key that the symbol key `key` is an edition of: `key` up to its first `@` (`ew.gen.wire-marker@qet10`
/// and `ew.gen.wire-marker@grid-5-1` are editions of `ew.gen.wire-marker`).
pub fn edition_of(key: &str) -> &str {
    key.split('@').next().unwrap_or(key)
}

/// The starter form `form` stands for (doc 09 §3.9): the key of the starter form it is or was made from. A copy keeps
/// its item's `meta.key` when the first change forks a starter, when a page or a frame is given a copy of its own and in a
/// template's forms made so, so a copy made from a starter stands for that starter. `None` for a form of no starter
/// (a QElectroTech diagram's frame, a key of no starter).
pub fn form_stands_for(form: &crate::FormDef) -> Option<&'static str> {
    let key = form.meta.key.as_ref()?.as_str();
    KEYS.iter().copied().find(|k| *k == key)
}

/// Declares each key as a constant and [`KEYS`] as the list of them all.
macro_rules! keys {
    ($($(#[doc = $doc:literal])* $name:ident = $key:literal;)*) => {
        $($(#[doc = $doc])* pub const $name: &str = $key;)*

        /// Every key of this module, which the content audit finds in the shipped content.
        pub const KEYS: &[&str] = &[$($name),*];
    };
}

keys! {
    /// The function definition of a terminal.
    FN_TERMINAL = "ew.fn.terminal";
    /// The function definition of a PE terminal.
    FN_TERMINAL_PE = "ew.fn.terminal-pe";
    /// The function definition of a normally open contact: what a main pole of a contactor or a switch is drawn as.
    FN_CONTACT_NO = "ew.fn.contact-no";
    /// EW's generic black box: the function of a part's pins that no other definition maps.
    FN_BLACKBOX = "ew.fn.blackbox";
    /// The interruption point's function definition, which QElectroTech's `next_report` and `previous_report`
    /// elements reference instead of a generated one (doc 07 §2.3, doc 14 §4.3). `ew.gen.ip` is the key of the
    /// interruption point's *symbol*, never of a function definition.
    FN_IP = "ew.fn.ip";
    /// The function definition of the program's own graphics (a junction, a cable mark, the bus symbol).
    FN_GRAPHIC = "ew.fn.graphic";
    /// The coil of a valve on its own, its pins wired (A1, A2): what a new valve's coil piece is (doc 07 §5.14 rule 4).
    FN_VALVE_COIL = "ew.fn.valve-coil";
    /// The solenoid inside a valve on a valve terminal, driven through the terminal (its point not physical).
    FN_VALVE_SOLENOID = "ew.fn.valve-solenoid";
    /// The black box's symbol.
    GEN_BLACKBOX = "ew.gen.blackbox";
    /// The black box's symbol, QElectroTech edition (what [`for_grid`] names on that grid).
    GEN_BLACKBOX_QET10 = "ew.gen.blackbox@qet10";
    /// The bus symbol: a device on a bus-topology page, whose body and sockets are derived from its part's network
    /// ports (`ew_derive::bus_symbol`, doc 10 §2.7); the copy holds no graphics.
    GEN_BUS = "ew.gen.bus";
    /// The bus symbol, QElectroTech edition (what [`for_grid`] names on that grid).
    GEN_BUS_QET10 = "ew.gen.bus@qet10";
    /// The wide module of an overview.
    OVW_MODULE_WIDE = "ew.ovw.module-wide";
    /// The wide module of an overview, QElectroTech edition (what [`for_grid`] names on that grid).
    OVW_MODULE_WIDE_QET10 = "ew.ovw.module-wide@qet10";
    /// The wire marker's symbol, which the marker tool places.
    GEN_WIRE_MARKER = "ew.gen.wire-marker";
    /// The interruption point's source form: the outgoing arrow.
    GEN_IP = "ew.gen.ip";
    /// The interruption point's target form: the incoming arrow.
    GEN_IP_TARGET = "ew.gen.ip-target";
    /// [`GEN_IP`], QElectroTech edition.
    GEN_IP_QET10 = "ew.gen.ip@qet10";
    /// [`GEN_IP_TARGET`], QElectroTech edition.
    GEN_IP_TARGET_QET10 = "ew.gen.ip-target@qet10";
    /// The fluid line's interruption point, source form (FR-FLU-030).
    ISO_IP = "ew.iso.ip";
    /// The fluid line's interruption point, target form.
    ISO_IP_TARGET = "ew.iso.ip-target";
    /// [`ISO_IP`], QElectroTech edition.
    ISO_IP_QET10 = "ew.iso.ip@qet10";
    /// [`ISO_IP_TARGET`], QElectroTech edition.
    ISO_IP_TARGET_QET10 = "ew.iso.ip-target@qet10";
    /// The frame form of dividers, and of pages without a form.
    NOGRID_FRAME = "ew.frame.qet-a4-landscape-nogrid";
    /// The shipped frame with the column and row grid.
    GRID_FRAME = "ew.frame.qet-a4-landscape-grid";
    /// The shipped cover frame.
    COVER_FRAME = "ew.frame.qet-a4-landscape-cover";
    /// The shipped title block, which the shipped A4 frames name and which reproduces QElectroTech's default
    /// template.
    TITLE_BLOCK = "ew.titleblock.qet-a4";
    /// The shipped A3 frame with the grid, which names the A3 title block.
    A3_GRID_FRAME = "ew.frame.qet-a3-landscape-grid";
}

#[cfg(test)]
mod tests {
    use super::*;

    /// L1-5: the library ID is the decided value. That every starter document carries it, and that every key names
    /// one, is checked by ew-library's content audit, outside this permissive crate.
    #[test]
    fn the_library_is_the_decided_value() {
        assert_eq!(LIBRARY.to_string(), "7202fd8b-1024-4bf1-9e99-670772eaa589");
    }
}
