// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parts area's face: what it offers the frame, the other areas and the window, one forward each through parts'
//! lens (ADR-0035 amendment 5, decision 6, test 6).

use std::path::PathBuf;

use ew_api::catalog;
use ew_api::output::{LibraryCopyDetail, MacroDetail, MacroThumbnail, Uuid};
use ew_api::part_fields::PartLack;
use ew_api::parts::PartFound;
use ew_api::{PartSheet, symbols};
use serde_json::{Map, Value};

use super::Whole;
use crate::properties::Card;
use crate::shell::parts;
use crate::shell::parts::part_dialog::ReplaceWords;
use crate::shell::parts::parts_place::PartMenu;
use crate::shell::parts::stock::StockPlace;
use crate::shell::parts_map::PartsMap;
use crate::shell::parts_place_state::{ImportSet, ManySheet, Origin, PartsPlace};
use crate::shell::symbol_document::{Sheet, SymbolEditor};
use crate::shell::{MacroVariable, Outcome, Pending};

impl Whole {
    /// parts' `act_discipline_part_new`.
    pub(crate) fn act_discipline_part_new(&mut self, group: ew_api::parts::StartGroup) -> Outcome {
        self.lens_mut::<parts::State>().act_discipline_part_new(group)
    }
    /// parts' `add_open_part_to`.
    pub(in crate::shell) fn add_open_part_to(&mut self, device: &str) -> Outcome {
        self.lens_mut::<parts::State>().add_open_part_to(device)
    }
    /// parts' `apply_macro_card`.
    pub(in crate::shell) fn apply_macro_card(&mut self, card: Card) -> Outcome {
        self.lens_mut::<parts::State>().apply_macro_card(card)
    }
    /// parts' `arm_macro`.
    pub(in crate::shell) fn arm_macro(&mut self, key: &str) -> Outcome {
        self.lens_mut::<parts::State>().arm_macro(key)
    }
    /// parts' `arrange_box`.
    pub(in crate::shell) fn arrange_box(&mut self, part: Option<&str>) -> Outcome {
        self.lens_mut::<parts::State>().arrange_box(part)
    }
    /// parts' `ask_symbol_discard`.
    pub fn ask_symbol_discard(&mut self, action: &'static str, params: Value) -> Outcome {
        self.lens_mut::<parts::State>().ask_symbol_discard(action, params)
    }
    /// parts' `command_refused`.
    pub(in crate::shell) fn command_refused(&mut self, e: &ew_api::CmdError, out: Outcome) -> Outcome {
        self.lens_mut::<parts::State>().command_refused(e, out)
    }
    /// parts' `count_set`.
    pub(in crate::shell) fn count_set(&mut self) {
        self.lens_mut::<parts::State>().count_set()
    }
    /// parts' `device_part_card`.
    pub fn device_part_card(&self, device: ew_api::output::Uuid) -> Option<crate::part_card::PartCardView> {
        self.lens::<parts::State>().device_part_card(device)
    }
    /// parts' `part_dialog_devices`.
    pub(in crate::shell) fn part_dialog_devices(&self) -> Vec<Uuid> {
        self.lens::<parts::State>().part_dialog_devices()
    }
    /// parts' `part_element_link`.
    pub fn part_element_link(&self) -> Option<crate::actions::ActionItem> {
        self.lens::<parts::State>().part_element_link()
    }
    /// parts' `drawing_parts`.
    pub fn drawing_parts(&self) -> Vec<ew_api::piece_symbols::DrawnPart> {
        self.lens::<parts::State>().drawing_parts()
    }
    /// parts' `drawing_sample_tag`.
    pub fn drawing_sample_tag(&self) -> String {
        self.lens::<parts::State>().drawing_sample_tag()
    }
    /// parts' `enter_place`.
    pub(in crate::shell) fn enter_place(&mut self) {
        self.lens_mut::<parts::State>().enter_place()
    }
    /// parts' `import_set`.
    pub fn import_set(&self) -> Option<&ImportSet> {
        self.lens::<parts::State>().import_set()
    }
    /// parts' `kept_symbol_editor`.
    pub fn kept_symbol_editor(&self) -> Option<&SymbolEditor> {
        self.lens::<parts::State>().kept_symbol_editor()
    }
    /// parts' `libraries_update_count`.
    pub fn libraries_update_count(&self) -> usize {
        self.lens::<parts::State>().libraries_update_count()
    }
    /// parts' `library_copy_detail`.
    pub fn library_copy_detail(&self) -> Option<&LibraryCopyDetail> {
        self.lens::<parts::State>().library_copy_detail()
    }
    /// parts' `macro_detail`.
    pub fn macro_detail(&self) -> Option<&MacroDetail> {
        self.lens::<parts::State>().macro_detail()
    }
    /// parts' `macro_pages`.
    pub(in crate::shell) fn macro_pages(
        &self,
        p: &Map<String, Value>,
        of_macro: bool,
    ) -> Result<Vec<Uuid>, Outcome> {
        self.lens::<parts::State>().macro_pages(p, of_macro)
    }
    /// parts' `macro_place_from_tool`.
    pub(in crate::shell) fn macro_place_from_tool(&mut self, key: &str, at: (i64, i64)) -> Outcome {
        self.lens_mut::<parts::State>().macro_place_from_tool(key, at)
    }
    /// parts' `macro_thumbnail`.
    pub fn macro_thumbnail(&self) -> Option<&MacroThumbnail> {
        self.lens::<parts::State>().macro_thumbnail()
    }
    /// parts' `macro_variables`.
    pub fn macro_variables(&self) -> &[MacroVariable] {
        self.lens::<parts::State>().macro_variables()
    }
    /// parts' `many_sheet`.
    pub fn many_sheet(&self) -> Option<&ManySheet> {
        self.lens::<parts::State>().many_sheet()
    }
    /// parts' `new_page_with_grid`.
    pub(in crate::shell) fn new_page_with_grid(
        &mut self,
        grid: Value,
        title: Option<String>,
    ) -> Result<(), ew_api::Text> {
        self.lens_mut::<parts::State>().new_page_with_grid(grid, title)
    }
    /// parts' `open_at_lack`.
    pub(in crate::shell) fn open_at_lack(&mut self, lack: PartLack, origin: Option<Origin>) -> Outcome {
        self.lens_mut::<parts::State>().open_at_lack(lack, origin)
    }
    /// parts' `open_report_map`.
    pub(in crate::shell) fn open_report_map(
        &mut self,
        path: PathBuf,
        input: &catalog::ImportInput,
    ) -> Outcome {
        self.lens_mut::<parts::State>().open_report_map(path, input)
    }
    /// parts' `open_stock_place`.
    pub fn open_stock_place(&self) -> Option<StockPlace> {
        self.lens::<parts::State>().open_stock_place()
    }
    /// parts' `page_words`.
    pub(in crate::shell) fn page_words(&self, page: Uuid) -> Option<String> {
        self.lens::<parts::State>().page_words(page)
    }
    /// parts' `part_bus_symbol`.
    pub fn part_bus_symbol(&self, sheet: &PartSheet) -> Option<ew_api::output::PartBusSymbol> {
        self.lens::<parts::State>().part_bus_symbol(sheet)
    }
    /// parts' `part_card`.
    pub fn part_card(&self, part: ew_api::output::Uuid) -> Option<crate::part_card::PartCardView> {
        self.lens::<parts::State>().part_card(part)
    }
    /// parts' `part_menu`.
    pub fn part_menu(&self) -> Option<PartMenu> {
        self.lens::<parts::State>().part_menu()
    }
    /// parts' `part_replace_words`.
    pub fn part_replace_words(&self, i: usize) -> Option<ReplaceWords> {
        self.lens::<parts::State>().part_replace_words(i)
    }
    /// parts' `reader`.
    pub fn reader(&self) -> Option<&parts::reader::Reader> {
        self.lens::<parts::State>().reader()
    }
    /// parts' `reader_over_window`.
    pub fn reader_over_window(&self) -> bool {
        self.lens::<parts::State>().reader_over_window()
    }
    /// parts' `reader_seen`.
    pub fn reader_seen(&mut self, seen: parts::reader::Seen) {
        self.lens_mut::<parts::State>().reader_seen(seen)
    }
    /// parts' `run_reader`.
    pub(in crate::shell) fn run_reader(&mut self, wait: bool) {
        self.lens_mut::<parts::State>().run_reader(wait)
    }
    /// parts' `sync_reader`.
    pub(in crate::shell) fn sync_reader(&mut self) {
        self.lens_mut::<parts::State>().sync_reader()
    }
    /// parts' `part_dialog_documents`.
    pub fn part_dialog_documents(&self, i: usize) -> Option<(Uuid, Vec<ew_api::window::CardDocument>)> {
        self.lens::<parts::State>().part_dialog_documents(i)
    }
    /// parts' `part_schematic`.
    pub fn part_schematic(
        &self,
        sheet: &PartSheet,
        mark: Option<(usize, ew_dl::Color)>,
    ) -> Option<(ew_dl::DisplayList, (ew_units::Nm, ew_units::Nm))> {
        self.lens::<parts::State>().part_schematic(sheet, mark)
    }
    /// parts' `parts_map`.
    pub fn parts_map(&self) -> Option<&PartsMap> {
        self.lens::<parts::State>().parts_map()
    }
    /// parts' `parts_place`.
    pub fn parts_place(&self) -> Option<&PartsPlace> {
        self.lens::<parts::State>().parts_place()
    }
    /// parts' `parts_refresh`.
    pub(in crate::shell) fn parts_refresh(&mut self) {
        self.lens_mut::<parts::State>().parts_refresh()
    }
    /// parts' `parts_without_project`.
    pub fn parts_without_project(&self) -> bool {
        self.lens::<parts::State>().parts_without_project()
    }
    /// parts' `reads_as_parts_table`.
    pub(in crate::shell) fn reads_as_parts_table(
        &self,
        path: &std::path::Path,
        input: &catalog::ImportInput,
    ) -> bool {
        self.lens::<parts::State>().reads_as_parts_table(path, input)
    }
    /// parts' `remove_part_use`.
    pub(in crate::shell) fn remove_part_use(&mut self, index: usize) -> Outcome {
        self.lens_mut::<parts::State>().remove_part_use(index)
    }
    /// parts' `stock_offers`.
    pub fn stock_offers(&self, kind: &str) -> Vec<PartFound> {
        self.lens::<parts::State>().stock_offers(kind)
    }
    /// parts' `stock_is_empty`.
    pub fn stock_is_empty(&self) -> bool {
        self.lens::<parts::State>().stock_is_empty()
    }
    /// parts' `stock_place_of`.
    pub fn stock_place_of(&self, copy: ew_api::output::Uuid) -> Option<(usize, usize)> {
        self.lens::<parts::State>().stock_place_of(copy)
    }
    /// parts' `symbol_editor`.
    pub fn symbol_editor(&self) -> Option<&SymbolEditor> {
        self.lens::<parts::State>().symbol_editor()
    }
    /// parts' `symbol_on_page_grid`.
    pub(in crate::shell) fn symbol_on_page_grid(
        &self,
        source: &str,
        grid: (u64, u64),
    ) -> Result<(Vec<ew_api::symbols::schema::LibDocument>, ew_api::output::Uuid), ew_api::Text> {
        self.lens::<parts::State>().symbol_on_page_grid(source, grid)
    }
    /// parts' `symbol_refusal`.
    pub fn symbol_refusal(&self, action: &str) -> Option<ew_api::Text> {
        self.lens::<parts::State>().symbol_refusal(action)
    }
    /// parts' `symbol_sheet`.
    pub fn symbol_sheet(&self) -> Option<Sheet> {
        self.lens::<parts::State>().symbol_sheet()
    }
    /// parts' `symbol_text_styles`.
    pub fn symbol_text_styles(&self) -> symbols::TextStyleTable {
        self.lens::<parts::State>().symbol_text_styles()
    }
    /// parts' `ask_leave_part`.
    pub(in crate::shell) fn ask_leave_part(&mut self, number: String, pending: Pending) -> Outcome {
        self.lens_mut::<parts::State>().ask_leave_part(number, pending)
    }
    /// parts' `drawing_unsaved`.
    pub(in crate::shell) fn drawing_unsaved(&self) -> bool {
        self.lens::<parts::State>().drawing_unsaved()
    }
    /// parts' `drop_drawing_in_hand`.
    pub(in crate::shell) fn drop_drawing_in_hand(&mut self) {
        self.lens_mut::<parts::State>().drop_drawing_in_hand()
    }
    /// parts' `drop_part_typed`.
    pub(in crate::shell) fn drop_part_typed(&mut self) {
        self.lens_mut::<parts::State>().drop_part_typed()
    }
    /// parts' `form_under_parts`.
    pub(in crate::shell) fn form_under_parts(&self) -> Option<crate::shell::forms::FormDialog> {
        self.lens::<parts::State>().form_under_parts()
    }
    /// parts' `part_unsaved`.
    pub(in crate::shell) fn part_unsaved(&self) -> Option<String> {
        self.lens::<parts::State>().part_unsaved()
    }
    /// parts' `parts_follow_project`.
    pub(in crate::shell) fn parts_follow_project(&mut self) {
        self.lens_mut::<parts::State>().parts_follow_project()
    }
    /// parts' `save_drawing_in_hand`.
    pub(in crate::shell) fn save_drawing_in_hand(&mut self) -> Option<Outcome> {
        self.lens_mut::<parts::State>().save_drawing_in_hand()
    }
    /// parts' `save_part_typed`.
    pub(in crate::shell) fn save_part_typed(&mut self) -> Option<Outcome> {
        self.lens_mut::<parts::State>().save_part_typed()
    }
    /// parts' `show_drawing_in_hand`.
    pub(in crate::shell) fn show_drawing_in_hand(&mut self) {
        self.lens_mut::<parts::State>().show_drawing_in_hand()
    }
    /// parts' `step_aside`.
    pub(in crate::shell) fn step_aside(&mut self) {
        self.lens_mut::<parts::State>().step_aside()
    }
}
