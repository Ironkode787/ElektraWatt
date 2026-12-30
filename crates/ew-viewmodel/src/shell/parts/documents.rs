// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part's documents in the window (doc 07 §5.15): Add files… and files dropped on the sheet, and where a document
//! is opened, from a row of the sheet, a card or the part dialog: a web address in the system's browser, a file in the
//! reader ([`super::reader`]).

use std::path::Path;

use ew_api::library::{LibraryError, document_mb};
use ew_api::window::CardDocument;
use ew_api::{AddDocumentError, AssetFormat, DocumentRow, DocumentTarget, TextArg};
use serde_json::{Map, Value};

use super::State;
use crate::key;
use crate::shell::parts_place_state::SheetRefusal;
use crate::shell::symbol_document::library_error;
use crate::shell::table::list_param;
use crate::shell::whole::Area;
use crate::shell::{Outcome, Prompt, failed, string_param};
use crate::strings;

/// The word of the document kind `kind`, as the file spells it.
pub fn kind_word(kind: &str) -> String {
    strings::field_choice_text("part", "documents[0].kind", kind)
}

/// A file's format and size ("PDF, 2.4 MB", "PDF, 2,4 MB" in Dutch: Parts takes the window's decimal mark, doc 16
/// §12); its format alone where no library on this computer has it.
pub fn file_words(format: AssetFormat, len: Option<u64>) -> String {
    let Some(len) = len else {
        return format.name().to_owned();
    };
    let size = strings::decimal(&document_mb(usize::try_from(len).unwrap_or(usize::MAX)));
    strings::format(key!("parts-document-size"), &[format.name(), &size])
}

/// What a row of the sheet's Documents says of where the document is: its web address, else its file's words.
pub fn source_words(row: &DocumentRow) -> String {
    match (&row.url, &row.file) {
        (Some(url), _) => url.clone(),
        (None, Some(file)) => file_words(file.asset.format, file.len),
        (None, None) => String::new(),
    }
}

impl Area<State> {
    /// `parts.document_add {path?, paths?}` (Add files… of Documents, and files dropped on the sheet): the PDFs and
    /// pictures at `paths` and `path` into the open sheet, held until Save; without either the file dialog asks. A
    /// file that is not taken is said at the foot of the sheet, and the others are added.
    pub(crate) fn act_parts_document_add(&mut self, p: &Map<String, Value>) -> Outcome {
        let mut files = match list_param(p, "paths") {
            Ok(paths) => paths.unwrap_or_default(),
            Err(e) => return e,
        };
        match string_param(p, "path") {
            Ok(path) => files.extend(path.map(str::to_owned)),
            Err(e) => return e,
        }
        let Some(open) = self.parts_place().and_then(|place| place.sheet.as_ref()) else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        if !open.editable() {
            return Outcome::refused(key!("reason-part-not-yours"));
        }
        // Said before a file is asked for.
        if !open.sheet.keeps_files(&open.lives) {
            return self.documents_refused(&[AddDocumentError::OnlyHere]);
        }
        if files.is_empty() {
            return self.need_path("parts.document_add", Prompt::OpenDocument, "path", p);
        }
        let (Some(session), Some(place)) = self.parts_session_mut() else {
            return Outcome::refused(key!("reason-no-parts-place"));
        };
        let Some(open) = place.sheet.as_mut() else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        let refused: Vec<AddDocumentError> = (files.iter())
            .filter_map(|file| (session.draft_add_document(&mut open.sheet, Path::new(file))).err())
            .collect();
        if refused.len() < files.len() {
            self.sheet_changed();
        }
        if refused.is_empty() {
            Outcome::Done
        } else {
            self.documents_refused(&refused)
        }
    }

    /// Why each file is not taken, a sentence each, said at the foot of the sheet.
    fn documents_refused(&mut self, refused: &[AddDocumentError]) -> Outcome {
        let mut each = refused.iter().map(|why| match why {
            AddDocumentError::NotYours => strings::keyed(key!("reason-part-not-yours"), Vec::new()),
            AddDocumentError::OnlyHere => strings::keyed(key!("parts-documents-only-here"), Vec::new()),
            AddDocumentError::Read(e) => strings::keyed(
                key!("error-table-import-read"),
                vec![TextArg::Plain(e.to_string())],
            ),
            AddDocumentError::File(e) => library_error(&LibraryError::Document(e.clone())),
        });
        let why = match (each.next(), refused.len()) {
            (Some(one), 1) => one,
            (first, _) => {
                let space = ew_api::Text::bare(" ");
                let all = (first.into_iter().chain(each)).map(TextArg::Text).collect();
                ew_api::Text::bare(TextArg::List(ew_l10n::List::new(all, space.clone(), space)))
            }
        };
        let message = strings::render(&why);
        if let Some(open) = self.open_mut() {
            open.error = Some(SheetRefusal { field: None, why });
            self.said_at(crate::shell::said::Said::Sheet);
        }
        Outcome::Failed { message }
    }

    /// `part.document_open {part?, document}`: opens document `document` (from 1) of part `part`, as its card or the
    /// part dialog lists it, else of the open sheet.
    pub(crate) fn act_part_document_open(&mut self, p: &Map<String, Value>) -> Outcome {
        let row = match crate::shell::bulk::uint_param(p, "document") {
            Ok(Some(n)) if n >= 1 => usize::try_from(n - 1).unwrap_or(usize::MAX),
            Ok(Some(_)) => return failed(key!("error-bad-param"), &["document"]),
            Ok(None) => return failed(key!("error-missing-param"), &["document"]),
            Err(e) => return e,
        };
        let part = match string_param(p, "part") {
            Ok(Some(text)) => match text.trim_start_matches("id:").parse() {
                Ok(id) => Some(id),
                Err(_) => return failed(key!("error-part-no-id"), &[text]),
            },
            Ok(None) => None,
            Err(e) => return e,
        };
        let sheet = (self.parts_place()).and_then(|place| place.sheet.as_ref());
        let Some(session) = self.parts_session() else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        let target = match (part, sheet) {
            (Some(id), _) => session.part_document(id, row),
            (None, Some(open)) => session.draft_document(&open.sheet, row),
            (None, None) => return Outcome::refused(key!("reason-no-part-open")),
        };
        match target {
            None => failed(key!("error-bad-param"), &["document"]),
            Some(Ok(DocumentTarget::Web(url))) => self.open_address(url),
            Some(Ok(DocumentTarget::File {
                title,
                kind,
                format,
                bytes,
            })) => {
                self.open_reader(title, kind, format, bytes);
                Outcome::Done
            }
            Some(Err(LibraryError::NotFound)) => Outcome::refused(key!("reason-document-missing")),
            Some(Err(e)) => Outcome::Refused {
                reason: library_error(&e),
            },
        }
    }

    /// The documents of offer `i` (0-based) of the open part dialog, with the part they are of, as the dialog's plan of
    /// its active row read them; `None` for another row.
    pub fn part_dialog_documents(&self, i: usize) -> Option<(ew_api::output::Uuid, Vec<CardDocument>)> {
        self.state().part_plan.as_ref()?.documents(i)
    }
}
