// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The schematic area's face: what it offers the frame, the other areas and the window, one forward each through
//! schematic's lens (ADR-0035 amendment 5, decision 6, test 6).

use std::sync::Arc;

use ew_api::output::{PlaceCatalogue, Uuid};

use super::Whole;
use crate::actions::ActionItem;
use crate::shell::schematic;
use crate::shell::schematic::IpForms;
use crate::shell::schematic::drawing::TextPopup;
use crate::shell::tools::IpPoint;
use crate::shell::{FormDialog, Outcome};
use crate::strings::Key;
use crate::tools::black_box::BoxCpAt;
use crate::tools::{CanvasEvent, Chooser, Ghost, PartChoice, Picker, PickerMode, PortsOf, Tool, ToolCx};

impl Whole {
    /// schematic's `accessory_form_follow`.
    pub(in crate::shell) fn accessory_form_follow(&mut self, changed: &str) {
        self.lens_mut::<schematic::State>().accessory_form_follow(changed)
    }
    /// schematic's `act_open_picker`, with a mode that has no row of its own (Black box).
    pub(crate) fn act_open_picker(&mut self, mode: PickerMode) -> Outcome {
        self.lens_mut::<schematic::State>().act_open_picker(mode)
    }
    /// schematic's `after_ip_commit`.
    pub(in crate::shell) fn after_ip_commit(&mut self) {
        self.lens_mut::<schematic::State>().after_ip_commit()
    }
    /// schematic's `announce_place`.
    pub(in crate::shell) fn announce_place(&mut self) {
        self.lens_mut::<schematic::State>().announce_place()
    }
    /// schematic's `arm_part_ports`.
    pub(in crate::shell) fn arm_part_ports(
        &mut self,
        cat: &PlaceCatalogue,
        choice: PartChoice,
        letter: Option<String>,
    ) -> Outcome {
        self.lens_mut::<schematic::State>()
            .arm_part_ports(cat, choice, letter)
    }
    /// schematic's `arm_part`.
    pub(in crate::shell) fn arm_part(
        &mut self,
        choice: PartChoice,
        template: u16,
        letter: Option<String>,
    ) -> Outcome {
        self.lens_mut::<schematic::State>()
            .arm_part(choice, template, letter)
    }
    /// schematic's `arm_ports`.
    pub(in crate::shell) fn arm_ports(
        &mut self,
        cat: &PlaceCatalogue,
        of: PortsOf,
        interfaces: &[ew_api::output::CatalogueInterface],
        shape: ew_api::output::BusSymbolShape,
    ) -> Outcome {
        self.lens_mut::<schematic::State>()
            .arm_ports(cat, of, interfaces, shape)
    }
    /// schematic's `arm_terminal_box`.
    pub(in crate::shell) fn arm_terminal_box(&mut self, terminal: Uuid) -> Outcome {
        self.lens_mut::<schematic::State>().arm_terminal_box(terminal)
    }
    /// schematic's `bus_cable_chosen`.
    pub(in crate::shell) fn bus_cable_chosen(&mut self, value: &str) {
        self.lens_mut::<schematic::State>().bus_cable_chosen(value)
    }
    /// schematic's `bus_part_made`.
    pub(in crate::shell) fn bus_part_made(
        &mut self,
        form: FormDialog,
        copy: Option<Uuid>,
        field: &'static str,
    ) {
        self.lens_mut::<schematic::State>()
            .bus_part_made(form, copy, field)
    }
    /// schematic's `cable_row_wires`.
    pub(in crate::shell) fn cable_row_wires(&self) -> Vec<Uuid> {
        self.lens::<schematic::State>().cable_row_wires()
    }
    /// schematic's `cable_part_note`.
    pub(in crate::shell) fn cable_part_note(&self, form: &crate::shell::FormDialog) -> Option<String> {
        self.lens::<schematic::State>().cable_part_note(form)
    }
    /// schematic's `cable_shield_notes`.
    pub(in crate::shell) fn cable_shield_notes(&self, form: &crate::shell::FormDialog) -> Vec<String> {
        self.lens::<schematic::State>().cable_shield_notes(form)
    }
    /// schematic's `cable_size_note`.
    pub(in crate::shell) fn cable_size_note(&self, form: &crate::shell::FormDialog) -> Option<String> {
        self.lens::<schematic::State>().cable_size_note(form)
    }
    /// schematic's `cable_option_heading`.
    pub(in crate::shell) fn cable_option_heading(
        &self,
        form: &crate::shell::FormDialog,
        choice: &str,
    ) -> Option<String> {
        self.lens::<schematic::State>().cable_option_heading(form, choice)
    }
    /// schematic's `cable_tick_set`.
    pub(in crate::shell) fn cable_tick_set(&self) -> bool {
        self.lens::<schematic::State>().cable_tick_set()
    }
    /// schematic's `cable_type_made`.
    pub(in crate::shell) fn cable_type_made(&mut self, form: FormDialog, copy: Option<Uuid>) {
        self.lens_mut::<schematic::State>().cable_type_made(form, copy)
    }
    /// schematic's `catalogue`.
    pub(in crate::shell) fn catalogue(&mut self) -> Option<Arc<PlaceCatalogue>> {
        self.lens_mut::<schematic::State>().catalogue()
    }
    /// schematic's `chooser`.
    pub fn chooser(&self) -> Option<&Chooser> {
        self.lens::<schematic::State>().chooser()
    }
    /// schematic's `chooser_object`.
    pub fn chooser_object(&self) -> Option<ew_dl::EntityRef> {
        self.lens::<schematic::State>().chooser_object()
    }
    /// schematic's `commit_to_strip`.
    pub(in crate::shell) fn commit_to_strip(
        &mut self,
        cmd: &ew_api::AnyCommand,
        terminals: &[Uuid],
    ) -> Outcome {
        self.lens_mut::<schematic::State>()
            .commit_to_strip(cmd, terminals)
    }
    /// schematic's `commit_from_host`.
    pub(in crate::shell) fn commit_from_host(&mut self, cmd: &dyn ew_api::DynCommand) -> Outcome {
        self.lens_mut::<schematic::State>().commit_from_host(cmd)
    }
    /// schematic's `delete_strip_rows`.
    pub(in crate::shell) fn delete_strip_rows(&mut self) -> Option<Outcome> {
        self.lens_mut::<schematic::State>().delete_strip_rows()
    }
    /// schematic's `device_row_what`.
    pub(in crate::shell) fn device_row_what(&self, device: Uuid) -> String {
        self.lens::<schematic::State>().device_row_what(device)
    }
    /// schematic's `device_tag_label`.
    pub fn device_tag_label(&self, device: Uuid, tag: &str) -> String {
        self.lens::<schematic::State>().device_tag_label(device, tag)
    }
    /// schematic's `external_choices`.
    pub fn external_choices(&self) -> Vec<(String, String)> {
        self.lens::<schematic::State>().external_choices()
    }
    /// schematic's `ip_commit_refused`.
    pub(in crate::shell) fn ip_commit_refused(&mut self, out: Outcome) -> (Outcome, bool) {
        self.lens_mut::<schematic::State>().ip_commit_refused(out)
    }
    /// schematic's `ip_drop_refused`.
    pub(in crate::shell) fn ip_drop_refused(&mut self, ev: &CanvasEvent) -> Option<Outcome> {
        self.lens_mut::<schematic::State>().ip_drop_refused(ev)
    }
    /// schematic's `ip_forms`.
    pub(in crate::shell) fn ip_forms(&mut self) -> Result<IpForms, Outcome> {
        self.lens_mut::<schematic::State>().ip_forms()
    }
    /// schematic's `ip_placed_text`.
    pub(in crate::shell) fn ip_placed_text(&self, ip: &IpPoint<'_>, cell: bool) -> Option<String> {
        self.lens::<schematic::State>().ip_placed_text(ip, cell)
    }
    /// schematic's `ip_typed_name`.
    pub fn ip_typed_name(&self) -> Option<&str> {
        self.lens::<schematic::State>().ip_typed_name()
    }
    /// schematic's `join_device_ref`.
    pub(in crate::shell) fn join_device_ref(&self, text: &str) -> Result<Uuid, String> {
        self.lens::<schematic::State>().join_device_ref(text)
    }
    /// schematic's `mark_before_commit`.
    pub(in crate::shell) fn mark_before_commit(&mut self) {
        self.lens_mut::<schematic::State>().mark_before_commit()
    }
    /// schematic's `marker_fields`.
    pub fn marker_fields(&self) -> Option<(String, String)> {
        self.lens::<schematic::State>().marker_fields()
    }
    /// schematic's `picker`.
    pub fn picker(&self) -> Option<&Picker> {
        self.lens::<schematic::State>().picker()
    }
    /// schematic's `pin_for_wire`.
    pub(in crate::shell) fn pin_for_wire(&mut self, rep: ew_api::output::Uuid, pin: BoxCpAt) -> Outcome {
        self.lens_mut::<schematic::State>().pin_for_wire(rep, pin)
    }
    /// schematic's `place_needs_designation`.
    pub(in crate::shell) fn place_needs_designation(&mut self) -> bool {
        self.lens_mut::<schematic::State>().place_needs_designation()
    }
    /// schematic's `positions_card`.
    pub fn positions_card(&self) -> Option<crate::tools::PositionsCard> {
        self.lens::<schematic::State>().positions_card()
    }
    /// schematic's `potential_offer`.
    pub fn potential_offer(&self) -> Option<(String, String)> {
        self.lens::<schematic::State>().potential_offer()
    }
    /// schematic's `preview_refusal_in_hud`.
    pub fn preview_refusal_in_hud(&self) -> bool {
        self.lens::<schematic::State>().preview_refusal_in_hud()
    }
    /// schematic's `selected_bus_lines`.
    pub(in crate::shell) fn selected_bus_lines(&self) -> Vec<Uuid> {
        self.lens::<schematic::State>().selected_bus_lines()
    }
    /// schematic's `selected_wires`.
    pub(crate) fn selected_wires(&self) -> Vec<Uuid> {
        self.lens::<schematic::State>().selected_wires()
    }
    /// schematic's `select_put_on_page`.
    pub(in crate::shell) fn select_put_on_page(&mut self, before: Option<&ew_api::output::PageTables>) {
        self.lens_mut::<schematic::State>().select_put_on_page(before)
    }
    /// schematic's `set_cable_tick`.
    pub(in crate::shell) fn set_cable_tick(&mut self) {
        self.lens_mut::<schematic::State>().set_cable_tick()
    }
    /// schematic's `strip_editor_shown`.
    pub(crate) fn strip_editor_shown(&self) -> Result<(), Key<'static>> {
        self.lens::<schematic::State>().strip_editor_shown()
    }
    /// schematic's `supply_in_item`.
    pub fn supply_in_item(&self) -> Option<ActionItem> {
        self.lens::<schematic::State>().supply_in_item()
    }
    /// schematic's `supply_in_link`.
    pub fn supply_in_link(&self) -> Option<ActionItem> {
        self.lens::<schematic::State>().supply_in_link()
    }
    /// schematic's `element_link`.
    pub fn element_link(&self) -> Option<ActionItem> {
        self.lens::<schematic::State>().element_link()
    }
    /// schematic's `element_to_say`.
    pub(crate) fn element_to_say(&self) -> bool {
        self.lens::<schematic::State>().element_to_say()
    }
    /// schematic's `element_form_follow`.
    pub(in crate::shell) fn element_form_follow(&mut self, changed: &str) {
        self.lens_mut::<schematic::State>().element_form_follow(changed)
    }
    /// schematic's `potential_picked`.
    pub(crate) fn potential_picked(&self) -> Option<Uuid> {
        self.lens::<schematic::State>().potential_picked()
    }
    /// schematic's `supply_places_selected`.
    pub(crate) fn supply_places_selected(&self) -> bool {
        self.lens::<schematic::State>().supply_places_selected()
    }
    /// schematic's `floating_supply`.
    pub(in crate::shell) fn floating_supply(&self) -> Option<crate::shell::forms::FormDialog> {
        self.lens::<schematic::State>().floating_supply()
    }
    /// schematic's `supply_form_back`.
    pub(in crate::shell) fn supply_form_back(&mut self) -> bool {
        self.lens_mut::<schematic::State>().supply_form_back()
    }
    /// schematic's `supply_notice`.
    pub fn supply_notice(&self) -> Option<String> {
        self.lens::<schematic::State>().supply_notice()
    }
    /// schematic's `supply_place_from_tool`.
    pub(in crate::shell) fn supply_place_from_tool(&mut self, at: (i64, i64)) -> Outcome {
        self.lens_mut::<schematic::State>().supply_place_from_tool(at)
    }
    /// schematic's `ip_goes_on`.
    pub(in crate::shell) fn ip_goes_on(&mut self) -> bool {
        self.lens_mut::<schematic::State>().ip_goes_on()
    }
    /// schematic's `sync_ip_project`.
    pub(in crate::shell) fn sync_ip_project(&mut self) {
        self.lens_mut::<schematic::State>().sync_ip_project()
    }
    /// schematic's `terminal_form_follow`.
    pub(in crate::shell) fn terminal_form_follow(&mut self, changed: &str) {
        self.lens_mut::<schematic::State>().terminal_form_follow(changed)
    }
    /// schematic's `terminal_part_note`.
    pub(in crate::shell) fn terminal_part_note(&self) -> Option<String> {
        self.lens::<schematic::State>().terminal_part_note()
    }
    /// schematic's `text_bind`.
    pub fn text_bind(&self) -> Option<String> {
        self.lens::<schematic::State>().text_bind()
    }
    /// schematic's `text_edit_target`.
    pub(crate) fn text_edit_target(&self) -> Result<(ew_api::output::Uuid, (i64, i64)), Key<'static>> {
        self.lens::<schematic::State>().text_edit_target()
    }
    /// schematic's `text_popup`.
    pub fn text_popup(&self) -> Option<TextPopup> {
        self.lens::<schematic::State>().text_popup()
    }
    /// schematic's `tool_ghost`.
    pub fn tool_ghost(&self) -> Option<Ghost> {
        self.lens::<schematic::State>().tool_ghost()
    }
    /// schematic's `with_tool`.
    pub(in crate::shell) fn with_tool<R>(
        &mut self,
        f: impl FnOnce(&mut dyn Tool, &ToolCx<'_>) -> R,
    ) -> Option<R> {
        self.lens_mut::<schematic::State>().with_tool(f)
    }
    /// schematic's `structure_box_texts`.
    pub fn structure_box_texts(&self) -> Option<(String, String)> {
        self.lens::<schematic::State>().structure_box_texts()
    }
}
