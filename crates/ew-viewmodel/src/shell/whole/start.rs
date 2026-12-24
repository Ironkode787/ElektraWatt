// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The start area's face: what it offers the frame, the other areas and the window, one forward each through start's
//! lens (ADR-0035 amendment 5, decision 6, test 6).

use std::path::{Path, PathBuf};

use ew_api::eplan::ReportMap;
use ew_api::ew_jobs::JobEnd;
use ew_api::import::{Refusal, ReimportError};
use ew_api::{OpenError, OpenReport, Recovery, Session, SessionOptions};
use serde_json::{Map, Value};

use super::Whole;
use crate::first_run::FirstRun;
use crate::shell::imports::ReimportFound;
use crate::shell::leave::Leave;
use crate::shell::start;
use crate::shell::start::recent::StartPage;
use crate::shell::start::startup::StartupOffer;
use crate::shell::{Dialog, DocRequest, Outcome};
use crate::wizard::Wizard;

impl Whole {
    /// start's `poll_import`.
    pub(in crate::shell) fn poll_import(&mut self) {
        self.lens_mut::<start::State>().poll_import()
    }
    /// start's `poll_drawing`.
    pub(in crate::shell) fn poll_drawing(&mut self) {
        self.lens_mut::<start::State>().poll_drawing()
    }
    /// start's `poll_recent_look`.
    pub(in crate::shell) fn poll_recent_look(&mut self) {
        self.lens_mut::<start::State>().poll_recent_look()
    }
    /// start's `wait_drawing`.
    pub(in crate::shell) fn wait_drawing(&mut self) {
        self.lens_mut::<start::State>().wait_drawing()
    }
    /// start's `wait_recent_look`.
    pub(in crate::shell) fn wait_recent_look(&mut self) {
        self.lens_mut::<start::State>().wait_recent_look()
    }
    /// start's `finish_import`.
    pub(in crate::shell) fn finish_import(
        &mut self,
        end: JobEnd<Result<ew_api::import::ImportBatch, Refusal>>,
        name: String,
        dir: PathBuf,
        library_notes: Vec<ew_api::Text>,
    ) -> Outcome {
        self.lens_mut::<start::State>()
            .finish_import(end, name, dir, library_notes)
    }
    /// start's `finish_reimport`.
    pub(in crate::shell) fn finish_reimport(
        &mut self,
        end: JobEnd<Result<ReimportFound, ReimportError>>,
        name: String,
        path: PathBuf,
        epoch: u64,
    ) -> Outcome {
        self.lens_mut::<start::State>()
            .finish_reimport(end, name, path, epoch)
    }
    /// start's `close_project`.
    pub(in crate::shell) fn close_project(&mut self, leave: &Leave) {
        self.lens_mut::<start::State>().close_project(leave)
    }
    /// start's `open_for_editing_with`.
    pub(in crate::shell) fn open_for_editing_with(
        &self,
        dir: &Path,
        recovery: Recovery,
    ) -> Result<(Session, OpenReport), OpenError> {
        self.lens::<start::State>().open_for_editing_with(dir, recovery)
    }
    /// start's `editing_template`.
    pub fn editing_template(&self) -> Option<String> {
        self.lens::<start::State>().editing_template()
    }
    /// start's `merge_driver_missing`.
    pub fn merge_driver_missing(&self) -> bool {
        self.lens::<start::State>().merge_driver_missing()
    }
    /// start's `import_failed`.
    pub(in crate::shell) fn import_failed(&mut self, name: &str, why: &str) -> Outcome {
        self.lens_mut::<start::State>().import_failed(name, why)
    }
    /// start's `run_report_import`.
    pub(in crate::shell) fn run_report_import(
        &mut self,
        p: &Map<String, Value>,
        name: &str,
        input: &ew_api::catalog::ImportInput,
        map: ReportMap,
        key_name: &str,
    ) -> Outcome {
        self.lens_mut::<start::State>()
            .run_report_import(p, name, input, map, key_name)
    }
    /// start's `configured_libraries`.
    pub(in crate::shell) fn configured_libraries(&self) -> Option<ew_api::library::LibraryTiers> {
        self.lens::<start::State>().configured_libraries()
    }
    /// start's `session_options`.
    pub(in crate::shell) fn session_options(&self) -> SessionOptions {
        self.lens::<start::State>().session_options()
    }
    /// start's `save_project`.
    pub(in crate::shell) fn save_project(&mut self) -> Outcome {
        self.lens_mut::<start::State>().save_project()
    }
    /// start's `warn_unreleased`.
    pub(crate) fn warn_unreleased(&mut self, unstable: bool) {
        self.lens_mut::<start::State>().warn_unreleased(unstable)
    }
    /// start's `save_project_on`.
    pub(in crate::shell) fn save_project_on(&mut self, today: Option<ew_api::catalog::Date>) -> Outcome {
        self.lens_mut::<start::State>().save_project_on(today)
    }
    /// start's `start_page`.
    pub fn start_page(&self) -> StartPage {
        self.lens::<start::State>().start_page()
    }
    /// start's `startup_offer`.
    pub fn startup_offer(&self) -> Option<&StartupOffer> {
        self.lens::<start::State>().startup_offer()
    }
    /// start's `damaged_update_offered`.
    pub fn damaged_update_offered(&self) -> bool {
        self.lens::<start::State>().damaged_update_offered()
    }
    /// start's `wizard_preview_content`.
    pub fn wizard_preview_content(&self) -> Result<ew_api::output::ExportPages, String> {
        self.lens::<start::State>().wizard_preview_content()
    }
    /// start's `command_bar_collapsed`.
    pub fn command_bar_collapsed(&self) -> bool {
        self.lens::<start::State>().command_bar_collapsed()
    }
    /// start's `look_for_recent`.
    pub fn look_for_recent(&mut self) {
        self.lens_mut::<start::State>().look_for_recent()
    }
    /// start's `start_first_run_if_needed`.
    pub fn start_first_run_if_needed(&mut self) {
        self.lens_mut::<start::State>().start_first_run_if_needed()
    }
    /// start's `start_up`.
    pub fn start_up(&mut self) {
        self.lens_mut::<start::State>().start_up()
    }
    /// start's `set_cloud_env_for_tests` (a debug build's).
    #[cfg(debug_assertions)]
    pub fn set_cloud_env_for_tests(&mut self, vars: Option<Vec<(String, std::ffi::OsString)>>) {
        self.lens_mut::<start::State>().set_cloud_env_for_tests(vars)
    }
    /// start's `banner_dismissable`.
    pub fn banner_dismissable(&self) -> bool {
        self.lens::<start::State>().banner_dismissable()
    }
    /// start's `external_choice_waiting`.
    pub fn external_choice_waiting(&self) -> bool {
        self.lens::<start::State>().external_choice_waiting()
    }
    /// start's `set_released_for_tests` (a debug build's).
    #[cfg(debug_assertions)]
    pub fn set_released_for_tests(&mut self, released: Option<&'static [&'static str]>) {
        self.lens_mut::<start::State>().set_released_for_tests(released)
    }
    /// start's `wizard_target`.
    pub fn wizard_target(&self) -> Option<PathBuf> {
        self.lens::<start::State>().wizard_target()
    }
    /// start's `command_tab`.
    pub fn command_tab(&self) -> crate::command_bar::Tab {
        self.lens::<start::State>().command_tab()
    }
    /// start's `wizard_name`.
    pub fn wizard_name(&self) -> Option<String> {
        self.lens::<start::State>().wizard_name()
    }
    /// start's `set_migrations_for_tests` (a debug build's).
    #[cfg(debug_assertions)]
    pub fn set_migrations_for_tests(&mut self, chain: Option<&'static ew_api::Migrations>) {
        self.lens_mut::<start::State>().set_migrations_for_tests(chain)
    }
    /// start's `set_ew_exe_for_tests` (a debug build's).
    #[cfg(debug_assertions)]
    pub fn set_ew_exe_for_tests(&mut self, path: Option<PathBuf>) {
        self.lens_mut::<start::State>().set_ew_exe_for_tests(path)
    }
    /// start's `has_sample`.
    pub fn has_sample(&self) -> bool {
        self.lens::<start::State>().has_sample()
    }
    /// start's `recheck_new_project`.
    pub fn recheck_new_project(&mut self) {
        self.lens_mut::<start::State>().recheck_new_project()
    }
    /// start's `poll_disk`.
    pub fn poll_disk(&mut self) -> bool {
        self.lens_mut::<start::State>().poll_disk()
    }
    /// start's `wizard_prepare_preview`.
    pub fn wizard_prepare_preview(&mut self) {
        self.lens_mut::<start::State>().wizard_prepare_preview()
    }
    /// start's `take_log_folder_request`.
    pub fn take_log_folder_request(&mut self) -> Option<(String, PathBuf)> {
        self.lens_mut::<start::State>().take_log_folder_request()
    }
    /// start's `log_folder_failed`.
    pub fn log_folder_failed(&mut self, folder: &Path) {
        self.lens_mut::<start::State>().log_folder_failed(folder)
    }
    /// start's `note_guide_page`.
    pub fn note_guide_page(&mut self, file: &str) {
        self.lens_mut::<start::State>().note_guide_page(file)
    }
    /// start's `wizard_folder`.
    pub fn wizard_folder(&self) -> Option<PathBuf> {
        self.lens::<start::State>().wizard_folder()
    }
    /// start's `wizard`.
    pub fn wizard(&self) -> Option<&Wizard> {
        self.lens::<start::State>().wizard()
    }
    /// start's `first_run`.
    pub fn first_run(&self) -> Option<&FirstRun> {
        self.lens::<start::State>().first_run()
    }
    /// start's `doc_request`.
    pub fn doc_request(&self) -> Option<&DocRequest> {
        self.lens::<start::State>().doc_request()
    }
    /// start's `take_doc_request`.
    pub fn take_doc_request(&mut self) -> Option<DocRequest> {
        self.lens_mut::<start::State>().take_doc_request()
    }
    /// start's `last_help`.
    pub fn last_help(&self) -> Option<&str> {
        self.lens::<start::State>().last_help()
    }
    /// start's `window_request`.
    pub fn window_request(&self) -> Option<&Path> {
        self.lens::<start::State>().window_request()
    }
    /// start's `take_window_request`.
    pub fn take_window_request(&mut self) -> Option<PathBuf> {
        self.lens_mut::<start::State>().take_window_request()
    }
    /// start's `should_quit`.
    pub fn should_quit(&self) -> bool {
        self.lens::<start::State>().should_quit()
    }
    /// start's `stash_import_card`.
    pub(in crate::shell) fn stash_import_card(&mut self) {
        self.lens_mut::<start::State>().stash_import_card()
    }
    /// start's `return_import_card`.
    pub(in crate::shell) fn return_import_card(&mut self, card: Option<Dialog>) {
        self.lens_mut::<start::State>().return_import_card(card)
    }
}
