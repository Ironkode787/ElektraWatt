// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The public contract: the `api_v1_*` views and their columns (ADR-0017 decision 2, doc 17 §6.1).
//!
//! Each view is a plain projection of one internal table `t_<name>` with the same columns; users, rule packs,
//! MCP and the acceptance SQL see only the views. `api_v1` is **Preview** until the 1.0 freeze (ADR-0017
//! amendment 2): within v1 columns are only ever added.
//!
//! **Column conventions** (doc 17 §6.1): `id` is the entity UUID as lowercase text and references are
//! `<entity>_id`; `tag` is the list form of a device tag (`-101F1`, `-X1031:1`) and `tag_full` the complete
//! designation; multilingual text is `<name>` (the neutral text, else the first language) plus `<name>_ml`
//! (the JSON of all languages, read with `ew_ml`); quantities are exact decimal text with a unit column
//! where needed, lengths integer `_nm`; booleans 0/1; enums lowercase text, electrical codes in their printed
//! form (`L+`, `PE`, `DBU`); lists are JSON arrays as text; a value that is not derived yet is `NULL`.

use crate::materialise;

/// The SQLite type of a column.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColType {
    /// `TEXT`.
    Text,
    /// `INTEGER`.
    Integer,
}

impl ColType {
    /// The SQL type name.
    pub fn sql(self) -> &'static str {
        match self {
            ColType::Text => "TEXT",
            ColType::Integer => "INTEGER",
        }
    }
}

/// One column of a view.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Column {
    /// The name.
    pub name: &'static str,
    /// The type.
    pub ty: ColType,
    /// What it holds.
    pub doc: &'static str,
}

/// One public view: its schema, how its table is filled and what of it is a Preview addition.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// The view name (`api_v1_device`).
    pub name: &'static str,
    /// What one row is.
    pub row: &'static str,
    /// The columns, in order.
    pub columns: &'static [Column],
    /// What of the view goes beyond the key columns of doc 17 §6.1.
    pub addition: Addition,
    /// Its table's rows.
    pub(crate) fill: materialise::Fill,
}

/// What of a view goes beyond the key columns of doc 17 §6.1: a Preview addition (ADR-0017 amendment 2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Addition {
    /// Nothing.
    None,
    /// The whole view.
    View,
    /// These columns, in the order the schema lists them.
    Columns(&'static [&'static str]),
}

impl View {
    /// The internal table behind the view (`t_device`).
    pub fn table(&self) -> String {
        format!("t_{}", self.name.trim_start_matches("api_v1_"))
    }
}

const fn t(name: &'static str, doc: &'static str) -> Column {
    Column {
        name,
        ty: ColType::Text,
        doc,
    }
}

const fn i(name: &'static str, doc: &'static str) -> Column {
    Column {
        name,
        ty: ColType::Integer,
        doc,
    }
}

/// `api_v1_meta`.
pub const META: View = View {
    name: "api_v1_meta",
    row: "the projection (one row)",
    columns: &[
        i("rev", "the model revision the projection was built from"),
        i(
            "generation",
            "the store generation the project was opened at; NULL for a model without a store",
        ),
        t("format", "the project format version (\"1\")"),
        t(
            "derivation_profile",
            "the derivation profile version of the project",
        ),
        t(
            "ew_version",
            "the version of the program that built the projection",
        ),
        t("languages", "the project languages, JSON array of BCP 47 tags"),
        t("as_of", "the date of the release context; NULL without one"),
        t(
            "api_status",
            "\"preview\": api_v1 is Preview until the 1.0 freeze (ADR-0017 amendment 2); columns may still be added",
        ),
        t(
            "preview_additions",
            "the views and columns beyond doc 17 §6.1, JSON array of \"view\" or \"view.column\" (PREVIEW_ADDITIONS)",
        ),
    ],
    addition: Addition::Columns(&["api_status", "preview_additions"]),
    fill: materialise::meta,
};

/// `api_v1_page`.
pub const PAGE: View = View {
    name: "api_v1_page",
    row: "page in page order, dividers and generated report pages included",
    columns: &[
        t(
            "id",
            "the page UUID; a divider page has its section's UUID, a generated page its v5 page ID",
        ),
        i("physical_index", "the 0-based position in the page order"),
        t("folio", "the printed folio label (\"101\", \"901.1\")"),
        i("number", "the folio number"),
        t(
            "label",
            "the stored folio label of an authored page (\"101a\"); NULL otherwise",
        ),
        t("section_id", "the section UUID; NULL for front matter"),
        t("kind", "the page type (schematic, section_divider, report, …)"),
        t("title", "the page title (TOC title), neutral text"),
        t("title_ml", "the page title, JSON of all languages"),
        t(
            "description",
            "the title-block description override of the page; NULL without one",
        ),
        i(
            "description_overridden",
            "1 when the page overrides the project description",
        ),
        t(
            "structure_function",
            "the function aspect of the page (\"=P01\"); NULL without one",
        ),
        t(
            "structure_location",
            "the location aspect of the page (\"+J-E-2416\"); NULL without one",
        ),
        t("prev_folio", "the folio of the previous page; NULL on the first"),
        t("next_folio", "the folio of the next page; NULL on the last"),
        i("generated", "1 for a generated report page"),
        t(
            "report_block_id",
            "the report block of a generated page; NULL otherwise",
        ),
    ],
    addition: Addition::Columns(&["number", "section_id", "title_ml"]),
    fill: materialise::pages,
};

/// `api_v1_device`.
pub const DEVICE: View = View {
    name: "api_v1_device",
    row: "device (strips, terminals and cables included)",
    columns: &[
        t("id", "the device UUID"),
        t(
            "tag",
            "the list form of the tag (\"-101F1\", \"-X1031:1\"); NULL for a device without one",
        ),
        t("tag_full", "the full designation (\"=P01+J-E-2416-101F1\")"),
        t("letter", "the letter code of the tag spec"),
        i("counter", "the stored counter; NULL when unnumbered"),
        i("frozen", "1 for a frozen tag"),
        t("kind", "the device kind (psu, terminal, …); NULL without one"),
        t("parent_id", "the parent device; NULL without one"),
        t(
            "structure_function",
            "the function aspect of the device (\"=P01\"); NULL without one",
        ),
        t(
            "structure_location",
            "the location aspect of the device (\"+J-E-2416\"); NULL without one",
        ),
        t(
            "function_text",
            "the function text, neutral text; NULL when empty",
        ),
        t(
            "function_text_ml",
            "the function text, JSON of all languages; NULL when empty",
        ),
        t("process_tag", "the process tag; NULL without one"),
        t(
            "state",
            "the lifecycle state as authored (used, spare, reserved, not_fitted)",
        ),
        t(
            "main_page_id",
            "the page of the main representation; NULL when not drawn",
        ),
        t(
            "main_folio",
            "the folio of the main representation; NULL when not drawn",
        ),
        t(
            "main_cell",
            "the frame cell of the main representation (\"B8\"); NULL without one",
        ),
        i("has_part", "1 when the device has a part"),
        t(
            "manufacturer",
            "the manufacturer of the main part; NULL without a part",
        ),
        t(
            "part_number",
            "the part number of the main part; NULL without a part",
        ),
        t(
            "tech_data",
            "the technical data as printed (\"6 A, C\"); NULL without any",
        ),
        t(
            "aspects",
            "the typed aspects, JSON array (\"strip\", \"terminal\", \"cable\")",
        ),
        i(
            "placed",
            "1 when placed in a panel layout; NULL until panel layout is derived (1.0)",
        ),
    ],
    addition: Addition::Columns(&["function_text_ml"]),
    fill: materialise::devices,
};

/// `api_v1_function`.
pub const FUNCTION: View = View {
    name: "api_v1_function",
    row: "function (interruption points included)",
    columns: &[
        t("id", "the function UUID"),
        t("device_id", "the device; NULL for an interruption point"),
        t(
            "device_tag",
            "the list form of the device's tag; NULL without a device",
        ),
        t("role", "main or aux"),
        t("kind", "normal, ip or black_box"),
        t("ip_name", "the name of an interruption point; NULL otherwise"),
        t("fndef", "the name of the function definition"),
        t(
            "category",
            "the category of the function definition; NULL without one",
        ),
        t(
            "page_id",
            "the page of its first representation in page order; NULL when not drawn",
        ),
        t("folio", "the folio of that representation; NULL when not drawn"),
        t("cell", "the frame cell of that representation; NULL without one"),
        t(
            "xref_text",
            "the printed cross-reference of that representation; NULL without one",
        ),
    ],
    addition: Addition::Columns(&["ip_name"]),
    fill: materialise::functions,
};

/// `api_v1_wire`.
pub const WIRE: View = View {
    name: "api_v1_wire",
    row: "physical wire or terminal bridge (doc 08 §3.8, §6.5)",
    columns: &[
        t(
            "id",
            "the wire UUID (its carrier connection); for a bridge the strip UUID and group (\"<uuid>/bridge/<n>\")",
        ),
        i(
            "seq",
            "the order of the wire list: wires in the numbering order of FR-NUM-028 (doc 08 §5.2), then bridges by label",
        ),
        t(
            "number",
            "the printed wire number (\"101.1\", `wire_numbers`; NULL for a cable core); a bridge's label \"BR1\"",
        ),
        t("kind", "wire or bridge"),
        t("from_end", "device, external or open"),
        t(
            "from_device_id",
            "the device at the From end; NULL for an external or open end",
        ),
        t("from_tag", "the list form of that device's tag"),
        t("from_cp", "the CP designation at the From end"),
        i(
            "from_level",
            "the terminal level at the From end; NULL without one",
        ),
        t(
            "from_clamp",
            "the terminal clamp at the From end (\"a\"); NULL without one",
        ),
        i(
            "from_side",
            "the terminal side at the From end (1 or 2); NULL without one",
        ),
        t(
            "from_ip",
            "the interruption point an external or open end ends at; NULL for a device end",
        ),
        t("to_end", "device, external or open"),
        t(
            "to_device_id",
            "the device at the To end; NULL for an external or open end",
        ),
        t("to_tag", "the list form of that device's tag"),
        t("to_cp", "the CP designation at the To end"),
        i("to_level", "the terminal level at the To end; NULL without one"),
        t("to_clamp", "the terminal clamp at the To end; NULL without one"),
        i(
            "to_side",
            "the terminal side at the To end (1 or 2); NULL without one",
        ),
        t(
            "to_ip",
            "the interruption point an external or open end ends at; NULL for a device end",
        ),
        t("potential_id", "the potential; NULL for a bond wire"),
        t(
            "potential_name",
            "the potential's name; \"A ⇄ B\" for a bond wire",
        ),
        t(
            "csa",
            "the effective cross-section, exact decimal text; an AWG gauge as printed (18, 2/0)",
        ),
        t("csa_unit", "mm², AWG or kcmil"),
        t("colour", "the effective colour as printed (\"DBU\", \"GNYE\")"),
        t(
            "colour_iec",
            "the colour when every code is an IEC 60757 code; NULL otherwise",
        ),
        t("wire_part", "the part number of the wire part; NULL without one"),
        i(
            "length_nm",
            "the wire's length as the wire list prints it (a stale one after its ≈); NULL for a core and a wire without one",
        ),
        t(
            "length_source",
            "where the length comes from: typed, cable, routed, stale, missing, site for a field wire without a length of a cabinet Route has laid, or not laid for a wire that goes to a device that is not fitted",
        ),
        t("cable_id", "the cable of a core wire; NULL otherwise"),
        t("cable_tag", "the list form of that cable's tag"),
        t("core", "the core name of a core wire (\"BN\")"),
        t("conductor_id", "the conductor of a core wire"),
        t("bond_id", "the bond a bond wire realises; NULL otherwise"),
        t(
            "ips",
            "the interruption points the wire passes, JSON array of names in path order",
        ),
        t(
            "junction_id",
            "the first junction the wire passes (doc 08 §3.2); NULL otherwise",
        ),
        t(
            "junction_style",
            "that junction's style: dot or bevel (\"junction\" for a newer style); NULL without a junction",
        ),
        t(
            "junction_wiring",
            "its effective wiring: star or chain (the style's default when unset); NULL without a junction",
        ),
        t(
            "junction_cell",
            "its folio and frame cell (\"101-C11\"; the folio alone outside the drawing area); NULL without a junction",
        ),
        t(
            "junction_cps",
            "star: the entering CP; chain: the wire's ends shared with another wire of the junction; JSON array of CP texts (\"F55:2\", \"-102G1:−#1\": `#n` where printed designations repeat)",
        ),
        t(
            "chain_cps",
            "the wire's ends on a CP that two or more drawn connections touch (a daisy chain, FR-CON-006), JSON array of CP texts",
        ),
        t(
            "bridge_kind",
            "plug-in, saddle, wire or inter-level for a bridge; NULL for a wire",
        ),
        t(
            "pages",
            "the folios of the wire's pages in page order, JSON array",
        ),
        t(
            "csa_source",
            "where the cross-section comes from: cdp, core, rule, bond, potential, built-in",
        ),
        t(
            "colour_source",
            "where the colour comes from: cdp, core, rule, potential, built-in",
        ),
        t("prov_csa", "the provenance of the cross-section in words"),
        t("prov_colour", "the provenance of the colour in words"),
    ],
    addition: Addition::Columns(&[
        "seq",
        "from_end",
        "from_side",
        "from_ip",
        "to_end",
        "to_side",
        "to_ip",
        "conductor_id",
        "bond_id",
        "ips",
        "junction_id",
        "junction_style",
        "junction_wiring",
        "junction_cell",
        "junction_cps",
        "chain_cps",
        "bridge_kind",
        "csa_source",
        "colour_source",
    ]),
    fill: materialise::wire_rows,
};

/// `api_v1_terminal`.
pub const TERMINAL: View = View {
    name: "api_v1_terminal",
    row: "terminal",
    columns: &[
        t("id", "the terminal device UUID"),
        t("tag", "the list form of the terminal's tag (\"-X1031:1\")"),
        t("strip_id", "the strip"),
        t("strip_tag", "the list form of the strip's tag (\"-X1031\")"),
        t("designation", "the terminal designation (\"1\", \"PE\")"),
        t("printed", "the designation as printed on the terminal marker"),
        i("seq", "the position on the strip"),
        t(
            "function_text",
            "the terminal's function text (\"1+\"); NULL when empty",
        ),
        t(
            "strip_group",
            "the caption of the strip group holding the terminal (\"Pneumatics\"); NULL outside a group",
        ),
        t(
            "part_number",
            "the part number of the terminal's part; NULL without one",
        ),
        i("levels", "the number of levels"),
        t(
            "potential_id",
            "the potential of its first connected CP; NULL without one",
        ),
        t("potential_name", "that potential's name"),
        t(
            "potential_type",
            "that potential's type (\"L+\", \"PE\"); NULL without one",
        ),
        t(
            "state",
            "spare, reserved or not fitted as authored, else used (wired or bridged) or unused",
        ),
        t(
            "bridge",
            "the label of the bridge the terminal belongs to (\"BR1\"; of a block bridged on more levels each, \"BR1, BR2\"); NULL without one",
        ),
        i("rail_bonded", "1 when the terminal is bonded to the rail"),
        t(
            "page_id",
            "the page of its main representation; NULL when not drawn",
        ),
        t(
            "cell",
            "the frame cell of its main representation; NULL without one",
        ),
    ],
    addition: Addition::Columns(&["tag", "function_text", "strip_group", "bridge"]),
    fill: materialise::terminals,
};

/// `api_v1_cable`.
pub const CABLE: View = View {
    name: "api_v1_cable",
    row: "cable",
    columns: &[
        t("id", "the cable device UUID"),
        t("tag", "the list form of the cable's tag (\"-106W1\")"),
        t("tag_full", "the full designation"),
        t(
            "part_number",
            "the part number of the cable's part; NULL without one",
        ),
        i("cores", "the number of conductors"),
        i("length_nm", "the manual length; NULL otherwise"),
        t("length_source", "manual, part or missing"),
        t(
            "from_location",
            "the location aspect of end A; NULL until derived",
        ),
        t("to_location", "the location aspect of end B; NULL until derived"),
        t(
            "end_a",
            "the devices at the From ends of its cores, a terminal standing for its strip, and of its bus line's first port (its external point by name), JSON array in natural order",
        ),
        t(
            "end_b",
            "the devices at the To ends of its cores, JSON array in natural order",
        ),
        i("external_end", "1 when a core wire ends at an external point"),
        i("shield", "1 when the cable has a shield conductor"),
        t(
            "pages",
            "the folios of the cable's representations in page order, JSON array",
        ),
    ],
    addition: Addition::Columns(&["tag_full", "end_a", "end_b"]),
    fill: materialise::cables,
};

/// `api_v1_conductor`.
pub const CONDUCTOR: View = View {
    name: "api_v1_conductor",
    row: "conductor of a cable",
    columns: &[
        t("id", "the conductor UUID"),
        t("cable_id", "the cable"),
        t("cable_tag", "the list form of the cable's tag"),
        t("core", "the core name (\"BN\", \"1\", \"SH\")"),
        i("pair", "the pair number; NULL without one"),
        t("colour", "the conductor's colour as printed; NULL without one"),
        t(
            "colour_iec",
            "the colour when every code is an IEC 60757 code; NULL otherwise",
        ),
        t(
            "csa",
            "the conductor's cross-section, exact decimal text; an AWG gauge as printed (18, 2/0); NULL without one",
        ),
        t("csa_unit", "mm², AWG or kcmil; NULL without a cross-section"),
        i("shield", "1 for a shield conductor"),
        t(
            "wire_id",
            "the physical wire running over the core; NULL without one",
        ),
        t(
            "bus_end_a",
            "a core of a bus cable over which no wire runs: the pin its bus line's first port gives it, else that port (\"-101A1:DP\"); NULL otherwise",
        ),
        t(
            "bus_end_b",
            "the same at the bus line's second end; NULL otherwise",
        ),
    ],
    addition: Addition::Columns(&["pair", "csa_unit"]),
    fill: materialise::conductors,
};

/// `api_v1_potential`.
pub const POTENTIAL: View = View {
    name: "api_v1_potential",
    row: "potential (doc 08 §3)",
    columns: &[
        t(
            "id",
            "the potential ID: its minimum definition UUID, else its minimum member CP ID",
        ),
        t("name", "the canonical name"),
        t(
            "aliases",
            "the other interruption-point names on the potential, JSON array in natural order",
        ),
        t(
            "ptype",
            "the potential's own type (\"L+\", \"M\", \"PE\"); NULL without one",
        ),
        t(
            "voltage",
            "the potential's own voltage in V, exact decimal text; NULL without one",
        ),
        t("ac_dc", "ac or dc; NULL without one"),
        t(
            "circuit_class",
            "mains, control, analogue, bus or PE; NULL without one",
        ),
        t(
            "colour",
            "the profile's default colour for the potential: the effective colour of its first wire that takes it from the profile or a definition",
        ),
        t(
            "colour_iec",
            "that colour when every code is an IEC 60757 code; NULL otherwise",
        ),
        t(
            "default_csa",
            "the profile's default cross-section, exact decimal text; an AWG gauge as printed (18, 2/0)",
        ),
        t("default_csa_unit", "mm², AWG or kcmil"),
        i("switched", "1 when functionally switched (doc 08 §3.6)"),
        t(
            "protected_by_device_id",
            "the device of the nearest upstream protective function; behind a device whose inside is not known, that of its largest feeder; NULL without one",
        ),
        t("protected_by_tag", "that device's tag"),
        t(
            "protected_by_cp",
            "the CP of the protective function on this potential's side (\"Out1\"), when it is the direct upstream pair; NULL otherwise",
        ),
        t(
            "bond_ids",
            "the bonds joining this potential to another, JSON array of UUIDs",
        ),
        t(
            "bus_cable_ids",
            "the cables of the potential's bus lines (`Bus` connections with a cable, FR-CBL-008), JSON array of UUIDs; a bus line takes its colour and size from them (the potential overview prints \"(cable)\")",
        ),
        i(
            "member_count",
            "device CPs (a terminal once) and external points on the potential",
        ),
        t(
            "pages",
            "the folios of its wires' pages in page order, JSON array",
        ),
    ],
    addition: Addition::Columns(&["colour_iec", "default_csa_unit", "bus_cable_ids"]),
    fill: materialise::potentials,
};

/// `api_v1_bond`.
pub const BOND: View = View {
    name: "api_v1_bond",
    row: "bond between two potentials (doc 08 §3.7)",
    columns: &[
        t("id", "the bond UUID"),
        t("label", "the bond's number in the potential overview (B1, B2, …)"),
        t("kind", "the bond kind (pelv_0v_pe, …)"),
        t("a_potential_id", "the potential at end a"),
        t("a_potential_name", "its name"),
        t("b_potential_id", "the potential at end b"),
        t("b_potential_name", "its name"),
        t(
            "wire_id",
            "the physical wire realising the bond; NULL without one",
        ),
        t(
            "names",
            "the interruption-point names on the bond path, JSON array in natural order",
        ),
        t(
            "pages",
            "the folios of the bond wire's pages in page order, JSON array",
        ),
    ],
    addition: Addition::View,
    fill: materialise::bonds,
};

/// The columns of both BOM views, then the extra columns of one.
macro_rules! bom_columns {
    ($($extra:expr),* $(,)?) => {
        &[
    i("position", "the 1-based position within its group"),
    i("configured", "1 for a configured product (printed A1, A2, …)"),
    t("part_id", "the part copy"),
    t("variant", "the variant key; NULL without one"),
    t("manufacturer", "the manufacturer as printed"),
    t(
        "part_number",
        "the part number (the order code for a configured product)",
    ),
    t("type", "the type designation; NULL without one"),
    t("description", "the part description, neutral text"),
    t("description_ml", "the part description, JSON of all languages"),
    t("quantity", "the summed quantity, exact decimal text"),
    t("unit", "the order unit"),
    t(
        "tags",
        "the devices with this part, JSON array of list-form tags in natural order",
    ),
    t(
        "folios",
        "the folios of those devices' main representations, JSON array in page order",
    ),
            $($extra,)*
        ]
    };
}

/// `api_v1_bom_component`.
pub const BOM_COMPONENT: View = View {
    name: "api_v1_bom_component",
    row: "bill-of-materials row in component mode, in list order",
    columns: bom_columns!(),
    addition: Addition::Columns(&["configured", "variant", "description_ml"]),
    fill: materialise::bom_component,
};

/// `api_v1_bom_assembly`.
pub const BOM_ASSEMBLY: View = View {
    name: "api_v1_bom_assembly",
    row: "bill-of-materials row in assembly mode, in list order",
    columns: bom_columns!(
        t(
            "assembly_tag",
            "the list-form tag of the configured product's head device when the row has exactly one; NULL otherwise (not derived for several heads yet)",
        ),
        i(
            "level",
            "the level in the assembly tree; NULL until assembly levels are derived"
        ),
    ),
    addition: Addition::Columns(&["configured", "variant", "description_ml"]),
    fill: materialise::bom_assembly,
};

/// `api_v1_message`.
pub const MESSAGE: View = View {
    name: "api_v1_message",
    row: "finding of the projection's check run (open and waived)",
    columns: &[
        t(
            "fingerprint",
            "the 128-bit fingerprint, 32 lowercase hex digits (FR-CHK-044)",
        ),
        t("rule", "the rule ID (\"EW-CORE-033\")"),
        t("pack", "the rule pack"),
        t("pack_version", "the pack version; NULL until packs are versioned"),
        t(
            "severity",
            "info, warning or error (the scheme's effective severity)",
        ),
        t("mode", "the check mode of the run (release, online)"),
        t("state", "open or waived"),
        t(
            "target_ids",
            "the target records, JSON array of UUIDs, the primary target first",
        ),
        t("target_tags", "the subject as printed (a derived tag or a name)"),
        t("page_id", "the page the finding is shown on; NULL without one"),
        t("cell", "the frame cell; NULL until findings carry a position"),
        t("message", "the message in English"),
        t(
            "args",
            "the discriminator that tells findings over the same targets apart",
        ),
        t("waiver_id", "the waiver of a waived finding; NULL otherwise"),
    ],
    addition: Addition::None,
    fill: materialise::messages,
};

/// `api_v1_plc_channel` (doc 17 §6.1, 1.0): one row per channel of every station, the `io_list` columns of doc 10 §5
/// plus the IDs and the address source; the CPU, the bus address, the passed terminals and the F-address come last,
/// so the earlier columns keep their places.
pub const PLC_CHANNEL: View = View {
    name: "api_v1_plc_channel",
    row: "channel",
    columns: &[
        t("id", "the channel UUID"),
        t("station_id", "the station device"),
        t("module_id", "the module device"),
        t(
            "target_id",
            "the target function (manual, bound or traced); NULL without one",
        ),
        t(
            "address_source",
            "the channel's address specification: `auto`, `manual`, `excluded` or `tbd`",
        ),
        t("config_project", "the configuration project's name"),
        t("station", "the list form of the station's tag"),
        t(
            "slot",
            "the module's slot (`n`, `rack.slot`, `rack.slot.subslot`)",
        ),
        t("module", "the list form of the module's tag"),
        t("part_number", "the module part's number; NULL without one"),
        i("channel", "the channel number"),
        t("designation", "the determined designation; NULL without one"),
        t("kind", "the channel kind (`DI`, `DO`, …)"),
        t(
            "address",
            "the address as the drawing prints it (`Q0.1`, `TBD`); NULL when excluded or unresolved",
        ),
        t(
            "symbol",
            "the determined symbol (manual or the template's); NULL without one",
        ),
        t("data_type", "the data type of the PLC tag; NULL without one"),
        t("comment", "the PLC comment; NULL when empty"),
        t(
            "function_text",
            "the function text (the target's, else the tracked process tag); NULL without one",
        ),
        t("process_tag", "the tracked process tag; NULL without one"),
        t(
            "target",
            "the list form of the target device's tag; NULL without one",
        ),
        t(
            "target_pin",
            "the designation of the target's CP; NULL without one",
        ),
        t("signal_range", "the signal range; NULL without one"),
        t(
            "state",
            "the effective state: `used`, `spare`, `reserved`, `deactivated`, `not fitted`, `TBD`",
        ),
        t(
            "cpu",
            "the list form of the configuration project's CPU tag; NULL without one",
        ),
        t(
            "bus_address",
            "the station's bus address (`TBD`, `3`, `cpx-1 192.168.0.10`): its first bus port with one; NULL without",
        ),
        t(
            "passed_terminals",
            "the terminals the traced signal passes on its way to the target, as a JSON array of their tags",
        ),
        i(
            "f_address",
            "the module's F-destination address (PROFIsafe); NULL without one",
        ),
    ],
    addition: Addition::None,
    fill: materialise::plc_channels,
};

/// `api_v1_fluid_line` (doc 11 §8.3): one physical tube.
pub const FLUID_LINE: View = View {
    name: "api_v1_fluid_line",
    row: "physical tube (doc 11 §5.1)",
    columns: &[
        t("id", "the tube UUID: its target-side connection, else its lowest"),
        t("tag", "the line tag (\"203.1\"); NULL without a tag scheme"),
        t("line_kind", "working, pilot, exhaust, drain or flexible"),
        t(
            "from_device_id",
            "the device at the from end (a valve's working port, else end a); NULL at a tee",
        ),
        t("from_tag", "its tag"),
        t("from_port", "the port designation"),
        t("from_role", "the port role (supply1, working2, consumer, …)"),
        t("to_device_id", "the device at the to end; NULL at a tee"),
        t("to_tag", "its tag"),
        t("to_port", "the port designation"),
        t("to_role", "the port role"),
        t("fluid_net_id", "the fluid net (its minimum member CP)"),
        t(
            "medium",
            "the effective medium of the net, as printed; NULL without one",
        ),
        i("od_nm", "the effective outer diameter; NULL without one"),
        i("id_nm", "the effective inner diameter; NULL without one"),
        t("material", "the effective material (PU, PA, …); NULL without one"),
        t("colour", "the effective colour; NULL without one"),
        t(
            "tube_part",
            "the part number of the effective tube part; NULL without one",
        ),
        t(
            "p_rating",
            "the effective pressure rating in bar, exact decimal text; NULL without one",
        ),
        i(
            "length_nm",
            "the summed manual length, else the estimate of its two ends' locations (Fluid settings…); NULL without either",
        ),
        t("length_source", "manual, estimate or missing"),
        t(
            "fitting_a",
            "the part number of the fitting at the from end; NULL without one",
        ),
        t(
            "fitting_b",
            "the part number of the fitting at the to end; NULL without one",
        ),
        t(
            "from_location",
            "the location aspect of the from end's device; NULL without one",
        ),
        t(
            "to_location",
            "the location aspect of the to end's device; NULL without one",
        ),
        t(
            "page_id",
            "the page of the tube's own connection; NULL without one",
        ),
        t("cell", "always NULL: a tube has no frame cell yet"),
        t(
            "prov_tube",
            "the source of each effective value, JSON object (project, medium, part, override)",
        ),
    ],
    addition: Addition::None,
    fill: materialise::fluid_lines,
};

/// `api_v1_valve_position` (doc 11 §8.3): one position of a valve module.
pub const VALVE_POSITION: View = View {
    name: "api_v1_valve_position",
    row: "valve position of a module",
    columns: &[
        t("module_id", "the module (sub-base) UUID"),
        t("module_tag", "its tag"),
        i("position", "the position, 1-based"),
        t("occupancy", "valve, blank or empty"),
        t("valve_id", "the valve or blanking plate; NULL when empty"),
        t("valve_tag", "its tag"),
        t("valve_part", "its part number"),
        t("solenoids", "the solenoids its part declares, JSON array"),
        t("channel_ids", "the channels bound to its coils, JSON array"),
        t(
            "addresses",
            "the printed addresses (\"Q0.1\"); NULL without a binding",
        ),
        t(
            "function_text",
            "the valve's manual function text; NULL without one",
        ),
        t("process_tag", "the tracked process tag; NULL without one"),
        t("target_id", "the tracked target; NULL without one"),
        t("target_tag", "its tag"),
        t("state", "used, spare, reserved or not_fitted; NULL when empty"),
    ],
    addition: Addition::None,
    fill: materialise::valve_positions,
};

/// `api_v1_medium` (doc 11 §8.3): one project medium.
pub const MEDIUM: View = View {
    name: "api_v1_medium",
    row: "project medium",
    columns: &[
        t("id", "the medium UUID"),
        t("name", "its name in the project's source language"),
        t("code", "the ISO 1219-2 medium letter; NULL without one"),
        t("discipline", "pneumatic, vacuum or hydraulic"),
        t("p_nom", "the nominal pressure in bar, exact decimal text"),
        t("quality", "the ISO 8573-1 quality class; NULL without one"),
        t("source_cps", "its definition points as DT:port, JSON array"),
        i(
            "consumer_count",
            "the devices whose port 1 lies in a net carrying it",
        ),
        t(
            "default_tube",
            "its default tube as printed (\"PU 6×4 BU\"); NULL without one",
        ),
    ],
    addition: Addition::None,
    fill: materialise::media,
};

/// Every public view, in name order.
pub const VIEWS: [View; 17] = [
    BOM_ASSEMBLY,
    BOM_COMPONENT,
    BOND,
    CABLE,
    CONDUCTOR,
    DEVICE,
    FLUID_LINE,
    FUNCTION,
    MEDIUM,
    MESSAGE,
    META,
    PAGE,
    PLC_CHANNEL,
    POTENTIAL,
    TERMINAL,
    VALVE_POSITION,
    WIRE,
];

/// The DDL of the projection: one `t_*` table and one `api_v1_*` view per [`View`].
pub(crate) fn ddl() -> String {
    let mut sql = String::new();
    for v in VIEWS {
        let cols: Vec<String> = v
            .columns
            .iter()
            .map(|c| format!("{} {}", c.name, c.ty.sql()))
            .collect();
        sql.push_str(&format!("CREATE TABLE {} ({});\n", v.table(), cols.join(", ")));
        let names: Vec<&str> = v.columns.iter().map(|c| c.name).collect();
        sql.push_str(&format!(
            "CREATE VIEW {} AS SELECT {} FROM {};\n",
            v.name,
            names.join(", "),
            v.table()
        ));
    }
    sql
}

/// The status of the contract: `api_v1` is Preview until the 1.0 freeze (ADR-0017 amendment 2).
pub const API_STATUS: &str = "preview";

/// The Preview additions of every view ([`View::addition`]) as `view` and `view.column` names, views in name order.
pub fn preview_additions() -> Vec<String> {
    VIEWS
        .iter()
        .flat_map(|v| match v.addition {
            Addition::None => Vec::new(),
            Addition::View => vec![v.name.to_owned()],
            Addition::Columns(cols) => cols.iter().map(|c| format!("{}.{c}", v.name)).collect(),
        })
        .collect()
}

impl View {
    /// Whether the whole view, or its column `column`, is a Preview addition.
    pub fn is_addition(&self, column: Option<&str>) -> bool {
        match (self.addition, column) {
            (Addition::None, _) => false,
            (Addition::View, _) => true,
            (Addition::Columns(_), None) => false,
            (Addition::Columns(cols), Some(c)) => cols.contains(&c),
        }
    }
}

/// The schema as text, one block per view (`ew sql schema`): the Preview status first, then every view with
/// its columns; the additions beyond doc 17 §6.1 are marked `[preview addition]`.
pub fn schema_text() -> String {
    let mut out = String::from(
        "api_v1 is Preview until the 1.0 freeze (ADR-0017 amendment 2): views and columns may still be added; \
         within v1 none is removed, renamed or retyped. Entries marked [preview addition] go beyond the \
         documented key columns (doc 17 §6.1).\n\n",
    );
    for v in VIEWS {
        let mark = if v.is_addition(None) {
            " [preview addition]"
        } else {
            ""
        };
        out.push_str(&format!("{} — one row per {}{mark}\n", v.name, v.row));
        for c in v.columns {
            let mark = if v.is_addition(Some(c.name)) && !v.is_addition(None) {
                " [preview addition]"
            } else {
                ""
            };
            out.push_str(&format!("  {:<24} {:<8} {}{mark}\n", c.name, c.ty.sql(), c.doc));
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_are_sorted_unique_and_columns_unique() {
        let names: Vec<&str> = VIEWS.iter().map(|v| v.name).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(names, sorted);
        for v in VIEWS {
            assert!(v.name.starts_with("api_v1_"));
            let mut cols: Vec<&str> = v.columns.iter().map(|c| c.name).collect();
            cols.sort_unstable();
            let n = cols.len();
            cols.dedup();
            assert_eq!(cols.len(), n, "duplicate column in {}", v.name);
        }
    }

    #[test]
    fn every_preview_addition_exists_and_the_schema_text_marks_it() {
        for v in VIEWS {
            if let Addition::Columns(cols) = v.addition {
                for c in cols {
                    assert!(v.columns.iter().any(|x| x.name == *c), "{}.{c}", v.name);
                }
            }
        }
        let text = schema_text();
        assert!(text.starts_with("api_v1 is Preview until the 1.0 freeze"));
        assert!(text.contains(
            "api_v1_bond — one row per bond between two potentials (doc 08 §3.7) [preview addition]"
        ));
        assert!(
            text.lines()
                .any(|l| l.trim_start().starts_with("seq ") && l.ends_with("[preview addition]"))
        );
        assert!(preview_additions().contains(&"api_v1_wire.csa_source".to_owned()));
        assert!(preview_additions().contains(&"api_v1_bond".to_owned()));
    }

    #[test]
    fn the_mvp_views_of_fr_ext_007_exist() {
        for name in [
            "api_v1_device",
            "api_v1_function",
            "api_v1_page",
            "api_v1_wire",
            "api_v1_terminal",
            "api_v1_cable",
            "api_v1_conductor",
            "api_v1_potential",
            "api_v1_bom_component",
            "api_v1_bom_assembly",
            "api_v1_message",
        ] {
            assert!(VIEWS.iter().any(|v| v.name == name), "{name}");
        }
    }
}
