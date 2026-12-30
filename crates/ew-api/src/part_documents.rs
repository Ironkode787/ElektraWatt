// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Documents of a part (doc 07 §5.15): the rows of its sheet, a file added on the sheet before Save, and what a
//! row or a card's line opens. A file added on a sheet is held by the sheet and goes into the library with Save's one
//! write ([`ew_library::Registry::write_with_files`]); Cancel drops it with the sheet.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ew_ids::Uuid;
use ew_schema::{
    AssetFormat, AssetRef, DocumentKind, Extra, LibDocument, PartDocument, Sha256, ValueCause,
    is_web_address, web_address_cause,
};

use crate::library::{DocumentError, DocumentFile, LibraryError};
use crate::part_editor::{DraftMessage, PartDraftError, message};
use crate::parts::Lives;
use crate::{PartSheet, Session};

/// The largest file a part takes (a PDF; a picture's limit is lower and told by its content): a larger one is refused
/// by its length, without being read.
const MOST_BYTES: u64 = ew_schema::MAX_UNDERLAY_BYTES as u64;

/// One row of the sheet's Documents.
#[derive(Clone, PartialEq, Debug)]
pub struct DocumentRow {
    /// Its title.
    pub title: String,
    /// What sort of document it is.
    pub kind: DocumentKind,
    /// The web address, on a row that is one; empty until it is typed.
    pub url: Option<String>,
    /// The file, on a row that is one.
    pub file: Option<DocumentFileRow>,
    /// The record's members the sheet does not show.
    extra: Extra,
}

/// The file of a row of Documents.
#[derive(Clone, PartialEq, Debug)]
pub struct DocumentFileRow {
    /// Its reference.
    pub asset: AssetRef,
    /// Its length in bytes; `None` where no library on this computer has it.
    pub len: Option<u64>,
    held: Option<Held>,
}

/// A file added on a sheet and not saved yet: its name as it was chosen, and its bytes.
#[derive(Clone, PartialEq, Eq)]
struct Held {
    name: String,
    bytes: Arc<[u8]>,
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Held({}, {} bytes)", self.name, self.bytes.len())
    }
}

/// A file added on a sheet, as Save writes it: its name and its bytes.
pub(crate) type HeldFile = (String, Arc<[u8]>);

impl DocumentRow {
    /// Its kind as the file spells it (`datasheet`), which `parts.field` sets.
    pub fn kind_word(&self) -> String {
        crate::part_editor::stored_word(&self.kind)
    }

    /// The title Save gives a web address row without one: its empty field shows it greyed.
    pub fn title_hint(&self) -> Option<String> {
        let url = self.url.as_deref()?.trim();
        is_web_address(url).then(|| title_of_address(url))
    }
}

/// The kinds a document may be, as the file spells them.
pub fn document_kinds() -> Vec<String> {
    crate::part_editor::enum_words::<DocumentKind>()
}

/// The sentence that refuses `url`, a web address the program does not open; `None` for one it opens.
pub fn web_address_refusal(url: &str) -> Option<crate::Text> {
    address_words(url).map(|key| crate::keyed(key, Vec::new()))
}

/// The key of what is said of `url` where [`ew_schema::web_address_cause`] refuses it.
fn address_words(url: &str) -> Option<&'static str> {
    web_address_cause(url).map(|cause| match cause {
        ValueCause::WebAddressUser => key!("error-part-document-user"),
        _ => key!("error-part-document-scheme"),
    })
}

/// Why a file cannot be added to a sheet's Documents.
#[derive(Debug)]
pub enum AddDocumentError {
    /// The part is not the person's to change.
    NotYours,
    /// The part is only in this project, which keeps no files.
    OnlyHere,
    /// The file cannot be read.
    Read(io::Error),
    /// The file is none a part takes.
    File(DocumentError),
}

/// What a document opens.
#[derive(Debug)]
pub enum DocumentTarget {
    /// A web address.
    Web(String),
    /// A file: its title, its kind, its format and its bytes.
    File {
        /// Its title.
        title: String,
        /// Its kind, as the file spells it.
        kind: String,
        /// Its format.
        format: AssetFormat,
        /// Its bytes.
        bytes: Arc<[u8]>,
    },
}

/// The sheet's rows of `documents`; `len` gives the length of a file a library holds.
pub(crate) fn rows(documents: &[PartDocument], len: impl Fn(&Sha256) -> Option<u64>) -> Vec<DocumentRow> {
    documents
        .iter()
        .map(|d| DocumentRow {
            title: d.title.clone(),
            kind: d.kind.clone(),
            url: d.url.clone(),
            file: d.file.map(|asset| DocumentFileRow {
                asset,
                len: len(&asset.sha256),
                held: None,
            }),
            extra: d.extra.clone(),
        })
        .collect()
}

/// The documents the sheet's rows give, their texts trimmed, a web address without a title named after what it points
/// at; a web address row nothing is typed into yet gives none. A file without a title, or an address the program does
/// not open, is the row's message; a row that stands as `held` had it is kept as it is.
pub(crate) fn documents(
    rows: &[DocumentRow],
    held: &[PartDocument],
) -> Result<Vec<PartDocument>, DraftMessage> {
    let mut out = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let mut document = PartDocument {
            title: row.title.clone(),
            kind: row.kind.clone(),
            file: row.file.as_ref().map(|f| f.asset),
            url: row.url.clone(),
            extra: row.extra.clone(),
        };
        if held.contains(&document) {
            if let Some(url) = &document.url
                && !is_web_address(url)
            {
                return Err(refused_address(i, url));
            }
            out.push(document);
            continue;
        }
        row.title.trim().clone_into(&mut document.title);
        if let Some(url) = &row.url {
            let url = url.trim();
            if url.is_empty() && document.title.is_empty() {
                continue;
            }
            if !is_web_address(url) {
                return Err(refused_address(i, url));
            }
            if document.title.is_empty() {
                document.title = title_of_address(url);
            }
            document.url = Some(url.to_owned());
        }
        if document.title.is_empty() {
            return Err(untitled(i));
        }
        out.push(document);
    }
    Ok(out)
}

/// The files added on the sheet's rows that no library holds yet.
pub(crate) fn held_files(rows: &[DocumentRow]) -> impl Iterator<Item = HeldFile> + '_ {
    rows.iter()
        .filter_map(|r| r.file.as_ref()?.held.as_ref())
        .map(|h| (h.name.clone(), h.bytes.clone()))
}

fn untitled(row: usize) -> DraftMessage {
    message(
        &format!("documents[{row}].title"),
        key!("error-part-document-title"),
        &[],
    )
}

/// What is said of the address `typed` of row `row`, which the program does not open.
fn refused_address(row: usize, typed: &str) -> DraftMessage {
    let why = match address_words(typed) {
        Some(words) if !typed.is_empty() => words,
        _ => key!("error-part-document-address"),
    };
    message(&format!("documents[{row}].url"), why, &[])
}

/// Sets `documents[<row>].title`, `.kind` or `.url` of the draft from its text; `None` for any other field. The text
/// is kept as typed either way (the field sends every keystroke); one that cannot be taken gets the field's message.
pub(crate) fn set_field(
    draft: &mut PartSheet,
    field: &str,
    text: &str,
) -> Option<Result<(), PartDraftError>> {
    let (row, member) = field.strip_prefix("documents[")?.split_once("].")?;
    let unknown = || Some(Err(PartDraftError::Refused(key!("error-part-field"))));
    if !(draft.new || draft.own) {
        return Some(Err(PartDraftError::Refused(key!("reason-part-section-held"))));
    }
    let Ok(i) = row.parse::<usize>() else {
        return unknown();
    };
    let Some(document) = draft.documents.get_mut(i) else {
        return unknown();
    };
    let t = text.trim();
    let why = match member {
        "title" => {
            text.clone_into(&mut document.title);
            // A web address without one is named after what it points at.
            (t.is_empty() && document.url.is_none()).then(|| untitled(i))
        }
        "kind" => {
            if !document_kinds().iter().any(|w| w == t) {
                return unknown();
            }
            let Ok(kind) = serde_json::from_value(serde_json::Value::String(t.to_owned())) else {
                return unknown();
            };
            document.kind = kind;
            None
        }
        "url" => {
            let Some(url) = &mut document.url else {
                return unknown();
            };
            text.clone_into(url);
            (!t.is_empty() && !is_web_address(t)).then(|| refused_address(i, t))
        }
        _ => return unknown(),
    };
    draft.set_message(field, why.clone());
    Some(why.map_or(Ok(()), |m| Err(PartDraftError::Field(m))))
}

/// The title a web address gives a row that has none: the name of the document it points at, else its host.
fn title_of_address(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let rest = rest
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .trim_end_matches('/');
    let mut parts = rest.split('/');
    let host = parts.next().unwrap_or_default();
    let name = parts.next_back().unwrap_or_default();
    match name.rsplit_once('.') {
        Some((stem, end))
            if !stem.is_empty()
                && ["pdf", "png", "jpg", "jpeg"]
                    .iter()
                    .any(|e| end.eq_ignore_ascii_case(e)) =>
        {
            stem.to_owned()
        }
        _ => host.to_owned(),
    }
}

/// The name of the file `title` names in the system's program: the title as a file may be named, `ext` after it.
fn copy_name(title: &str, ext: &str) -> String {
    let clean: String = (title.chars())
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let mut stem = String::new();
    for c in clean.trim_matches([' ', '.']).chars() {
        if stem.len() + c.len_utf8() > 120 {
            break;
        }
        stem.push(c);
    }
    let name = format!("{}.{ext}", stem.trim_end_matches([' ', '.']));
    if stem.is_empty() || !ew_format::is_plain_file_name(&name) {
        format!("document.{ext}")
    } else {
        name
    }
}

/// A read-only copy of the document `bytes`, named after `title`, in `folder`: the one there already where its bytes
/// are these, else written anew, all or nothing.
fn read_only_copy(folder: &Path, title: &str, format: AssetFormat, bytes: &[u8]) -> io::Result<PathBuf> {
    let sha: String = ew_format::sha256(bytes)[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let folder = folder.join(sha);
    std::fs::create_dir_all(&folder)?;
    let path = folder.join(copy_name(title, format.ext()));
    if let Ok(there) = std::fs::metadata(&path) {
        if std::fs::read(&path).is_ok_and(|b| b == bytes) {
            return Ok(path);
        }
        // Changed by someone: a read-only file is not written over on every platform.
        let mut permissions = there.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        std::fs::set_permissions(&path, permissions)?;
        std::fs::remove_file(&path)?;
    }
    crate::file::write_replacing(&path, bytes)?;
    let mut permissions = std::fs::metadata(&path)?.permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&path, permissions)?;
    Ok(path)
}

impl PartSheet {
    /// Whether the part, living where `lives` says, keeps files: not one only in this project, nor a new one saved only
    /// there.
    pub fn keeps_files(&self, lives: &Lives) -> bool {
        *lives != Lives::OnlyHere && !(self.new && !self.to_library)
    }

    /// Adds an empty row of a web address (Add web address).
    pub fn add_web_document(&mut self) {
        self.documents.push(DocumentRow {
            title: String::new(),
            kind: DocumentKind::default(),
            url: Some(String::new()),
            file: None,
            extra: Extra::default(),
        });
    }

    /// Takes row `row` (0-based) out of the Documents, with its messages; `false` where there is none.
    pub fn remove_document(&mut self, row: usize) -> bool {
        if row >= self.documents.len() {
            return false;
        }
        self.documents.remove(row);
        // The later rows move up, and what is said of them with them.
        let at = |field: &str| {
            let (i, member) = field.strip_prefix("documents[")?.split_once("].")?;
            Some((i.parse::<usize>().ok()?, member.to_owned()))
        };
        self.messages
            .retain(|m| at(&m.field).is_none_or(|(i, _)| i != row));
        for m in &mut self.messages {
            if let Some((i, member)) = at(&m.field).filter(|(i, _)| *i > row) {
                m.field = format!("documents[{}].{member}", i - 1);
            }
        }
        true
    }
}

impl Session {
    /// Why the open sheet's part keeps no file: not the person's, or only in this project; `None` where it does.
    fn keeps_no_file(&self, draft: &PartSheet) -> Option<AddDocumentError> {
        if !(draft.new || draft.own) {
            Some(AddDocumentError::NotYours)
        } else if !draft.keeps_files(&self.sheet_lives(draft)) {
            Some(AddDocumentError::OnlyHere)
        } else {
            None
        }
    }

    /// Adds the file at `path` to the Documents of the open sheet, held until Save: titled by its name, a picture for a
    /// PNG or a JPEG.
    ///
    /// # Errors
    ///
    /// [`AddDocumentError`]; the sheet is left as it was.
    pub fn draft_add_document(&self, draft: &mut PartSheet, path: &Path) -> Result<(), AddDocumentError> {
        if let Some(why) = self.keeps_no_file(draft) {
            return Err(why);
        }
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let len = std::fs::metadata(path).map_err(AddDocumentError::Read)?.len();
        if len > MOST_BYTES {
            return Err(AddDocumentError::File(DocumentError::TooLarge {
                name,
                len: usize::try_from(len).unwrap_or(usize::MAX),
                limit: ew_schema::MAX_UNDERLAY_BYTES,
            }));
        }
        let bytes = std::fs::read(path).map_err(AddDocumentError::Read)?;
        let asset = ew_library::check_document(&name, &bytes).map_err(AddDocumentError::File)?;
        let title = Path::new(&name)
            .file_stem()
            .map(|s| ew_mltext::to_nfc(&s.to_string_lossy()).trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| name.clone());
        let kind = if asset.format == AssetFormat::Pdf {
            DocumentKind::Document
        } else {
            DocumentKind::Picture
        };
        draft.documents.push(DocumentRow {
            title,
            kind,
            url: None,
            file: Some(DocumentFileRow {
                asset,
                len: Some(bytes.len() as u64),
                held: Some(Held {
                    name,
                    bytes: bytes.into(),
                }),
            }),
            extra: Extra::default(),
        });
        Ok(())
    }

    /// What row `row` (0-based) of the open sheet's Documents opens; `None` where there is no such row or its address
    /// is not typed yet.
    ///
    /// # Errors
    ///
    /// The library's, where it cannot give the file.
    pub fn draft_document(
        &self,
        draft: &PartSheet,
        row: usize,
    ) -> Option<Result<DocumentTarget, LibraryError>> {
        let document = draft.documents.get(row)?;
        if let Some(url) = &document.url {
            let url = url.trim();
            return (!url.is_empty()).then(|| Ok(DocumentTarget::Web(url.to_owned())));
        }
        let file = document.file.as_ref()?;
        if let Some(held) = &file.held {
            return Some(Ok(DocumentTarget::File {
                title: document.title.clone(),
                kind: document.kind_word(),
                format: file.asset.format,
                bytes: held.bytes.clone(),
            }));
        }
        Some(self.library_document((&document.title, document.kind_word()), &file.asset))
    }

    /// What document `row` (0-based) of part `id` opens; `None` where there is no such part or document.
    ///
    /// # Errors
    ///
    /// The library's, where it cannot give the file.
    pub fn part_document(&self, id: Uuid, row: usize) -> Option<Result<DocumentTarget, LibraryError>> {
        let (copy, _) = self.part_copy(id)?;
        let document = copy.item.documents.get(row)?;
        if let Some(url) = &document.url {
            return Some(Ok(DocumentTarget::Web(url.clone())));
        }
        let kind = crate::part_editor::stored_word(&document.kind);
        Some(self.library_document((&document.title, kind), document.file.as_ref()?))
    }

    /// The copy the system's program opens of the document `bytes`: read only, in the libraries' cache folder, else the
    /// user's.
    ///
    /// # Errors
    ///
    /// The I/O error of the write, or of a computer with no cache folder.
    pub fn document_copy(&self, title: &str, format: AssetFormat, bytes: &[u8]) -> io::Result<PathBuf> {
        let cache = (self.libraries().cache_dir().map(Path::to_path_buf))
            .or_else(ew_library::default_cache_dir)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no cache folder"))?;
        read_only_copy(&cache.join("documents"), title, format, bytes)
    }

    /// [`ew_library::Registry::write_with_files`] of `documents` into `library` with the files added on their sheets.
    pub(crate) fn write_documents(
        &mut self,
        library: Uuid,
        documents: &[LibDocument],
        files: &[HeldFile],
    ) -> Result<(), LibraryError> {
        let files: Vec<DocumentFile<'_>> = files
            .iter()
            .map(|(name, bytes)| DocumentFile { name, bytes })
            .collect();
        self.libraries_mut()
            .write_with_files(library, documents, &files)
            .map(drop)
    }

    fn library_document(
        &self,
        (title, kind): (&str, String),
        asset: &AssetRef,
    ) -> Result<DocumentTarget, LibraryError> {
        let (format, bytes) = self.libraries().document(&asset.sha256)?;
        Ok(DocumentTarget::File {
            title: title.to_owned(),
            kind,
            format,
            bytes: bytes.into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_untouched_legacy_bad_web_address_is_refused_as_a_field_message_on_save() {
        let legacy = PartDocument {
            title: "Legacy".to_owned(),
            kind: DocumentKind::Manual,
            file: None,
            url: Some("https://user:password@example.invalid/secret.pdf".to_owned()),
            extra: Extra::default(),
        };
        let row = rows(std::slice::from_ref(&legacy), |_| None);
        let err = documents(&row, &[legacy]).expect_err("bad legacy address must be refused");
        assert_eq!(err.field, "documents[0].url");
        assert_eq!(err.text.key(), key!("error-part-document-user"));
    }

    #[test]
    fn an_address_gives_the_name_of_the_document_it_points_at_else_its_host() {
        for (url, title) in [
            ("https://example.invalid/files/AB-12.pdf?rev=3", "AB-12"),
            ("https://example.invalid/download?id=5", "example.invalid"),
            ("http://example.invalid/", "example.invalid"),
            ("https://example.invalid", "example.invalid"),
        ] {
            assert_eq!(title_of_address(url), title, "{url}");
        }
    }

    #[test]
    fn a_copy_is_named_by_its_title_read_only_and_written_anew_where_it_was_changed() {
        let tmp = ew_testdir::Tmp::new("document-copy");
        let pdf = b"%PDF-1.7\n%%EOF\n";
        let path = read_only_copy(&tmp.0, "Manual: a/b?", AssetFormat::Pdf, pdf).expect("a copy");
        assert_eq!(path.file_name().and_then(|n| n.to_str()), Some("Manual  a b.pdf"));
        assert!(std::fs::metadata(&path).expect("there").permissions().readonly());
        assert_eq!(
            read_only_copy(&tmp.0, "Manual: a/b?", AssetFormat::Pdf, pdf).expect("again"),
            path
        );
        let mut permissions = std::fs::metadata(&path).expect("there").permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        std::fs::set_permissions(&path, permissions).expect("writable");
        std::fs::write(&path, b"other").expect("changed");
        let again = read_only_copy(&tmp.0, "Manual: a/b?", AssetFormat::Pdf, pdf).expect("anew");
        assert_eq!(std::fs::read(again).expect("read"), pdf);
        assert_eq!(copy_name("..", "pdf"), "document.pdf");
        assert_eq!(copy_name("NUL", "png"), "document.png");
    }
}
