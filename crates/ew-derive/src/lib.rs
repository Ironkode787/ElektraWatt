// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! All domain queries and the tracked-read context `Q` (ARCH §6, ADR-0002, ADR-0003).
//!
//! # Shape
//!
//! A derived value is a pure function over a tracked-read context (ADR-0002 decision 1):
//!
//! ```text
//! trait Query { type Key; type Value; const FAMILY; const POLICY; fn run(q: &Q, key: &Key) -> Arc<Value>; }
//! q.get::<DeviceTag>(dev)            // cached per Q, cycle-checked, reported to the tracker
//! q.try_get::<StructureOf>(parent)   // the same, but a cycle is an Err(Cycle), never a panic
//! q.devices().get(id)                // a tracked row read
//! q.idx().reps_by_page(page)         // a tracked index-bucket read
//! ```
//!
//! Phase 1 is **cold** (ADR-0002 decision 2): every family is computed on demand and cached only for the
//! lifetime of one [`Q`]. Each family declares its initial [`Policy`] (ARCH §6.4) for the memo engine of
//! the next phase, and every read is reported (to the memo store, and to a [`RecordingTracker`] when one is given), so that
//! `ew-memo` can record dependencies without any change to query code.
//!
//! # How "an untracked read does not compile" is kept (ARCH §3 rule 1, ADR-0002 amendment 2)
//!
//! - `ew-model`'s raw read API exists only with its `raw-read` feature, which this crate, `ew-commands`
//!   and `ew-store` alone enable on normal edges; the generated `clippy.toml` refuses a use of it elsewhere.
//! - A query receives `&Q` and nothing else. `Q` owns its snapshot privately; no method or field of `Q`,
//!   [`TableView`] or [`IdxView`] hands out the `Model`, a raw `Table`, a raw index or an `Op`, so code
//!   holding only `&Q` cannot read untracked (the `compile_fail` example on [`Q`] and
//!   `tests/api.rs` guard it).
//! - Untracked state stays out of reach as well: `Q`'s `Debug` prints no revision, and the evaluated keys are read
//!   through [`Q::diagnostics`], which takes `&mut Q` (a second `compile_fail` example guards it). A
//!   [`DeriveNote`] is part of the value that holds it, where a rule reads it.
//! - The public surface of this crate carries no `Model` except as the input of [`Q::new`].
//!
//! # Families
//!
//! A family is a type that implements [`Query`]; its `FAMILY` name labels it in statistics, notes and
//! `ew verify-derived`, and its `POLICY` says whether a memo store keeps it. A `Q` whose request cache meets
//! two query types with one family name panics (the cache keys families by name).
//!
//! # Determinism
//!
//! No hash map feeds a result, no float is used, and orders are total (IDs break ties), so two `Q`s over
//! equal models give equal values (NFR-REL-07, FR-NUM-028).

#![forbid(unsafe_code)]
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

// `TEXTS`, `KEYS`, `SOURCES`, `text!` and `key!`, before the modules that name a key.
ew_l10n::texts!(crate);

mod accessories;
/// Air consumption and force (doc 11 §5.7); its paths of a cylinder's sizes, `air::PISTON`, are Edit part…'s fields.
pub mod air;
mod assembly;
mod bom;
mod bond_carrier;
pub mod box_edges;
mod bus;
mod bus_symbol;
mod cell;
mod channel_index;
mod component;
mod consumables;
mod cp_point;
mod cps;
mod cut_list;
mod drawn_path;
pub mod drive_column;
mod flow;
mod flow_distance;
mod fluid;
mod fluid_fittings;
mod fluid_media;
mod fluid_printed;
mod fluid_rows;
mod imported_drawing;
mod index;
mod ip;
mod items;
mod joins;
// The layout's pure geometry, the compatibility table and the pose validator
mod labels;
pub mod layout;
mod lead;
mod links;
mod marking;
mod memo_keys;
mod memo_store;
mod names;
mod nets;
mod note;
mod numbering;
mod own_values;
mod pages;
pub mod part_fields;
mod part_fit;
pub mod part_lay;
mod part_pins;
mod part_text;
mod pattern;
mod piece_symbol;
mod plc;
mod port_ends;
mod potentials;
mod profile;
mod protection;
mod q;
mod query;
mod rep_row;
mod rework;
mod sensors;
mod settings;
mod signal_way;
mod slot_place;
mod slot_words;
mod stitch;
mod strip_assembly;
mod strip_bridges;
mod structure;
mod supply;
mod tag;
mod terminal_side;
pub mod text;
mod text_frame;
mod title_block;
mod toc;
mod tracker;
mod treatment;
mod valve_cells;
mod wire_profile;
mod wire_props;
mod wire_record;
mod wires;
mod xref;
mod xref_format;

pub use accessories::{
    BracketFrom, DeclaredBracket, DerivedAccessory, PartAccessories, StripBracket, accessory_copy,
    accessory_part, bracket_count, carrier_accessories, declared_bracket, is_strip_end_bracket_accessory,
    part_brings, placed_brackets, strip_accessories, strip_bracket,
};
pub use air::{
    ActuatorAir, AirRows, AirRowsV, Elsewhere, NotCounted, P_ATM, PortPressure, Supply, UnitAir, ValveFlow,
    leakage, litres, load_warning, newtons, percent,
};
pub use assembly::{
    AssemblyBreakMarks, BreakSide, assembly_members, device_descendants, order_code_part, order_code_text,
    overview_rep, overview_start_page,
};
pub use bom::{
    BomMode, BomRow, BomRows, Counted, CountedFrom, DevicePartLines, LineSource, PartLine, TubePart,
    TubePartLines, bus_line_laid,
};
pub use cell::{
    Cell, CellOf, FrameGridOf, FrameSettings, FrameSettingsValue, RepAnchorCell, anchor_point,
    anchor_point_of, cell_in_grid, column_label, default_frame_grid, frame_form_from_settings, frame_form_of,
    frame_grid, in_drawing_area, page_frame_form, prints_cells, row_label, starter_form,
};
pub use channel_index::{ChannelsByCp, ChannelsByModule, ModuleChannelIds};
pub use consumables::{
    Consumables, EndForm, EndUse, MarkerUse, WireUse, consumable_rows, wires_without_part,
};
pub use cp_point::{
    RepDrawnCp, cp_cell, cp_end, cp_point, cp_rep, rep_cp_end, rep_drawn_cps, rep_point, segment_point,
    strip_segment_of, strip_terminal_end, terminal_drawn_function,
};
pub use cps::{
    ClampData, Cp, FunctionCps, actuator_working_ports, base_cp_designation, cp_level, ports_of_role,
    terminal_levels,
};
pub use cut_list::{
    CUT_INCREMENT, CutFor, CutGroup, CutRow, CutWhat, OrderLength, carrier_cuts, cut_rows, cut_to,
};
pub use drawn_path::{
    dir_vertical, drawn_path, on_segment, oriented_dir, page_grid, read_connection, read_junction,
    stored_path,
};
pub use imported_drawing::{DrawnNumber, imported_numbers, keeps_imported_drawing, names_and};
pub use part_fit::{
    ContactMisfit, Misfit, counts_cores, fit_report, kind_misfit, kind_stands, kind_stands_many, use_fit,
};
pub use part_pins::{
    Former, OwnFunction, PartPin, TakenPiece, formers, new_pieces, own_function, part_lacks_contact,
    part_pins, pieces_after, pin_names,
};
pub use piece_symbol::{piece_symbol_copy, placed_symbol};
// The derived-index families of the connectivity (ARCH §6.3 rule 5) and the interruption-point
// pairing split out of the stitch graph.
pub use index::{
    BondIndex, BondVias, DefPoints, Index, IpFunctions, Link, PageIds, PagelessLinks, RailTerminals,
};
pub use ip::{IpInfoOf, IpPairing, IpPairingQ};
// Page items and structure boxes, derived.
pub use items::{
    BINDABLE, CableMark, IpStructure, PageWireNumbers, RepStructureBox, SYMBOL_BINDABLE, bound_text,
    box_caption, box_keeps, cable_mark, cable_type, connection_marker, connection_number, connection_wire,
    effective_marker_text, free_text, group_marker, grouped_connections, live_connections, marker_mode,
    outline_area2, outline_contains, shows_marker, strips_named_on,
};
pub use joins::{JoinWiring, cp_device, cp_label, cp_label_with, cp_pin, cp_tag_from, wire_join};
pub use links::{
    BondPathsQ, DeclaredLink, FunctionLinksOf, RailBondsQ, RailLocation, RailTerminalOf, device_location,
    joined_points, own_locations,
};
pub use memo_keys::{MemoInput, PartKey};
pub use memo_store::MemoStore;
// The carrier of a 0 V–PE bond (EW-POT-001's quick fix).
pub use bond_carrier::{BondCarrierQ, Carrier};
// The bus model's derived data.
pub use bus::{
    BusSegment, BusSegments, NetMaster, NetMembers, NetMembersOf, SegmentMember, built_bus_segments,
    built_termination, bus_address_text, bus_core_ends, bus_core_pins, bus_end_label, bus_termination_text,
    bus_word, cable_bus_line, external_partner_text, net_address_text, port_termination,
    potential_member_count, station_bus_address,
};
pub use bus_symbol::{
    BusInterface, DrawnRows, DrawnSymbol, bus_interfaces, bus_part, bus_pins, bus_symbol, carried_symbol,
    compartment_address, drawn, has_bus_ports, interface_words, is_bus_copy, is_bus_symbol, own_bus_symbol,
    part_bus_symbol, socket_mismatch, texts_clear,
};
pub use drive_column::{FieldFit, Growth, field_fit};
pub use flow::{Feeder, Flow, FlowBfs, FlowEntry, Load, PotentialFlow, Upstream, final_type};
pub use flow_distance::{CpFlowDistanceOf, CpFlowDistances};
pub use fluid::{
    FluidNets, FluidTube, FluidTubes, Galleries, PartPositions, PositionCount, SetOnTube, ValvePort,
    ValveSlot, ValveSlots, counted_state, divides_over, fluid_reach, gallery_tap, holds_valve_position,
    in_module_row, is_fitted, is_fitting, is_fluid, is_valve_terminal, open_working_ports, parent_chain,
    position_count, position_range_refusal, reached_device, scale_to_count, set_on_tube, tracked_process_tag,
    tracked_target, tube_of, typed_sum, valve_count, valve_functions, valve_positions,
};
pub use fluid_fittings::{
    FittingFrom, ListedEnd, NotProposed, OpenEnd, OpenTee, TubeTee, fits, fits_tee, fitting_data,
    fitting_end, fitting_misfit, fitting_order, open_tees, port_data, port_disagreements, tube_end_line,
    tube_ends, tube_tees, wants_fitting,
};
pub use fluid_media::{
    Effective, MediumKey, MediumOrigin, MediumTransform, MediumZones, Overruled, TubePropsOf, TubeSource,
    effective_at, idle_regulator, is_regulator, medium_words, node_net, transform_of, unset_regulator,
};
pub use fluid_printed::{
    ClosedPort, FieldText, PortSize, all_closed_ports, closed_ports, cylinder_sizes, fluid_value,
    gallery_joined, is_plug_def, is_plug_part, module_lines, plug_size, port_size, text_with_value,
};
pub use fluid_rows::{
    MediumRows, TubeEnd, TubeLength, TubePlace, TubeRow, TubeRows, ValveTerminalRows, VtSlot, counter_tag,
    cut_allowance, is_blanking_plate, langs, line_kind_text, location_text, medium_kind_text, medium_text,
    part_number, port_role_text, tube_number_line, tube_spec_text, tube_tag, valve_function,
};
pub use names::{
    AttrConflict, DefAttr, PotentialAttrsOf, PotentialAttrsV, PotentialNameOf, PotentialNames, VoltageSide,
    cp_text, is_near, potential_named, ranked_defs, role_compatible, said_type, voltages_meet,
};
pub use nets::{CpRef, NetId, PageIpNets, PageLocalNets, ZeroVoltIps};
pub use note::{DeriveNote, NoteFact, SchemeIssue};
pub use numbering::{
    DrawnWire, WireNumber, WireNumbers, counter_label, counters_on_page, drawing_order, in_drawing_order,
    next_counter, numbers_on_open, orient_wire, page_counter, release_tubes, release_wires,
    released_counters_on_page, released_number, released_tube_numbers, released_wires,
    reserved_tube_counters, tube_ports, wire_page,
};
pub use pages::{
    GeneratedPage, Origin, PageEntry, PageKey, PageOrder, PageOrderV, PageRef, PageRefStructure, PageTitle,
    SectionStructure, drawn_page_key, folio_in_section, folio_label, free_folios, free_folios_after, map_ml,
    print_language, printed_tag, printed_text, section_ranks, text_in,
};
pub use part_text::{
    CableRoom, CableShort, CoreNeed, CorePlace, cable_room, cable_type_text, coil_voltage, core_needs,
    is_green_yellow, is_protective, lacks_part, main_part, manufacturer_copy, manufacturer_name,
    part_confidence, part_contacts, part_data_text, part_name, part_values, printed_number, printed_part,
    shield_end_off_earth, tech_data_text, tech_data_with_value, tech_value,
};
pub use pattern::{PatternError, expand_pattern};
pub use plc::{
    AddressIndex, AddressUse, ChannelAddr, ChannelAddresses, ChannelStates, ChannelTargets, ChannelTexts,
    ChannelsByTarget, EffectiveState, ModuleOrder, ModuleStart, ModuleStartOf, ModuleStarts, PlcAddressText,
    PlcAddressTexts, PlcRow, PlcRows, Slot, SolenoidPositions, SolenoidSlot, Start, address_example,
    address_profile, address_profile_named, builtin_profiles, canonical, channel_area, channel_data_type,
    channel_kind_word, channel_pin, coil_host, default_profile, driven_device, driven_text, iec_ident,
    iolink_device, is_iec_ident, module_io, module_part, module_slot, module_start_text, not_a_module,
    outputs_text, parse_plc_address, parse_plc_start, pin_pattern_error, pinned_profile, port_windows,
    position_outputs, process_tag_scheme, profile_of, profiles_at_hand, solenoid_channel, solenoid_coil,
    start_address_example, start_example, station_of, station_tree, stations, stored, symbol_template_error,
    unreadable_profile, valve_solenoids,
};
pub use port_ends::{
    Joint, JointMisfit, NoTurn, PortEnd, both_go_in, could_be_joint, end_form, joint_misfit, joint_words,
    joints, line_port, mounted_port, own_tube, part_closes, part_port_end, port_device, port_end,
    port_mounted, port_name, port_size_member, port_to_port, turnable,
};
pub use potentials::{
    Attr, AttrSource, BondLink, Component, NameSource, Partition, Potential, PotentialId, PotentialPartition,
    Signal, bonds_of_potential, bus_line_cables, bus_line_pages, potential_id_at, potential_part,
};
pub use profile::{
    CounterScope, NumberingScheme, NumberingSettingsOf, ProfileStatus, XrefFormat,
    by_version as profile_by_version, numbering_settings, scheme_for, shipped as shipped_profiles,
};
pub use protection::{
    ProjectSupply, Protected, Protection, Protector, Raised, Reach, StatedSupply, Supply as WireSupply,
    drawn_supply, is_protective_device, protected, raised_ratings, takes_current,
};
pub use q::{Cycle, IdxView, Q, TableView};
pub use query::{Changes, Policy, Query};
pub use rep_row::{Quiet, QuietSlotsOf, RepRows, RepRowsOf, slot_line, slot_prints, slot_quiet, text_is_set};
// The rework list between a release and now (doc 13 §3.5).
pub use rework::{
    BusCable, BusEnd, CarrierFate, Closed, CoreAt, FollowedFrom, LeftOut, LengthOf, MovedEnd, NotListed,
    PlugAt, ReworkAction, ReworkChange, ReworkItem, ReworkReason, ReworkScope, ReworkStep, ReworkSubject,
    Seat, SeatAt, WirePair, WorkshopSetting, end_label, rework, rework_scope, tube_changes, tube_end_part,
    wire_changes,
};
pub use settings::{
    DrawingSettingsQ, Member, SettingsIssue, SettingsMember, TextStyles,
    check_member as check_settings_member, company_codes, text_styles,
};
// Actuators and their cylinder sensors (doc 11 §3.4).
pub use sensors::{
    ActuatorRow, ActuatorRows, DrivenBy, FreeInput, MarkPlace, Mount, Mounts, SensorCell, SensorInput,
    SensorMounts, SensorWay, auto_function_text, channel_address_text, connecting_cables, driving_station,
    driving_valves, electrical_function, electrical_place, field_location, free_inputs, held_by, input_rep,
    input_text, input_words, is_actuator, is_actuator_def, leaves_at, mark_function, mount_of, mountable,
    part_mountable, position_rank, rep_place_text, round_free, sensor_input, sensor_mark_place, sensors_of,
    socket_text, through_words,
};
pub use signal_way::{WayStation, signal_ways, ways_of};
pub use slot_place::{
    SlotLine, align_parts, centre_radii, line_height, placed_align, slot_align, slot_angle, slot_places,
    transform_dir, turned_with_body, upright_angle,
};
pub use slot_words::{bus_part_words, port_box_label, slot_words};
pub use stitch::{EdgeKind, IpInfo, Level, PairMode, ShortSource, StitchGraph, StitchGraphQ};
pub use strip_assembly::{AssemblyItem, AssemblyItemKind, OnRail, StripAssembly, assembly_rows};
pub use strip_bridges::{BridgeGroup, StripBridges, bridge_groups, bridge_over, selected_decks};
pub use structure::{
    DevicesByStructure, NodePath, PAGE_ASPECTS, PageDisplayStructure, PageStructure, ResolvedSlot,
    ResolvedStructure, SlotSource, StructureOf, StructurePath, list_display_structure, node_code,
    page_assignment, project_heading, structure_order, structure_parent, structure_without_mount,
    wrong_aspect_sign,
};
pub use supply::{
    FedFrom, Feed, OutputVoltage, UnfedDevice, UnfedDevices, conductor_of_name, fed_from, first_drawn_at,
    is_return, is_return_output, is_supply_device, is_supply_mark, name_of_conductor, output_at,
    silent_channel, stated_voltage, supply_marks, supply_origin,
};
pub use tag::{
    DeviceTag, DisplayedTag, FormatIssue, MainFunction, MainRep, MainRepRows, Naming, Tag, TagSource,
    cable_connections, cable_connects, cable_core_page, format_issue, level_short_tag, list_names, list_tag,
    main_rep_with, numbering_format, part_levels, rep_level, rule_product, short_names, short_tag,
    tag_against,
};
pub use terminal_side::{StripSides, asked_side, field_side, strip_sides, told_side};
// How a value of the domain is printed.
pub use labels::{
    GENERIC_PROFILE, LabelColumn, LabelRecord, LabelRows, LabelSet, LabelTarget, label_profile, set_marker,
};
pub use lead::{
    LeadDevices, comes_with, core_colour, last_lead, last_wired_alike, lead_device, maker_made,
    part_by_the_metre, pre_assembled, wired_as_lead_of,
};
pub use marking::{
    MarkedBy, MarkerText, NotMarked, chars_needed, marker_end_text, marker_to_edit, shorten, wire_marker_part,
};
pub use text::{
    awg_gauge, bus_address, channel_address, channel_address_words, colour_code_text, colour_text, csa_text,
    csa_with_unit, mm_exact, mm_hundredth, mm_micro, mm_tenth, mm_tenth_float, mm_tenth_short, mm_truncated,
    potential_type_code, printed_measure, profile_colour_words, slot_short, slot_text, volts_text,
};
pub use text_frame::{TextFrame, shown_by_hand, slot_shown, tag_slot_shown, terminal_symbol, text_frame};
pub use title_block::{
    TbValue, TitleBlock, TitleBlockValues, current_revision, form_shows, last_changed_in,
    last_released_revision, open_revision, placeholder_paths, recorded_changed_pages,
};
pub use toc::{TocRow, TocRows};
pub use tracker::{DepKey, Recorded, RecordingTracker};
pub use treatment::{
    Assumed, ClampMatch, ConductorMatch, EndTreatment, RuleGives, TREATMENT_RULES, TreatedBy, TreatmentRule,
    Undecided, clamp_conductors, end_connection, end_through, rule_for, stock_part,
};
pub use valve_cells::{
    BREAK_ZIGZAG, CELL_STEPS, GALLERY_PORTS, PartFlow, PartRoom, PlugPin, SlotFrame, TerminalPart,
    box_part_frame, cell_extents, cell_part, cell_place, device_fits_terminal, drawn_at, drawn_parts,
    feeding_function, first_slotted_box, fits_terminal, flow_parts, graphics_x_extent, is_fluid_terminal,
    is_multipin_terminal, is_split, is_supply_def, part_cells, part_fits_terminal, part_positions, plug_pin,
    plug_pins, seated_symbol, seated_tag_at, solenoid_pin, tapping_function, terminal_cells, terminal_parts,
    terminal_supply, wired_solenoid_channel,
};
pub use wire_profile::{
    Attrs, ColourProfile, ProfileKey, ProfileRowFor, SizeProfile, WireProfilesQ, csa_short_of,
    current_table_basis, current_table_basis_text,
};
pub use wire_props::{
    ConnWireProps, EffectiveProps, EndClass, EndRating, EndScope, PropSource, Prov, ReturnRating, SizeRule,
    Unrated, WirePropsMap, WirePropsOf, own_csa, pick, required_rating, unfed_protection, unrated,
    wire_part_of, wire_props_below_overrides, wire_rating,
};
pub use wire_record::{
    EndRecord, WireLength, WireRecord, WireRecordFlags, WireRecordSet, core_name, leaves_cabinet, not_laid,
    wire_length,
};
pub use wires::{EndKind, PhysicalWire, PhysicalWiresOf, WireEnd};
// A wire's own values (doc 13 §2.3).
pub use own_values::{HandEnd, WireValues, hand_ends, members, wire_values, with_members};

// The report-pages provider hook of `page_order` and the drawn-page order.
pub use pages::{DrawnPageOrder, ReleaseDigests, ReportPagesProvider, release_digests};

// The constituent behind each level-7 wire value.

// Cross-references (relations, formats, texts) and the format token engine.
pub use xref::{
    TargetRole, XrefKind, XrefRelationOf, XrefSettingsOf, XrefTarget, XrefText, XrefTextOf,
    page_reference_room,
};
pub use xref_format::{ItemOptions, ItemValues, Rendered, XrefToken, parse_format, render_item};
