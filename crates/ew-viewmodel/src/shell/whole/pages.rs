// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages area's face: what it offers the frame, the other areas and the window, one forward each through pages'
//! lens (ADR-0035 amendment 5, decision 6, test 6).

use std::sync::Arc;

use ew_api::checks::IntegrityItem;
use ew_api::commands::TargetRef;
use ew_api::output::FrameFacts;
use serde_json::Value;

use super::Whole;
use crate::properties::{Card, PropertySheet};
use crate::shell::pages;
use crate::shell::pages::frame_edit::FrameCellEditor;
use crate::shell::pages::text_styles::{TextStyleRow, TypefaceLine};
use crate::shell::{FormDialog, Outcome};
use crate::tools::frame::FrameChoice;

impl Whole {
    /// pages' `commit_frame_row`.
    pub(in crate::shell) fn commit_frame_row(&mut self, row: &str, value: &Value) -> Option<Outcome> {
        self.lens_mut::<pages::State>().commit_frame_row(row, value)
    }
    /// pages' `commit_lists_frame`.
    pub(in crate::shell) fn commit_lists_frame(&mut self, key: &str, value: &Value) -> Option<Outcome> {
        self.lens_mut::<pages::State>().commit_lists_frame(key, value)
    }
    /// pages' `commit_person`.
    pub(in crate::shell) fn commit_person(&mut self, key: &str, text: &str) -> Option<Outcome> {
        self.lens_mut::<pages::State>().commit_person(key, text)
    }
    /// pages' `form_foot`.
    pub fn form_foot(&self, form: &FormDialog) -> Option<String> {
        self.lens::<pages::State>().form_foot(form)
    }
    /// pages' `form_note`.
    pub fn form_note(&self, form: &FormDialog, field: &str) -> Option<String> {
        self.lens::<pages::State>().form_note(form, field)
    }
    /// pages' `form_table_note`.
    pub fn form_table_note(&self, form: &FormDialog, row: Option<usize>) -> Vec<String> {
        self.lens::<pages::State>().form_table_note(form, row)
    }
    /// pages' `frame_cell_editor`.
    pub fn frame_cell_editor(&self) -> Option<FrameCellEditor> {
        self.lens::<pages::State>().frame_cell_editor()
    }
    /// pages' `frame_choice`.
    pub(in crate::shell) fn frame_choice(&self) -> Option<&FrameChoice> {
        self.lens::<pages::State>().frame_choice()
    }
    /// pages' `frame_choose`.
    pub(in crate::shell) fn frame_choose(&mut self, choice: FrameChoice) -> Outcome {
        self.lens_mut::<pages::State>().frame_choose(choice)
    }
    /// pages' `frame_facts`.
    pub fn frame_facts(&self) -> Option<Arc<FrameFacts>> {
        self.lens::<pages::State>().frame_facts()
    }
    /// pages' `frame_field_from_cell`.
    pub(in crate::shell) fn frame_field_from_cell(
        &mut self,
        name: &str,
        scope: &str,
        value: &str,
    ) -> Option<Outcome> {
        self.lens_mut::<pages::State>()
            .frame_field_from_cell(name, scope, value)
    }
    /// pages' `frame_line_moved`.
    pub(in crate::shell) fn frame_line_moved(&mut self, line: usize, to: i64) -> Outcome {
        self.lens_mut::<pages::State>().frame_line_moved(line, to)
    }
    /// pages' `frame_row_choices`.
    pub(in crate::shell) fn frame_row_choices(
        &self,
        row: &str,
        filter: &str,
    ) -> Option<Vec<(String, Value)>> {
        self.lens::<pages::State>().frame_row_choices(row, filter)
    }
    /// pages' `frame_sheet`.
    pub(in crate::shell) fn frame_sheet(&self, choice: &FrameChoice) -> Option<PropertySheet> {
        self.lens::<pages::State>().frame_sheet(choice)
    }
    /// pages' `frame_text`.
    pub(in crate::shell) fn frame_text(&mut self, text: &str, shows: Option<&str>) -> Outcome {
        self.lens_mut::<pages::State>().frame_text(text, shows)
    }
    /// pages' `frame_type`.
    pub(in crate::shell) fn frame_type(&mut self) -> Outcome {
        self.lens_mut::<pages::State>().frame_type()
    }
    /// pages' `frame_typed_value`.
    pub(in crate::shell) fn frame_typed_value(
        &self,
        row: &str,
        text: &str,
        choice: Option<usize>,
    ) -> Option<Value> {
        self.lens::<pages::State>().frame_typed_value(row, text, choice)
    }
    /// pages' `has_incomplete_release`.
    pub fn has_incomplete_release(&self) -> bool {
        self.lens::<pages::State>().has_incomplete_release()
    }
    /// pages' `lists_frame_in_row`.
    pub(in crate::shell) fn lists_frame_in_row(
        &self,
        sheet: &mut crate::properties::PropertySheet,
        forms: &[(ew_api::output::Uuid, String)],
    ) {
        self.lens::<pages::State>().lists_frame_in_row(sheet, forms)
    }
    /// pages' `open_revision_label`.
    pub fn open_revision_label(&self) -> Option<String> {
        self.lens::<pages::State>().open_revision_label()
    }
    /// pages' `page_copy_toast`.
    pub(in crate::shell) fn page_copy_toast(&self, card: &Card) -> Option<String> {
        self.lens::<pages::State>().page_copy_toast(card)
    }
    /// pages' `preview_delete`.
    pub(in crate::shell) fn preview_delete(
        &mut self,
        targets: Vec<TargetRef>,
        delete_devices: bool,
    ) -> Outcome {
        self.lens_mut::<pages::State>()
            .preview_delete(targets, delete_devices)
    }
    /// pages' `tick_page_delete`.
    pub(in crate::shell) fn tick_page_delete(&mut self, delete_devices: bool) -> Outcome {
        self.lens_mut::<pages::State>().tick_page_delete(delete_devices)
    }
    /// pages' `pointer_on_frame`.
    pub(in crate::shell) fn pointer_on_frame(&self) -> bool {
        self.lens::<pages::State>().pointer_on_frame()
    }
    /// pages' `released_labels`.
    pub fn released_labels(&self) -> Vec<String> {
        self.lens::<pages::State>().released_labels()
    }
    /// pages' `revision_dialog`.
    pub fn revision_dialog(&self) -> Option<(&[String], &str, bool)> {
        self.lens::<pages::State>().revision_dialog()
    }
    /// pages' `revision_list`.
    pub fn revision_list(&self) -> &[String] {
        self.lens::<pages::State>().revision_list()
    }
    /// pages' `revision_opened`.
    pub(in crate::shell) fn revision_opened(&mut self, integrity: Vec<IntegrityItem>) {
        self.lens_mut::<pages::State>().revision_opened(integrity)
    }
    /// pages' `revision_standing`.
    pub(crate) fn revision_standing(&self) -> Option<ew_api::RevisionStanding> {
        self.lens::<pages::State>().revision_standing()
    }
    /// pages' `row_offer`.
    pub fn row_offer(&self, key: &str) -> Option<crate::properties::RowOffer> {
        self.lens::<pages::State>().row_offer(key)
    }
    /// pages' `structure_show_all_aspects`.
    pub fn structure_show_all_aspects(&self) -> bool {
        self.lens::<pages::State>().structure_show_all_aspects()
    }
    /// pages' `sync_frame_tool`.
    pub(in crate::shell) fn sync_frame_tool(&mut self) {
        self.lens_mut::<pages::State>().sync_frame_tool()
    }
    /// pages' `text_style_link`.
    pub fn text_style_link(&self) -> Option<crate::actions::ActionItem> {
        self.lens::<pages::State>().text_style_link()
    }
    /// pages' `text_style_rows`.
    pub fn text_style_rows(&self) -> Vec<TextStyleRow> {
        self.lens::<pages::State>().text_style_rows()
    }
    /// pages' `height_mark`.
    pub fn height_mark(&self) -> crate::strings::LengthOf {
        self.lens::<pages::State>().height_mark()
    }
    /// pages' `typeface_line`.
    pub fn typeface_line(&self) -> Option<TypefaceLine> {
        self.lens::<pages::State>().typeface_line()
    }
}
