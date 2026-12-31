// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The plan of the Properties pane (doc 16 §6.1): one [`Face`] per kind of thing picked, the one declaration of where
//! each row stands.
//!
//! A face holds the header's icon, its fact line and its actions, its topics and its ordered [`Line`]s. A line names
//! rows (a row key `<kind>/<path>` with the members under it, a row key alone, a category, the fields of one's own)
//! and the tier they stand in: **Key** (always on show, no heading), a **topic** (one line, open or closed; closed,
//! it shows a summary of its values) or **More** (the last topic, closed). The first line that names a row wins; a
//! row no line names stands under More, so a new member or a part's new technical key shows with no edit, and one line
//! promotes it. The internal members ([`is_advanced`]) stand under **Advanced** in every face, shown only while it
//! is on.
//!
//! [`face_of`] chooses the face by the kinds picked; [`lay_out`] lays a sheet out by it, with the topics a person
//! toggled away from their face's default, Advanced and the filter.

use std::collections::BTreeSet;

use super::{
    Category, PropRow, PropertySheet, SheetSection, VisibleRow, filtered, is_derived, row_matches,
    section_title, value_text,
};
use crate::key;
use crate::strings::{self, Key};

/// Where a line puts the rows it names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier {
    /// Always on show, at the head, with no heading.
    Key,
    /// The topic of this id of the face.
    Topic(&'static str),
    /// The last topic, closed by default.
    More,
}

/// What a line names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum At {
    /// The row `<kind>/<path>` and every member under it (`device/parts` names `device/parts[0].qty`); list indices
    /// are written `[]` (`device/parts[].part`), and a bus port's section is named by its kind (`function/…`).
    Row(&'static str),
    /// The row `<kind>/<path>` alone, not its members.
    Only(&'static str),
    /// Every row of a category.
    Category(Category),
    /// The fields of the project's own and the row that makes one (`crate::properties::is_own_row`).
    Own,
}

/// One line of a face: what it names, where those rows stand, whether their values make the summary of their closed
/// topic, what an empty Key row says instead of a value, and the kind of section whose presence turns the line off.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    /// What it names.
    pub at: At,
    /// Where those rows stand.
    pub tier: Tier,
    /// Their values are their topic's summary.
    pub summary: bool,
    /// Only a value's first phrase (before " · ") is in the summary: a symbol's cell, not its coordinates.
    pub first_phrase: bool,
    /// Its value stands in the summary after its label ("Frame of the lists: …"): a value that does not say what it is.
    pub labelled: bool,
    /// What an empty Key row says, in `color.text.tertiary`: its act ("Assign part…").
    pub empty: Option<Key<'static>>,
    /// The line holds only while the sheet has no section of this kind (a device's main location sums On page up only
    /// while no symbol's place does).
    pub unless: Option<&'static str>,
}

impl Line {
    /// A Key line over `at`.
    const fn key(at: At) -> Line {
        Line {
            at,
            tier: Tier::Key,
            summary: false,
            first_phrase: false,
            labelled: false,
            empty: None,
            unless: None,
        }
    }

    /// A line of topic `topic` over `at`.
    const fn topic(topic: &'static str, at: At) -> Line {
        Line {
            at,
            tier: Tier::Topic(topic),
            summary: false,
            first_phrase: false,
            labelled: false,
            empty: None,
            unless: None,
        }
    }

    /// A line of topic `topic` over `at` whose values are the topic's summary.
    const fn summary(topic: &'static str, at: At) -> Line {
        Line {
            summary: true,
            ..Line::topic(topic, at)
        }
    }

    /// A line of More over `at` (where a row no line names stands too: a line puts it there before a later line
    /// would name it).
    const fn more(at: At) -> Line {
        Line {
            at,
            tier: Tier::More,
            summary: false,
            first_phrase: false,
            labelled: false,
            empty: None,
            unless: None,
        }
    }

    /// The line with `empty` as what its empty Key row says.
    const fn or_says(self, empty: Key<'static>) -> Line {
        Line {
            empty: Some(empty),
            ..self
        }
    }

    /// The line, holding only while the sheet has no section of `kind`.
    const fn unless(self, kind: &'static str) -> Line {
        Line {
            unless: Some(kind),
            ..self
        }
    }

    /// The summary line with only its values' first phrase in the summary.
    const fn first_phrase(self) -> Line {
        Line {
            first_phrase: true,
            ..self
        }
    }

    /// The summary line with its value after its label in the summary.
    const fn labelled(self) -> Line {
        Line {
            labelled: true,
            ..self
        }
    }
}

/// A topic of a face.
#[derive(Clone, Copy, Debug)]
pub struct Topic {
    /// Its id: the `category` parameter of `props.category`, and with the face's id its key in the window's settings.
    pub id: &'static str,
    /// Its title.
    pub title: Key<'static>,
    /// Open by default.
    pub open: bool,
    /// The row whose value its title names (`Potential { $p0 }`): `None` for a title of its own.
    pub named_by: Option<&'static str>,
}

impl Topic {
    /// A topic open by default.
    const fn open(id: &'static str, title: Key<'static>) -> Topic {
        Topic {
            id,
            title,
            open: true,
            named_by: None,
        }
    }

    /// A topic closed by default.
    const fn closed(id: &'static str, title: Key<'static>) -> Topic {
        Topic {
            id,
            title,
            open: false,
            named_by: None,
        }
    }
}

/// One fact of the header's fact line (doc 16a §6.8).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fact {
    /// What the one device is ([`super::what_words`]).
    What,
    /// The main representation's folio and cell, a link that goes there.
    Location,
    /// The compact structure designation (`=P01+CAB`).
    Structure,
    /// The value of the first of these rows that has one; none that is a Key row of the face (it stands below).
    Row(&'static [&'static str]),
    /// A connection's ends, `from → to`.
    Ends,
    /// The line under the title of a thing on a face ("hole H1 · on Bottom of -UC1 · page 905").
    Thing,
    /// A report block that prints no page yet: "not printed", then the sentence of what gives it rows.
    Unprinted,
}

/// An action of a face's header: a button, or an entry of its "⋯" menu.
#[derive(Clone, Copy, Debug)]
pub struct FaceAction {
    /// Its words.
    pub label: Key<'static>,
    /// The window's action it runs, without parameters.
    pub action: &'static str,
    /// In the "⋯" menu rather than a button.
    pub menu: bool,
}

/// The plan of what one kind of thing picked shows (doc 16 §6.1).
#[derive(Debug)]
pub struct Face {
    /// Its id: the first part of its topics' keys in the window's settings (`device/structure`).
    pub id: &'static str,
    /// The record kinds it is chosen for, when every kind picked is one of them.
    pub picks: &'static [&'static str],
    /// The key of the header's icon (doc 16a §4.11).
    pub icon: &'static str,
    /// The header's fact line.
    pub facts: &'static [Fact],
    /// The header's actions: at most two buttons, the rest in "⋯".
    pub actions: &'static [FaceAction],
    /// Its topics, in display order, before More.
    pub topics: &'static [Topic],
    /// Its lines, in plan order: Key rows show in this order.
    pub lines: &'static [Line],
}

/// The topic id of More in every face.
pub const MORE: &str = "more";

/// The faces (doc 16 §6.1, the table of kinds), the generic one last.
pub static FACES: &[&Face] = &[
    &DEVICE,
    &CONNECTION,
    &PAGE,
    &REPORT_BLOCK,
    &SECTION,
    &PROJECT,
    &CARRIER,
    &LAYOUT,
    &POTENTIAL,
    &MEDIUM,
    &FRAME,
    &PAGE_ITEM,
    &CHANNEL,
];

/// A device symbol, a device in a navigator, and every nature of one: a terminal, a strip, a cable or its mark, a
/// PLC, a valve, an interruption point, a bus symbol. Its device, function and representation rows form one list.
pub static DEVICE: Face = Face {
    id: "device",
    picks: &["device", "function", "representation"],
    icon: "circuit-switch-open",
    facts: &[Fact::What, Fact::Location, Fact::Structure],
    actions: &[],
    topics: &[
        Topic::open("terminal", key!("category-terminal")),
        Topic::open("cable", key!("category-cable")),
        Topic::open("plc", key!("category-plc")),
        Topic::open("assembly", key!("category-assembly")),
        Topic::open("network_port", key!("props-topic-network-port")),
        Topic::open("bus_symbol", key!("category-bus_symbol")),
        Topic::open("sensors", key!("props-topic-sensors")),
        Topic::open("duty", key!("props-topic-duty")),
        Topic::closed("parts", key!("props-topic-parts")),
        Topic::closed("connection_points", key!("category-connection_points")),
        Topic::closed("technical", key!("props-topic-technical")),
        Topic::closed("structure", key!("category-structure")),
        Topic::closed("on_page", key!("props-topic-on-page")),
        Topic::closed("signal", key!("category-signal")),
        Topic {
            named_by: Some("potential_def/name"),
            ..Topic::closed("potential", key!("props-topic-potential"))
        },
        Topic {
            named_by: Some("medium/name"),
            ..Topic::closed("medium", key!("props-topic-medium"))
        },
    ],
    lines: &[
        Line::key(At::Only("device/derived.tag")),
        Line::key(At::Only("device/function_text")),
        Line::key(At::Only("device/parts")).or_says(key!("props-part-row-empty")),
        Line::key(At::Row("device/derived.variant")),
        Line::key(At::Row("device/derived.structure.location")),
        Line::key(At::Only("device/state")),
        // By nature: a cabinet's own size, a bus device's PLC, a fluid source's medium, any other fluid device's
        // ports, a valve's solenoids and its position, a valve terminal's positions.
        Line::key(At::Row("device/derived.cabinet")),
        Line::key(At::Row("device/derived.plc")),
        Line::key(At::Row("device/derived.medium")),
        // The pressure of the medium an air supply gives, typed under it (doc 11 §7).
        Line::key(At::Only("medium/p_nom")),
        Line::key(At::Row("device/derived.port")),
        // A pressure regulator's set pressure, beside the ports whose pressure it sets (doc 11 §2.5).
        Line::key(At::Only("device/duty.set_pressure")),
        Line::key(At::Row("device/derived.solenoid")),
        Line::key(At::Row("device/derived.position")),
        Line::key(At::Row("device/derived.valve_positions")),
        // An actuator's valves; a cylinder sensor's actuator and its input (doc 11 §3.4).
        Line::key(At::Row("device/derived.driven_by")),
        Line::key(At::Row("device/derived.mounted_on")),
        Line::key(At::Row("device/derived.sensor_draw")),
        Line::key(At::Row("device/derived.sensor_input")),
        // A terminal's printed label, its group and its bridge.
        Line::key(At::Row("device/derived.printed_label")),
        Line::key(At::Row("device/derived.group")),
        Line::key(At::Row("device/derived.bridge")),
        // An interruption point's own rows, a marked supply point's place and device, a bus port's address.
        Line::key(At::Row("function/kind.ip")),
        Line::key(At::Row("function/derived.potential")),
        Line::key(At::Row("function/derived.supply_place")),
        Line::key(At::Row("function/derived.supply_device")),
        Line::key(At::Row("function/bus_port.address")),
        Line::topic("terminal", At::Row("device/terminal")),
        Line::topic("terminal", At::Row("device/strip")),
        Line::topic("terminal", At::Category(Category::Terminal)),
        Line::topic("cable", At::Row("device/cable")),
        Line::topic("cable", At::Row("device/derived.gland")),
        Line::topic("cable", At::Only("device/derived.gland_hole")),
        Line::topic("plc", At::Category(Category::Plc)),
        Line::topic("assembly", At::Category(Category::Assembly)),
        Line::topic("network_port", At::Row("function/bus_port")),
        Line::topic("network_port", At::Row("function/derived.sockets")),
        Line::topic("bus_symbol", At::Category(Category::BusSymbol)),
        // An actuator's sensors, a row per position.
        Line::topic("sensors", At::Row("device/derived.sensor")),
        // An actuator's duty typed, then its air and force in the order of doc 11 §5.7 (its summary: its cycles, load
        // share and air per minute).
        Line::summary("duty", At::Only("device/duty.cycles")),
        Line::topic("duty", At::Row("device/duty")),
        Line::topic("duty", At::Only("device/derived.air.pressure")),
        Line::topic("duty", At::Only("device/derived.air.force_adv")),
        Line::topic("duty", At::Only("device/derived.air.force_retr")),
        Line::summary("duty", At::Only("device/derived.air.load_share")),
        Line::topic("duty", At::Only("device/derived.air.cycle")),
        Line::summary("duty", At::Only("device/derived.air.minute")),
        Line::topic("duty", At::Row("device/derived.air")),
        // The part uses below the Part row, an added part's under its own, and a strip's accessories.
        Line::summary("parts", At::Row("device/parts[].part")),
        Line::topic("parts", At::Row("device/parts")),
        Line::topic("parts", At::Row("device/derived.accessory")),
        // The points of the function drawn; a device's own where no function is in the sheet (with one, the sheet
        // does not repeat them).
        Line::summary("connection_points", At::Row("function/derived.cp")),
        Line::summary("connection_points", At::Row("device/derived.cp")),
        Line::summary("technical", At::Row("device/derived.tech")),
        // The structure that applies; the stored assignment it comes from waits in More.
        Line::summary("structure", At::Row("device/derived.structure")),
        // A symbol's own cell ("102-D5", its coordinates after it in the row); a device in a navigator its main
        // location.
        Line::topic("on_page", At::Row("representation/page")),
        Line::summary("on_page", At::Row("representation/pos")).first_phrase(),
        Line::topic("on_page", At::Row("representation/orient")),
        Line::topic("on_page", At::Row("representation/locked")),
        Line::topic("on_page", At::Row("representation/derived.xref")),
        Line::topic("on_page", At::Row("representation/derived.quiet_text")),
        Line::summary("on_page", At::Row("device/derived.main_location")).unless("representation"),
        Line::topic("on_page", At::Row("device/derived.main_location")),
        Line::summary("signal", At::Category(Category::Signal)),
        Line::summary("potential", At::Only("potential_def/ptype")),
        Line::summary("potential", At::Only("potential_def/voltage")),
        Line::topic("potential", At::Row("potential_def")),
        Line::topic("medium", At::Only("medium/name")),
        Line::topic("medium", At::Only("medium/discipline")),
        Line::topic("medium", At::Only("medium/tube_part")),
        Line::topic("medium", At::Row("medium")),
    ],
};

/// A wire, a bus line, a fluid tube.
pub static CONNECTION: Face = Face {
    id: "connection",
    picks: &["connection"],
    icon: "ew-cable",
    facts: &[
        Fact::Row(&[
            "connection/derived.potential",
            "connection/line_kind",
            "connection/kind",
        ]),
        Fact::Ends,
    ],
    actions: &[],
    topics: &[
        Topic::closed("ends", key!("props-topic-ends")),
        Topic::closed("wire_type", key!("props-topic-wire-type")),
        Topic {
            named_by: Some("potential_def/name"),
            ..Topic::closed("potential", key!("props-topic-potential"))
        },
        Topic {
            named_by: Some("medium/name"),
            ..Topic::closed("medium", key!("props-topic-medium"))
        },
        Topic::closed("way", key!("props-topic-way")),
        Topic::closed("signal", key!("category-signal")),
    ],
    lines: &[
        Line::key(At::Only("connection/derived.number")),
        Line::key(At::Only("connection/derived.potential")),
        Line::key(At::Only("connection/derived.csa")),
        Line::key(At::Only("connection/derived.colour")),
        Line::key(At::Only("connection/overrides.show_marker")),
        Line::key(At::Only("connection/derived.length")),
        Line::key(At::Row("connection/derived.bus_cable")),
        Line::key(At::Row("connection/derived.bus_plugs")),
        Line::key(At::Only("connection/line_kind")),
        Line::key(At::Only("connection/tube_part")),
        Line::key(At::Only("connection/tube_length")),
        Line::key(At::Only("connection/derived.medium")),
        Line::summary("ends", At::Only("connection/derived.from_end")),
        Line::summary("ends", At::Only("connection/derived.to_end")),
        Line::topic("ends", At::Category(Category::FromEnd)),
        Line::topic("ends", At::Category(Category::ToEnd)),
        Line::summary("wire_type", At::Only("connection/derived.wire_part")),
        Line::summary("wire_type", At::Only("connection/derived.insulation")),
        Line::summary("wire_type", At::Only("connection/derived.function")),
        Line::topic("wire_type", At::Only("connection/derived.shielded")),
        Line::topic("wire_type", At::Only("connection/derived.twisted")),
        Line::summary("potential", At::Only("potential_def/ptype")),
        Line::summary("potential", At::Only("potential_def/voltage")),
        Line::topic("potential", At::Row("potential_def")),
        Line::summary("medium", At::Only("medium/p_nom")),
        Line::topic("medium", At::Only("medium/name")),
        Line::topic("medium", At::Only("medium/discipline")),
        Line::topic("medium", At::Only("medium/tube_part")),
        Line::topic("medium", At::Row("medium")),
        Line::summary("way", At::Only("connection/derived.way")),
        Line::summary("signal", At::Category(Category::Signal)),
    ],
};

/// A page, also when nothing is selected.
pub static PAGE: Face = Face {
    id: "page",
    picks: &["page"],
    icon: "file",
    facts: &[Fact::Row(&["page/kind"]), Fact::Structure],
    actions: &[
        FaceAction {
            label: key!("action-page-title-block"),
            action: "page.title_block",
            menu: false,
        },
        FaceAction {
            label: key!("action-props-project"),
            action: "props.project",
            menu: true,
        },
    ],
    topics: &[
        Topic::closed("structure", key!("category-structure")),
        Topic::closed("sheet", key!("props-topic-sheet")),
        Topic::open("own_fields", key!("category-own-fields")),
    ],
    lines: &[
        Line::key(At::Only("page/folio.number")),
        Line::key(At::Only("page/folio.section")),
        Line::key(At::Only("page/title")),
        Line::key(At::Only("page/derived.description")),
        // A panel page's surface view.
        Line::key(At::Only("page/derived.surface")),
        Line::key(At::Only("page/derived.labels")),
        Line::key(At::Only("page/derived.label_mode")),
        Line::key(At::Only("page/derived.datum")),
        Line::summary("structure", At::Row("page/structure.location")),
        Line::summary("structure", At::Row("page/structure.function")),
        Line::topic("structure", At::Row("page/structure")),
        // A page's own form stands under Advanced (`ADVANCED`), as the internal members do.
        Line::summary("sheet", At::Only("page/scale")),
        Line::summary("sheet", At::Only("page/kind")),
        Line::topic("sheet", At::Row("page/grid")),
        Line::topic("own_fields", At::Own),
    ],
};

/// A generated page, which shows its report block, and a report block.
pub static REPORT_BLOCK: Face = Face {
    id: "report_block",
    picks: &["report_block"],
    icon: "clipboard-list",
    facts: &[Fact::Unprinted],
    actions: &[],
    topics: &[
        Topic::closed("sorting", key!("props-topic-sorting")),
        Topic::closed("added_rows", key!("props-topic-added-rows")),
    ],
    lines: &[
        Line::key(At::Only("report_block/title")),
        Line::key(At::Only("report_block/derived.kind")),
        Line::key(At::Only("report_block/form")),
        Line::key(At::Row("report_block/columns")),
        Line::summary("sorting", At::Row("report_block/sort")),
        Line::summary("sorting", At::Row("report_block/group")),
        Line::summary("added_rows", At::Row("report_block/added_rows")),
    ],
};

/// A section of the project's pages.
pub static SECTION: Face = Face {
    id: "section",
    picks: &["section"],
    icon: "folder",
    facts: &[],
    actions: &[],
    topics: &[Topic::open("structure", key!("category-structure"))],
    lines: &[
        Line::key(At::Only("section/number")),
        Line::key(At::Only("section/title")),
        Line::key(At::Only("section/folio_range")),
        Line::key(At::Only("section/divider")),
        Line::topic("structure", At::Row("section/structure")),
    ],
};

/// The project itself.
pub static PROJECT: Face = Face {
    id: "project",
    picks: &["project"],
    icon: "file-settings",
    facts: &[
        Fact::Row(&["project/master.project_ref"]),
        Fact::Row(&["project/master.drawing_id"]),
        Fact::Row(&["project/settings.revision_label"]),
    ],
    actions: &[
        FaceAction {
            label: key!("action-section-new"),
            action: "section.new",
            menu: true,
        },
        FaceAction {
            label: key!("action-field-new"),
            action: "field.new",
            menu: true,
        },
    ],
    // Closed, each topic is one line with its values, so the whole face stands in the pane at 1920 × 1080.
    topics: &[
        Topic::closed("people", key!("props-topic-people")),
        Topic::closed("drawing", key!("props-topic-drawing")),
        Topic::closed("standards", key!("props-topic-standards")),
        Topic::closed("supply", key!("props-topic-supply")),
        Topic::closed("workshop", key!("props-topic-workshop")),
        Topic::open("own_fields", key!("category-own-fields")),
    ],
    lines: &[
        Line::key(At::Only("project/derived.company_name")),
        Line::key(At::Only("project/master.document_title")),
        Line::key(At::Only("project/master.project_ref")),
        Line::key(At::Only("project/master.drawing_id")),
        Line::key(At::Only("project/master.object_id")),
        Line::key(At::Only("project/master.description")),
        Line::key(At::Only("project/[ew.company].notice")),
        Line::key(At::Only("project/[ew.company].logo")),
        // The author first, the person a title block names most.
        Line::summary("people", At::Only("project/people.author")),
        Line::topic("people", At::Row("project/people")),
        Line::summary("people", At::Only("project/master.created")),
        Line::topic("people", At::Only("project/master.edited")),
        Line::topic("people", At::Only("project/master.manufacturing_year")),
        Line::topic("people", At::Row("project/settings.revision_label")),
        // The design's four rows; the formatting, the frames and the drawing settings' own group wait in More.
        Line::topic("drawing", At::Only("project/settings.drawing.wire_numbers")),
        Line::summary("drawing", At::Only("project/lists.form")).labelled(),
        Line::topic("drawing", At::Row("project/languages")),
        Line::topic("drawing", At::Only("project/settings.text_styles")),
        Line::summary("standards", At::Row("project/settings.colour_profile")),
        Line::summary("standards", At::Row("project/settings.size_profile")),
        Line::summary("standards", At::Row("project/settings.numbering")),
        Line::topic("standards", At::Row("project/settings.xref_format")),
        Line::topic("standards", At::Row("project/settings.identifier_set")),
        Line::topic("standards", At::Row("project/settings.ip_pairing")),
        Line::topic("standards", At::Row("project/settings.process_tag_scheme")),
        Line::topic("standards", At::Row("project/settings.checks")),
        Line::topic("standards", At::Row("project/settings.fluid")),
        Line::summary("supply", At::Only("project/control_voltage")),
        Line::summary("supply", At::Only("project/rated_consumption")),
        Line::summary("supply", At::Row("project/supply.u_nom")),
        Line::topic("supply", At::Row("project/supply")),
        // The stock first: one row with its link to Parts, where it is edited.
        Line::summary("workshop", At::Only("project/settings.workshop.stock")),
        Line::summary("workshop", At::Only("project/settings.workshop.ferrules")),
        Line::summary("workshop", At::Only("project/settings.workshop.two_wires")),
        Line::topic("workshop", At::Row("project/settings.workshop")),
        // New custom field… is in "⋯" and the Project menu; its row waits in More, so the topic stands only while
        // the project has fields of its own.
        Line::more(At::Only(crate::properties::OWN_NEW_ROW)),
        Line::topic("own_fields", At::Own),
    ],
};

/// A rail or a duct.
pub static CARRIER: Face = Face {
    id: "carrier",
    picks: &["carrier"],
    icon: "ew-mounting-plate",
    facts: &[Fact::Thing],
    actions: &[],
    topics: &[
        Topic::closed("fill", key!("props-topic-fill")),
        Topic::closed("holes", key!("props-topic-fixing-holes")),
    ],
    lines: &[
        Line::key(At::Only("carrier/derived.part")),
        Line::key(At::Only("carrier/derived.start_x")),
        Line::key(At::Only("carrier/derived.start_y")),
        Line::key(At::Only("carrier/derived.length")),
        Line::key(At::Only("carrier/derived.width")),
        Line::key(At::Only("carrier/derived.height")),
        // What the rail's or duct's place gives, read: its profile, its end, its free length, and its PE bond.
        Line::key(At::Only("carrier/derived.profile")),
        Line::key(At::Only("carrier/derived.end_x")),
        Line::key(At::Only("carrier/derived.end_y")),
        Line::key(At::Only("carrier/derived.free_length")),
        Line::key(At::Only("carrier/derived.pe_bond")),
        Line::summary("fill", At::Only("carrier/derived.fill")),
        Line::topic("fill", At::Only("carrier/derived.inner_area")),
        Line::topic("fill", At::Only("carrier/derived.wires")),
        Line::topic("holes", At::Row("carrier/derived.holes")),
    ],
};

/// A placement, a surface, an enclosure, a layout space, a hole or a gland, and several things of one face.
pub static LAYOUT: Face = Face {
    id: "layout",
    picks: &[
        "placement",
        "mounting_surface",
        "enclosure",
        "layout_space",
        "surface_feature",
    ],
    icon: "ew-mounting-plate",
    facts: &[Fact::Thing],
    actions: &[],
    topics: &[
        Topic::closed("holes", key!("props-topic-holes")),
        Topic::closed("ways", key!("props-topic-ways")),
    ],
    lines: &[
        Line::key(At::Category(Category::Place)),
        Line::summary("ways", At::Only("placement/derived.ways")),
        Line::summary("holes", At::Category(Category::Hole)),
        Line::key(At::Category(Category::Placement)),
    ],
};

/// A potential, defined or not (doc 08 §14.4).
pub static POTENTIAL: Face = Face {
    id: "potential_def",
    picks: &["potential_def"],
    icon: "ew-potential",
    facts: &[],
    actions: &[],
    topics: &[Topic::closed("electrical", key!("category-electrical"))],
    lines: &[
        Line::key(At::Only("potential_def/name")),
        Line::key(At::Only("potential_def/ptype")),
        Line::key(At::Only("potential_def/voltage")),
        Line::key(At::Only("potential_def/derived.fed_from")),
        Line::key(At::Only("potential_def/derived.gives")),
        Line::key(At::Only("potential_def/derived.protected_by")),
        Line::summary("electrical", At::Only("potential_def/env.ac_dc")),
        Line::summary("electrical", At::Only("potential_def/props.csa")),
        Line::summary("electrical", At::Only("potential_def/props.colour")),
        Line::topic("electrical", At::Category(Category::Electrical)),
    ],
};

/// A project medium: a row of the Medium table.
pub static MEDIUM: Face = Face {
    id: "medium",
    picks: &["medium"],
    icon: "droplet",
    facts: &[],
    actions: &[],
    topics: &[],
    lines: &[
        Line::key(At::Only("medium/name")),
        Line::key(At::Only("medium/p_nom")),
        Line::key(At::Only("medium/discipline")),
        Line::key(At::Only("medium/tube_part")),
        Line::key(At::Only("medium/colour")),
        Line::key(At::Only("medium/quality")),
        Line::key(At::Only("medium/code")),
    ],
};

/// The Edit frame tool's sheet (doc 09 §3.9): a chosen cell's rows, the columns', the rows', what both have and the
/// frame's own, by the first word of a row's path.
pub static FRAME: Face = Face {
    id: "frame",
    picks: &[super::FRAME_KIND],
    icon: "frame",
    facts: &[],
    actions: &[],
    topics: &[
        Topic::open("cell", key!("frame-section-cell")),
        Topic::open("columns", key!("frame-section-columns")),
        Topic::open("rows", key!("frame-section-rows")),
        Topic::open("both", key!("frame-section-both")),
        Topic::open("frame", key!("frame-section-frame")),
    ],
    lines: &[
        Line::topic("cell", At::Row("frame/cell")),
        Line::topic("columns", At::Row("frame/columns")),
        Line::topic("rows", At::Row("frame/rows")),
        Line::topic("both", At::Row("frame/both")),
        Line::topic("frame", At::Row("frame/frame")),
    ],
};

/// A page item that stands for itself (a cable's mark is laid out as its cable, [`face_of`]): what a person edits first
/// stands first, a free text's Text, a graphic's shape, an image's or a view's own rows; where it stands on its page
/// below; the variant's heading and the rest under More.
pub static PAGE_ITEM: Face = Face {
    id: "page_item",
    picks: &["page_item"],
    icon: "category",
    facts: &[Fact::Thing],
    actions: &[],
    topics: &[Topic::closed("on_page", key!("props-topic-on-page"))],
    lines: &[
        Line::key(At::Only("page_item/kind.free_text.text")),
        Line::key(At::Only("page_item/kind.free_text.style")),
        Line::key(At::Only("page_item/kind.free_text.height")),
        Line::key(At::Only("page_item/kind.free_text.bind")),
        Line::key(At::Only("page_item/kind.free_text.align")),
        Line::key(At::Only("page_item/kind.free_text.angle")),
        Line::key(At::Row("page_item/kind.graphic.shape")),
        // The stroke's one member, which a person sets; its heading waits in More.
        Line::key(At::Only("page_item/kind.graphic.stroke.width")),
        Line::key(At::Only("page_item/kind.graphic.dash")),
        Line::key(At::Only("page_item/kind.graphic.fill")),
        // The other variants' rows, each under its heading, which waits in More.
        Line::more(At::Only("page_item/kind.wire_marker")),
        Line::key(At::Row("page_item/kind.wire_marker")),
        Line::more(At::Only("page_item/kind.image")),
        Line::key(At::Row("page_item/kind.image")),
        Line::more(At::Only("page_item/kind.surface_view")),
        Line::key(At::Row("page_item/kind.surface_view")),
        Line::more(At::Only("page_item/kind.underlay")),
        Line::key(At::Row("page_item/kind.underlay")),
        Line::summary("on_page", At::Only("page_item/page")),
        Line::topic("on_page", At::Only("page_item/kind.free_text.at")),
        Line::topic("on_page", At::Only("page_item/kind.free_text.anchor")),
        Line::topic("on_page", At::Only("page_item/kind.free_text.of")),
        Line::topic("on_page", At::Only("page_item/layer")),
    ],
};

/// A channel of a PLC card: its address and its symbol first, as a PLC list names it, then its comment, its data type
/// and the pin it is bound to; its signal below, the rest under More.
pub static CHANNEL: Face = Face {
    id: "channel",
    picks: &["channel"],
    icon: "cpu",
    facts: &[Fact::Row(&["channel/kind"]), Fact::Row(&["channel/module"])],
    actions: &[],
    topics: &[Topic::closed("signal", key!("category-signal"))],
    lines: &[
        Line::key(At::Only("channel/address")),
        Line::key(At::Only("channel/symbol")),
        Line::key(At::Only("channel/comment")),
        Line::key(At::Only("channel/data_type")),
        Line::key(At::Only("channel/binding")),
        Line::summary("signal", At::Category(Category::Signal)),
    ],
};

/// Anything else (a structure box, a structure node, a net, a medium, a revision, a junction…), and several kinds
/// picked together: per section, its Identity and Texts rows are Key, every other category is a topic under its title,
/// open, and Extra stands under More. Several kinds keep their sections' dividers.
pub static GENERIC: Face = Face {
    id: "generic",
    picks: &[],
    icon: "category",
    facts: &[Fact::Thing],
    actions: &[],
    topics: &[],
    lines: &[],
};

/// The face of `sheet`: the one whose kinds hold every kind of its sections, where one does (a cable's mark shows its
/// cable's rows, so it is laid out as the device it stands for; the frame's sheet names no kind picked), else the one
/// whose kinds hold every kind picked (a wire's sheet holds its potential's definition too), else [`GENERIC`].
pub fn face_of(sheet: &PropertySheet) -> &'static Face {
    let holding = |kinds: &[&str]| {
        FACES
            .iter()
            .copied()
            .find(|f| !kinds.is_empty() && kinds.iter().all(|k| f.picks.contains(k)))
    };
    let sections: Vec<&str> = sheet.sections.iter().map(|s| s.kind.as_str()).collect();
    let picked: Vec<&str> = sheet.header.kinds.iter().map(|(k, _)| k.as_str()).collect();
    holding(&sections)
        .or_else(|| holding(&picked))
        .unwrap_or(&GENERIC)
}

/// Where a row stands.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Place {
    /// A Key row.
    Key,
    /// A row of the topic of this key (`device/structure`, `device/network_port@X1`, `generic/junction.placement`),
    /// More's too.
    Topic(String),
    /// An internal member, shown only while Advanced is on.
    Advanced,
}

/// A topic of a laid-out sheet.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TopicLine {
    /// Its key in the window's settings: `<face>/<topic>`.
    pub key: String,
    /// Its id, the `category` parameter of `props.category`.
    pub id: String,
    /// The section it belongs to where the id alone does not name it (a category of the generic face, a network
    /// port): the `kind` parameter of `props.category`.
    pub section: Option<String>,
    /// Its title in the UI language.
    pub title: String,
    /// Whether it is open.
    pub open: bool,
    /// What its closed line says: the values of its summary rows joined by " · ", else its number of rows.
    pub summary: String,
}

/// One block of a laid-out sheet, top to bottom.
#[derive(Clone, Debug)]
pub enum Block<'s> {
    /// A section's divider, its title (the generic face over several kinds).
    Divider(String),
    /// A topic's line.
    Topic(TopicLine),
    /// The title of a topic over the rows the filter found in it, or Advanced's.
    Caption(String),
    /// Rows on show, with the topic they belong to (`None` for Key rows) and the nesting level their labels indent
    /// from (`u8::MAX`: none, as Key rows gather fields of several levels).
    Rows {
        /// The rows.
        rows: Vec<VisibleRow<'s>>,
        /// Their topic's key.
        topic: Option<String>,
        /// The level their labels indent from.
        base: u8,
    },
}

/// One row with where it stands, its plan rank and its place in the sheet.
struct Placed<'s> {
    row: VisibleRow<'s>,
    place: Place,
    /// The index of the line that placed it (rows no line names: after every line).
    rank: usize,
    /// Its line names it alone (`At::Only`): it keeps its line's place among its topic's rows, wherever its parent
    /// stands.
    alone: bool,
    /// Its line's values make its topic's summary.
    summary: bool,
    /// Only its value's first phrase is in the summary.
    first_phrase: bool,
    /// Its value stands in the summary after its label.
    labelled: bool,
}

/// A topic of the face in a sheet, before its rows are known.
struct TopicDef {
    key: String,
    id: String,
    section: Option<String>,
    title: String,
    open_default: bool,
}

/// A row key as plan lines name it: a bus port's section by its kind (`function@X1/…` as `function/…`) and list
/// indices as `[]` (`device/parts[0].part` as `device/parts[].part`).
pub fn generic_key(key: &str) -> String {
    let (section, rest) = key.split_once('/').unwrap_or((key, ""));
    let kind = section.split('@').next().unwrap_or(section);
    let mut out = format!("{kind}/");
    let mut tail = rest;
    // A list index is `[` digits `]`; a bracketed name (`[ew.company]`) is kept as it is.
    while let Some(open) = tail.find('[') {
        out.push_str(&tail[..=open]);
        let after = &tail[open + 1..];
        match after.find(']') {
            Some(close) if close > 0 && after[..close].bytes().all(|b| b.is_ascii_digit()) => {
                out.push(']');
                tail = &after[close + 1..];
            }
            _ => tail = after,
        }
    }
    out.push_str(tail);
    out
}

/// Whether `key` (a generic key) is `base` or a member under it.
pub fn under(key: &str, base: &str) -> bool {
    key == base
        || key
            .strip_prefix(base)
            .is_some_and(|tail| tail.starts_with(['.', '[', '/']))
}

/// Whether `line` names `row` of `sheet`, `key` its generic key ([`generic_key`]).
fn names(line: &Line, sheet: &PropertySheet, row: &PropRow, key: &str) -> bool {
    if line
        .unless
        .is_some_and(|kind| sheet.sections.iter().any(|s| s.kind == kind))
    {
        return false;
    }
    match line.at {
        At::Row(base) => under(key, base),
        At::Only(base) => key == base,
        At::Category(c) => row.category == c,
        At::Own => crate::properties::is_own_row(row),
    }
}

/// The internal members shown only under Advanced, by the row's path, in every face: the ID, the source reference
/// with its key and lineage, the tag counter, a page's form (empty unless the page has one of its own; a report block's
/// form, which it always has, is a choice of the project's forms in the open, doc 09 §3.8), the members of a page's
/// connection grid, a fraction of nanometres (`num`, `den`) with no meaning to the user, whose row itself is a choice,
/// a connection's route, drawn on the canvas, and its mark that the program routed it.
const ADVANCED: &[&str] = &[
    "id",
    "source_ref",
    "tag.counter",
    "form",
    "grid.num",
    "grid.den",
    "route",
    "computed",
];

/// Whether `row` is an internal member, shown only while Advanced is on.
pub fn is_advanced(row: &PropRow) -> bool {
    !is_derived(row)
        && row.key != "report_block/form"
        && ADVANCED.iter().any(|p| {
            row.path == *p
                || row
                    .path
                    .strip_prefix(p)
                    .is_some_and(|tail| tail.starts_with(['.', '[']))
        })
}

/// The topics of `face` in `sheet`, in display order: the face's own (a network port's once per port section, where
/// the face names one), then More; the generic face's per section, its categories in display order, then its More.
fn topics(sheet: &PropertySheet, face: &Face) -> Vec<TopicDef> {
    let mut out = Vec::new();
    let more = |section: Option<String>| TopicDef {
        key: match &section {
            Some(s) => format!("{}/{s}.{MORE}", face.id),
            None => format!("{}/{MORE}", face.id),
        },
        id: MORE.to_owned(),
        section,
        title: strings::text(key!("category-more")).to_owned(),
        open_default: false,
    };
    if face.id == GENERIC.id {
        for s in &sheet.sections {
            let skey = s.key();
            for (c, _) in super::categories(s) {
                if generic_tier(c) != Tier::Topic(c.word()) {
                    continue;
                }
                out.push(TopicDef {
                    key: format!("{}/{skey}.{}", face.id, c.word()),
                    id: c.word().to_owned(),
                    section: Some(skey.clone()),
                    title: strings::text(Key::run_time(&format!("category-{}", c.word()))).to_owned(),
                    open_default: true,
                });
            }
            out.push(more(Some(skey)));
        }
        return out;
    }
    for t in face.topics {
        if t.id == "network_port" {
            for s in sheet.sections.iter().filter(|s| s.port.is_some()) {
                let port = s.port.as_deref().unwrap_or_default();
                out.push(TopicDef {
                    key: format!("{}/{}@{port}", face.id, t.id),
                    id: t.id.to_owned(),
                    section: Some(s.key()),
                    title: section_title(sheet, s),
                    open_default: t.open,
                });
            }
        }
        let title = match t.named_by.and_then(|k| super::find_row(sheet, k)) {
            Some((_, row)) => strings::format(t.title, &[&value_text(row)]),
            None if t.named_by.is_some() => strings::format(t.title, &[""]).trim().to_owned(),
            None => strings::text(t.title).to_owned(),
        };
        out.push(TopicDef {
            key: format!("{}/{}", face.id, t.id),
            id: t.id.to_owned(),
            section: None,
            title,
            open_default: t.open
                || (face.id == CONNECTION.id && t.id == "potential" && potential_unsaid(sheet)),
        });
    }
    out.push(more(None));
    out
}

/// Whether the potential of a wire's sheet lacks what sizes and colours the wire: its type or, for a conductor that is
/// no N, PE, PEN or FE, its voltage (doc 08 §14.4 rule 8).
fn potential_unsaid(sheet: &PropertySheet) -> bool {
    let value = |key: &str| super::find_row(sheet, key).map(|(_, r)| &r.value);
    match value("potential_def/ptype") {
        Some(super::RowValue::Absent) => true,
        Some(super::RowValue::One { json, .. }) => {
            let named = |w: &str| ["n", "pe", "pen", "fe"].iter().any(|x| w.eq_ignore_ascii_case(x));
            !json.as_str().is_some_and(named)
                && matches!(value("potential_def/voltage"), Some(super::RowValue::Absent))
        }
        _ => false,
    }
}

/// The tier of a category in the generic face: Identity and Texts are Key, Extra More, every other one a topic of its
/// own.
fn generic_tier(c: Category) -> Tier {
    match c {
        Category::Identity | Category::Texts => Tier::Key,
        Category::Extra => Tier::More,
        c => Tier::Topic(c.word()),
    }
}

/// Where every row of `sheet` stands in `face`, in sheet order; a row whose topic the face does not have in `sheet`
/// stands under More.
fn place_rows<'s>(sheet: &'s PropertySheet, face: &Face) -> Vec<Placed<'s>> {
    let defs = topics(sheet, face);
    let mut out = Vec::new();
    for section in &sheet.sections {
        let skey = section.key();
        for row in &section.rows {
            let vis = VisibleRow { section, row };
            if is_advanced(row) {
                out.push(Placed {
                    row: vis,
                    place: Place::Advanced,
                    rank: usize::MAX,
                    alone: false,
                    summary: false,
                    first_phrase: false,
                    labelled: false,
                });
                continue;
            }
            let key = generic_key(&row.key);
            // The generic face has no lines: its rows stand by their category, in sheet order.
            let line = face
                .lines
                .iter()
                .enumerate()
                .find(|(_, l)| names(l, sheet, row, &key));
            let tier = match line {
                Some((_, l)) => l.tier,
                None if face.id == GENERIC.id => generic_tier(row.category),
                None => Tier::More,
            };
            let generic = face.id == GENERIC.id;
            let more = if generic {
                format!("{}/{skey}.{MORE}", face.id)
            } else {
                format!("{}/{MORE}", face.id)
            };
            let place = match (tier, &section.port) {
                // The generic face: per section, a bus symbol's port sections too.
                (Tier::Key, _) if generic => Place::Key,
                (Tier::Topic(id), _) if generic => Place::Topic(format!("{}/{skey}.{id}", face.id)),
                // A bus symbol's port sections: each its own topic, its Key and topic rows in it.
                (Tier::Key | Tier::Topic(_), Some(port)) => {
                    Place::Topic(format!("{}/network_port@{port}", face.id))
                }
                (Tier::Key, None) => Place::Key,
                (Tier::Topic(id), None) => Place::Topic(format!("{}/{id}", face.id)),
                (Tier::More, _) => Place::Topic(more.clone()),
            };
            let place = match place {
                Place::Topic(k) if !defs.iter().any(|d| d.key == k) => Place::Topic(more),
                p => p,
            };
            out.push(Placed {
                row: vis,
                place,
                rank: line.map_or(usize::MAX, |(i, _)| i),
                alone: line.is_some_and(|(_, l)| matches!(l.at, At::Only(_))),
                summary: line.is_some_and(|(_, l)| l.summary),
                first_phrase: line.is_some_and(|(_, l)| l.first_phrase),
                labelled: line.is_some_and(|(_, l)| l.labelled),
            });
        }
    }
    out
}

/// Where `key`'s row stands in its sheet's face; `None` for a key the sheet does not hold.
pub fn place_of(sheet: &PropertySheet, key: &str) -> Option<Place> {
    place_rows(sheet, face_of(sheet))
        .into_iter()
        .find(|p| p.row.row.key == key)
        .map(|p| p.place)
}

/// `rows` in plan order: by the rank of their line, a row's members after it (they stand in sheet order, a parent
/// before its members, and take its rank), but a row its line names alone keeps that line's place (Show wire numbers
/// first under Drawing, though its parent's line comes later).
fn in_plan_order<'s>(rows: Vec<&Placed<'s>>) -> Vec<VisibleRow<'s>> {
    let is_member = |parent: &str, child: &str| {
        child.len() > parent.len()
            && child.starts_with(parent)
            && matches!(child.as_bytes()[parent.len()], b'.' | b'[')
    };
    let mut ranked: Vec<(usize, usize, VisibleRow<'s>)> = Vec::with_capacity(rows.len());
    for (seq, p) in rows.iter().enumerate() {
        let rank = ranked
            .iter()
            .find(|(_, _, v)| {
                std::ptr::eq(v.section, p.row.section) && is_member(&v.row.path, &p.row.row.path)
            })
            .filter(|_| !p.alone)
            .map_or(p.rank, |(r, _, _)| *r);
        ranked.push((rank, seq, p.row));
    }
    ranked.sort_by_key(|(rank, seq, _)| (*rank, *seq));
    ranked.into_iter().map(|(_, _, v)| v).collect()
}

/// Whether `v` is a group's heading (a row of members and no value of its own) whose label is `title`.
fn repeats_title(v: &VisibleRow<'_>, title: &str) -> bool {
    super::is_header(v.section, v.row)
        && super::row_label(v.section, v.row).to_lowercase() == title.to_lowercase()
}

/// The level the labels of `rows` indent from: their shallowest.
fn base_of(rows: &[VisibleRow<'_>]) -> u8 {
    rows.iter().map(|r| r.row.depth).min().unwrap_or(0)
}

/// The summary of a closed topic: the values of its summary rows in order (a value's first phrase alone where its line
/// says so, after its label where its line says so), then of `above`, the rows its summary lines name that stand in Key (a device's location above its
/// Structure topic, which the topic sums up all the same); empty ones left out, joined by " · "; a value that differs
/// over the targets once, last ("‹varies› (2)"); "not set" where every one is empty; with no summary row, its number of
/// rows.
fn summary_of(rows: &[&Placed<'_>], ordered: &[VisibleRow<'_>], above: &[&Placed<'_>]) -> String {
    if !rows.iter().any(|p| p.summary) && above.is_empty() {
        return strings::format_count(crate::count_key!("props-topic-rows"), rows.len());
    }
    let shown: Vec<&Placed<'_>> = ordered
        .iter()
        .filter_map(|v| {
            rows.iter()
                .copied()
                .find(|p| p.summary && std::ptr::eq(p.row.row, v.row))
        })
        .chain(above.iter().copied())
        .collect();
    let varies = |p: &&Placed<'_>| matches!(p.row.row.value, super::RowValue::Varies { .. });
    let mut parts: Vec<String> = shown
        .iter()
        .filter(|p| !varies(p))
        .map(|p| {
            let text = value_text(p.row.row);
            match text.split_once(" · ") {
                Some((first, _)) if p.first_phrase => (p, first.to_owned()),
                _ => (p, text),
            }
        })
        .filter(|(_, t)| !t.trim().is_empty())
        .map(|(p, t)| {
            if p.labelled {
                format!("{}: {t}", super::row_label(p.row.section, p.row.row))
            } else {
                t
            }
        })
        .collect();
    parts.extend(shown.iter().find(|p| varies(p)).map(|p| value_text(p.row.row)));
    if parts.is_empty() {
        return strings::text(key!("props-topic-not-set")).to_owned();
    }
    parts.join(" · ")
}

/// `sheet` laid out by `face`: its Key rows, then each topic with rows (its line, and its rows while open), More last
/// and, while `advanced` is on, the Advanced rows under their caption. A topic is open by its default unless its key is
/// in `toggled`. With a `filter`, only the rows it matches and their parents and members stand, in every topic, closed
/// too, each topic's under its title as a caption (Advanced's only while it is on).
pub fn lay_out<'s>(
    sheet: &'s PropertySheet,
    face: &Face,
    toggled: &BTreeSet<String>,
    advanced: bool,
    filter: &str,
) -> Vec<Block<'s>> {
    let placed = place_rows(sheet, face);
    let filtering = !filter.trim().is_empty();
    let mut out = Vec::new();
    let keep = |rows: Vec<VisibleRow<'s>>| -> Vec<VisibleRow<'s>> {
        if !filtering {
            return rows;
        }
        // The filter keeps a row's parents and members among the rows of the same section.
        let mut kept: Vec<VisibleRow<'s>> = Vec::new();
        let mut sections: Vec<&'s SheetSection> = Vec::new();
        for v in &rows {
            if !sections.iter().any(|s| std::ptr::eq(*s, v.section)) {
                sections.push(v.section);
            }
        }
        for s in sections {
            let mine: Vec<&PropRow> = rows
                .iter()
                .filter(|v| std::ptr::eq(v.section, s))
                .map(|v| v.row)
                .collect();
            let found = filtered(s, mine, filter);
            kept.extend(
                rows.iter()
                    .filter(|v| std::ptr::eq(v.section, s) && found.iter().any(|r| std::ptr::eq(*r, v.row)))
                    .copied(),
            );
        }
        // Back in plan order.
        rows.into_iter()
            .filter(|v| kept.iter().any(|k| std::ptr::eq(k.row, v.row)))
            .collect()
    };
    let several = face.id == GENERIC.id && sheet.sections.len() > 1;
    let defs = topics(sheet, face);
    // Key rows: one block, or one per section of the generic face.
    let key_of = |section: Option<&SheetSection>| -> Vec<&Placed<'s>> {
        placed
            .iter()
            .filter(|p| p.place == Place::Key && section.is_none_or(|s| std::ptr::eq(s, p.row.section)))
            .collect()
    };
    let push_topics = |out: &mut Vec<Block<'s>>, defs: &[&TopicDef]| {
        for def in defs {
            // A group whose heading repeats its topic's title (Cable under Cable) is not drawn: its members stand
            // in the topic directly.
            let mine: Vec<&Placed<'s>> = placed
                .iter()
                .filter(|p| p.place == Place::Topic(def.key.clone()) && !repeats_title(&p.row, &def.title))
                .collect();
            if mine.is_empty() {
                continue;
            }
            let ordered = in_plan_order(mine.clone());
            if filtering {
                let found = keep(ordered);
                if !found.is_empty() {
                    out.push(Block::Caption(def.title.clone()));
                    let base = base_of(&found);
                    out.push(Block::Rows {
                        rows: found,
                        topic: Some(def.key.clone()),
                        base,
                    });
                }
                continue;
            }
            let open = def.open_default != toggled.contains(&def.key);
            // The rows its summary lines name that a Key line put above it.
            let above: Vec<&Placed<'s>> = placed
                .iter()
                .filter(|p| {
                    let key = generic_key(&p.row.row.key);
                    p.place == Place::Key
                        && face.lines.iter().any(|l| {
                            l.summary
                                && matches!(l.tier, Tier::Topic(id) if id == def.id)
                                && names(l, sheet, p.row.row, &key)
                        })
                })
                .collect();
            out.push(Block::Topic(TopicLine {
                key: def.key.clone(),
                id: def.id.clone(),
                section: def.section.clone(),
                title: def.title.clone(),
                open,
                summary: summary_of(&mine, &ordered, &above),
            }));
            if open {
                let base = base_of(&ordered);
                out.push(Block::Rows {
                    rows: ordered,
                    topic: Some(def.key.clone()),
                    base,
                });
            }
        }
    };
    if face.id == GENERIC.id {
        for s in &sheet.sections {
            let key_rows = keep(in_plan_order(key_of(Some(s))));
            let skey = s.key();
            let mine: Vec<&TopicDef> = defs
                .iter()
                .filter(|d| d.section.as_deref() == Some(skey.as_str()))
                .collect();
            if several {
                out.push(Block::Divider(section_title(sheet, s)));
            }
            if !key_rows.is_empty() {
                out.push(Block::Rows {
                    rows: key_rows,
                    topic: None,
                    base: u8::MAX,
                });
            }
            push_topics(&mut out, &mine);
        }
    } else {
        let key_rows = keep(in_plan_order(key_of(None)));
        if !key_rows.is_empty() {
            out.push(Block::Rows {
                rows: key_rows,
                topic: None,
                base: u8::MAX,
            });
        }
        let all: Vec<&TopicDef> = defs.iter().collect();
        push_topics(&mut out, &all);
    }
    if advanced {
        let rows: Vec<VisibleRow<'s>> = placed
            .iter()
            .filter(|p| p.place == Place::Advanced)
            .map(|p| p.row)
            .filter(|v| !filtering || row_matches(v.section, v.row, filter))
            .collect();
        if !rows.is_empty() {
            out.push(Block::Caption(
                strings::text(key!("props-topic-advanced")).to_owned(),
            ));
            let base = base_of(&rows);
            out.push(Block::Rows {
                rows,
                topic: None,
                base,
            });
        }
    }
    out
}

/// `sheet` laid out by its face as [`lay_out`] does with every topic open and no filter: every row it can show,
/// whatever the person opened or closed. What the window decides the label column over (doc 16a §6.8), so that the
/// column stays where it is while a topic opens.
pub fn lay_out_open(sheet: &PropertySheet, advanced: bool) -> Vec<Block<'_>> {
    let face = face_of(sheet);
    let shut: BTreeSet<String> = topics(sheet, face)
        .into_iter()
        .filter(|d| !d.open_default)
        .map(|d| d.key)
        .collect();
    lay_out(sheet, face, &shut, advanced, "")
}

/// The rows on show in `blocks`, top to bottom: what the row cursor moves through.
pub fn rows_on_show<'s>(blocks: &[Block<'s>]) -> Vec<VisibleRow<'s>> {
    blocks
        .iter()
        .flat_map(|b| match b {
            Block::Rows { rows, .. } => rows.clone(),
            _ => Vec::new(),
        })
        .collect()
}

/// One part of the header's fact line: its words and, for a link, the place `nav.goto` goes to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FactPart {
    /// Its words.
    pub text: String,
    /// The place a click goes to (`nav.goto`'s `text`); `None` for plain words.
    pub go: Option<String>,
}

/// The header's fact line of `sheet` by `face`, empty facts left out.
pub fn fact_line(sheet: &PropertySheet, face: &Face) -> Vec<FactPart> {
    let plain = |text: String| FactPart { text, go: None };
    let row_text = |key: &str| {
        super::find_row(sheet, key)
            .map(|(_, r)| value_text(r))
            .filter(|t| !t.trim().is_empty())
    };
    let is_key_row = |key: &str| {
        face.lines
            .iter()
            .any(|l| l.tier == Tier::Key && key_line_names(l, key))
    };
    let mut out = Vec::new();
    for fact in face.facts {
        let part = match fact {
            Fact::What => sheet.header.what.as_ref().map(|w| plain(super::what_words(w))),
            Fact::Location => sheet
                .header
                .location
                .clone()
                .filter(|l| !l.is_empty())
                .map(|l| FactPart {
                    go: Some(l.clone()),
                    text: l,
                }),
            Fact::Structure => sheet
                .header
                .structure_summary
                .clone()
                .filter(|s| !s.is_empty())
                .map(plain),
            Fact::Row(keys) => keys
                .iter()
                .filter(|k| !is_key_row(k))
                .find_map(|k| row_text(k).map(|t| (*k, t)))
                .map(|(k, t)| match super::find_row(sheet, k) {
                    Some((_, r)) if matches!(r.ty.inner(), super::FieldType::Enum { .. }) => {
                        plain(strings::choice_text(&t))
                    }
                    // A tagged value says its form, not its members (the bus line, not its cable and plugs).
                    Some((s, r)) if matches!(r.ty.inner(), super::FieldType::Variant(_)) => match &r.value {
                        super::RowValue::One {
                            json: serde_json::Value::Object(m),
                            ..
                        } if m.len() == 1 => {
                            let tag = m.keys().next().cloned().unwrap_or_default();
                            let composite = matches!(
                                r.ty.inner(),
                                super::FieldType::Variant(forms) if forms.iter().any(|f| f.name == tag
                                    && matches!(f.payload, Some(super::FieldType::Group(_))))
                            );
                            plain(if composite {
                                strings::field_choice_text(&s.kind, &r.path, &tag)
                            } else {
                                t
                            })
                        }
                        _ => plain(t),
                    },
                    _ => plain(t),
                }),
            // A fitting screwed into a port: which one in which port, no tube's two ends.
            Fact::Ends if let Some((_, place)) = &sheet.header.thing => Some(plain(strings::render(place))),
            Fact::Ends => match (row_text("connection/a"), row_text("connection/b")) {
                (Some(a), Some(b)) => Some(plain(format!("{a} \u{2192} {b}"))),
                _ => None,
            },
            Fact::Thing => sheet
                .header
                .thing
                .as_ref()
                .map(|(_, line)| plain(strings::render(line)))
                .filter(|p| !p.text.is_empty()),
            Fact::Unprinted => sheet.header.unprinted.as_deref().map(|kind| {
                out.push(plain(strings::text(key!("badge-not-printed")).to_owned()));
                plain(ew_api::report_fills(kind, strings::rule_language()))
            }),
        };
        out.extend(part);
    }
    out
}

/// What an empty Key row `row` says in place of its value (its act, "Assign part…"); `None` for a row that is not an
/// empty Key row of its sheet's face with an act.
pub fn empty_act(sheet: &PropertySheet, row: &PropRow) -> Option<&'static str> {
    if !value_text(row).trim().is_empty() {
        return None;
    }
    let key = generic_key(&row.key);
    face_of(sheet)
        .lines
        .iter()
        .find(|l| l.tier == Tier::Key && key_line_names(l, &key))
        .and_then(|l| l.empty)
        .map(strings::text)
}

/// An example of what the field of `row` takes, shown under it while it has the focus: a potential's Voltage, between
/// the phases for L1, L2 and L3 (doc 08 §14.4 rule 6).
pub fn example(sheet: &PropertySheet, row: &PropRow) -> Option<&'static str> {
    if row.key != "potential_def/voltage" {
        return None;
    }
    let phase = super::find_row(sheet, "potential_def/ptype").is_some_and(|(_, r)| {
        matches!(&r.value, super::RowValue::One { json, .. } if json.as_str()
            .is_some_and(|w| ["l1", "l2", "l3"].iter().any(|x| w.eq_ignore_ascii_case(x))))
    });
    Some(strings::text(if phase {
        key!("props-example-voltage-phases")
    } else {
        key!("props-example-voltage")
    }))
}

/// Whether the Key line `line` names the row of generic key `key` by its key.
fn key_line_names(line: &Line, key: &str) -> bool {
    match line.at {
        At::Only(k) => k == key,
        At::Row(k) => under(key, k),
        At::Category(_) | At::Own => false,
    }
}
