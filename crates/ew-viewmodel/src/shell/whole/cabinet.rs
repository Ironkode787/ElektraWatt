// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cabinet area's face: what it offers the frame, the other areas and the window, one forward each through
//! cabinet's lens (ADR-0035 amendment 5, decision 6, test 6).

use std::sync::Arc;

use ew_api::output::{PanelPlacement, PanelTables, SurfaceOffer, Uuid};

use super::Whole;
use crate::canvas::CanvasPage;
use crate::properties::Card;
use crate::shell::cabinet;
use crate::shell::cabinet::features::GlandNote;
use crate::shell::cabinet::layout::PlaceCard;
use crate::shell::cabinet::surfaces::SurfaceRows;
use crate::shell::cabinet::{CabinetMarks, DuctPieceMark};
use crate::shell::{CardOrigin, Outcome};
use crate::tools::LayoutOptions;

impl Whole {
    /// cabinet's `add_view_legend`.
    pub(in crate::shell) fn add_view_legend(&mut self) {
        self.lens_mut::<cabinet::State>().add_view_legend()
    }
    /// cabinet's `after_layout_commit`.
    pub(in crate::shell) fn after_layout_commit(&mut self) {
        self.lens_mut::<cabinet::State>().after_layout_commit()
    }
    /// cabinet's `apply_cabinet_origin`.
    pub(in crate::shell) fn apply_cabinet_origin(&mut self, card: Card) -> Outcome {
        self.lens_mut::<cabinet::State>().apply_cabinet_origin(card)
    }
    /// cabinet's `arrange_moves`.
    pub fn arrange_moves(&self, group: usize) -> Vec<([i64; 4], [i64; 4])> {
        self.lens::<cabinet::State>().arrange_moves(group)
    }
    /// cabinet's `arrange_page`.
    pub fn arrange_page(&self, group: usize) -> Option<Arc<CanvasPage>> {
        self.lens::<cabinet::State>().arrange_page(group)
    }
    /// cabinet's `arrange_shown`.
    pub(in crate::shell) fn arrange_shown(&self) -> bool {
        self.lens::<cabinet::State>().arrange_shown()
    }
    /// cabinet's `bind_surface_to_current_page`.
    pub(in crate::shell) fn bind_surface_to_current_page(
        &mut self,
        given: &str,
        prior_steps: usize,
    ) -> Outcome {
        self.lens_mut::<cabinet::State>()
            .bind_surface_to_current_page(given, prior_steps)
    }
    /// cabinet's `cabinet_card_lead`.
    pub(in crate::shell) fn cabinet_card_lead<'a>(&self, origin: &'a CardOrigin) -> Option<&'a ew_api::Text> {
        self.lens::<cabinet::State>().cabinet_card_lead(origin)
    }
    /// cabinet's `cabinet_marks`.
    pub fn cabinet_marks(&self, group: usize) -> CabinetMarks {
        self.lens::<cabinet::State>().cabinet_marks(group)
    }
    /// cabinet's `cabinet_route_card`.
    pub(in crate::shell) fn cabinet_route_card(&mut self, folio: &str, all: bool) -> Outcome {
        self.lens_mut::<cabinet::State>().cabinet_route_card(folio, all)
    }
    /// cabinet's `cabinet_way_wire`.
    pub fn cabinet_way_wire(&self, group: usize, i: usize) -> Option<Uuid> {
        self.lens::<cabinet::State>().cabinet_way_wire(group, i)
    }
    /// cabinet's `draw_card`.
    pub fn draw_card(&self) -> Option<crate::tools::DrawCard> {
        self.lens::<cabinet::State>().draw_card()
    }
    /// cabinet's `draw_part_offers`.
    pub fn draw_part_offers(&self, kind: &str) -> Vec<crate::tools::DrawPart> {
        self.lens::<cabinet::State>().draw_part_offers(kind)
    }
    /// cabinet's `enclosure_choice`.
    pub fn enclosure_choice(&self) -> Option<(String, bool, bool, Option<String>)> {
        self.lens::<cabinet::State>().enclosure_choice()
    }
    /// cabinet's `enclosure_form_notes`.
    pub fn enclosure_form_notes(&self) -> Vec<String> {
        self.lens::<cabinet::State>().enclosure_form_notes()
    }
    /// cabinet's `enclosure_part_card`.
    pub(in crate::shell) fn enclosure_part_card(
        &mut self,
        plan: ew_api::output::EnclosurePartPlan,
    ) -> Outcome {
        self.lens_mut::<cabinet::State>().enclosure_part_card(plan)
    }
    /// cabinet's `enclosure_part_choices`.
    pub(in crate::shell) fn enclosure_part_choices(
        &self,
        location: &str,
    ) -> (Vec<(String, String)>, Option<String>) {
        self.lens::<cabinet::State>().enclosure_part_choices(location)
    }
    /// cabinet's `enclosure_part_made`.
    pub(in crate::shell) fn enclosure_part_made(
        &mut self,
        form: crate::shell::FormDialog,
        copy: Option<Uuid>,
    ) {
        self.lens_mut::<cabinet::State>().enclosure_part_made(form, copy)
    }
    /// cabinet's `focused_page_id`.
    pub(in crate::shell) fn focused_page_id(&self) -> Option<Uuid> {
        self.lens::<cabinet::State>().focused_page_id()
    }
    /// cabinet's `gland_note`.
    pub fn gland_note(&self) -> Option<GlandNote> {
        self.lens::<cabinet::State>().gland_note()
    }
    /// cabinet's `glands_place`.
    pub(in crate::shell) fn glands_place(
        &mut self,
        list: Option<&str>,
        dropped: Option<(i64, i64)>,
        measured: (Option<i128>, Option<i128>),
    ) -> Outcome {
        self.lens_mut::<cabinet::State>()
            .glands_place(list, dropped, measured)
    }
    /// cabinet's `has_surface_offers`.
    pub fn has_surface_offers(&self) -> bool {
        self.lens::<cabinet::State>().has_surface_offers()
    }
    /// cabinet's `label_under_pointer`.
    pub fn label_under_pointer(&self) -> bool {
        self.lens::<cabinet::State>().label_under_pointer()
    }
    /// cabinet's `layout_card_options`.
    pub fn layout_card_options(&self) -> LayoutOptions {
        self.lens::<cabinet::State>().layout_card_options()
    }
    /// cabinet's `layout_enter`.
    pub(in crate::shell) fn layout_enter(&mut self) -> Outcome {
        self.lens_mut::<cabinet::State>().layout_enter()
    }
    /// cabinet's `layout_live_text`.
    pub fn layout_live_text(&self) -> Option<String> {
        self.lens::<cabinet::State>().layout_live_text()
    }
    /// cabinet's `layout_options`.
    pub fn layout_options(&self) -> LayoutOptions {
        self.lens::<cabinet::State>().layout_options()
    }
    /// cabinet's `layout_options_shown`.
    pub fn layout_options_shown(&self) -> bool {
        self.lens::<cabinet::State>().layout_options_shown()
    }
    /// cabinet's `layout_place_card`.
    pub fn layout_place_card(&self) -> Option<PlaceCard> {
        self.lens::<cabinet::State>().layout_place_card()
    }
    /// cabinet's `layout_predicted_poses`.
    pub fn layout_predicted_poses(&self) -> Vec<(Uuid, (i64, i64, u8))> {
        self.lens::<cabinet::State>().layout_predicted_poses()
    }
    /// cabinet's `layout_turn_refusal`.
    pub(in crate::shell) fn layout_turn_refusal(&self) -> String {
        self.lens::<cabinet::State>().layout_turn_refusal()
    }
    /// cabinet's `legend_offer`.
    pub fn legend_offer(&self) -> ew_api::output::LegendOffer {
        self.lens::<cabinet::State>().legend_offer()
    }
    /// cabinet's `panel_tables`.
    pub fn panel_tables(&self) -> Option<Arc<PanelTables>> {
        self.lens::<cabinet::State>().panel_tables()
    }
    /// cabinet's `place_layout_device`.
    pub(in crate::shell) fn place_layout_device(
        &mut self,
        device: Uuid,
        part: Option<Uuid>,
        added: Option<u16>,
        by_key: bool,
    ) -> Outcome {
        self.lens_mut::<cabinet::State>()
            .place_layout_device(device, part, added, by_key)
    }
    /// cabinet's `locate_ticks`.
    pub(in crate::shell) fn locate_ticks(&self, location: &str) -> Vec<String> {
        self.lens::<cabinet::State>().locate_ticks(location)
    }

    /// cabinet's `proposed_location_code`.
    pub(in crate::shell) fn proposed_location_code(&self) -> String {
        self.lens::<cabinet::State>().proposed_location_code()
    }
    /// cabinet's `say_stale_ways`.
    pub(in crate::shell) fn say_stale_ways(&mut self, before: usize, said: Option<String>) {
        self.lens_mut::<cabinet::State>().say_stale_ways(before, said)
    }
    /// cabinet's `say_taken_off`.
    pub(in crate::shell) fn say_taken_off(&mut self, tags: &[String]) {
        self.lens_mut::<cabinet::State>().say_taken_off(tags)
    }
    /// cabinet's `selected_duct_marks`.
    pub fn selected_duct_marks(&self, group: usize) -> Vec<DuctPieceMark> {
        self.lens::<cabinet::State>().selected_duct_marks(group)
    }
    /// cabinet's `selected_placement`.
    pub(in crate::shell) fn selected_placement(&self) -> Option<(Arc<PanelTables>, PanelPlacement)> {
        self.lens::<cabinet::State>().selected_placement()
    }
    /// cabinet's `selected_placements`.
    pub fn selected_placements(&self) -> usize {
        self.lens::<cabinet::State>().selected_placements()
    }
    /// cabinet's `selected_rep_rows`.
    pub(crate) fn selected_rep_rows(&self) -> Vec<&ew_api::output::TableRep> {
        self.lens::<cabinet::State>().selected_rep_rows()
    }
    /// cabinet's `selected_rep_texts`.
    pub fn selected_rep_texts(&self) -> Option<(Uuid, Vec<ew_api::output::SlotTextBox>)> {
        self.lens::<cabinet::State>().selected_rep_texts()
    }
    /// cabinet's `selected_things`.
    pub(crate) fn selected_things(&self) -> Vec<ew_api::output::FaceThing> {
        self.lens::<cabinet::State>().selected_things()
    }
    /// cabinet's `selected_way_labels`.
    pub fn selected_way_labels(&self, group: usize) -> Vec<((i64, i64), String)> {
        self.lens::<cabinet::State>().selected_way_labels(group)
    }
    /// cabinet's `selected_ways`.
    pub fn selected_ways(&self, group: usize) -> Vec<(Vec<(i64, i64)>, bool)> {
        self.lens::<cabinet::State>().selected_ways(group)
    }
    /// cabinet's `stale_ways`.
    pub(in crate::shell) fn stale_ways(&self) -> usize {
        self.lens::<cabinet::State>().stale_ways()
    }
    /// cabinet's `surface_offers`.
    pub(crate) fn surface_offers(&self) -> Vec<SurfaceOffer> {
        self.lens::<cabinet::State>().surface_offers()
    }
    /// cabinet's `surface_rows`.
    pub fn surface_rows(&self) -> Option<SurfaceRows> {
        self.lens::<cabinet::State>().surface_rows()
    }
    /// cabinet's `text_under_pointer`.
    pub fn text_under_pointer(&self) -> Option<u16> {
        self.lens::<cabinet::State>().text_under_pointer()
    }
    /// cabinet's `thing_after`.
    pub(crate) fn thing_after(&self, step: i64) -> Option<Uuid> {
        self.lens::<cabinet::State>().thing_after(step)
    }
    /// cabinet's `typed_position_said`.
    pub(in crate::shell) fn typed_position_said(
        &self,
        panel: &PanelTables,
        before: &PanelPlacement,
        typed: i128,
    ) -> Option<String> {
        self.lens::<cabinet::State>()
            .typed_position_said(panel, before, typed)
    }
}
