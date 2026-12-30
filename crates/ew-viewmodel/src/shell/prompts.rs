// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The table of the file dialogs' prompts: for each [`Prompt`] its title, the answer it asks for, the file name a
//! save starts with and its filters. The desktop program builds its native dialog from it; the window says nothing of
//! its own.

use super::imports::import_extensions;
use crate::key;
use crate::strings;

/// What the file dialog of the window must ask for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prompt {
    /// An existing project directory (Open).
    OpenFolder,
    /// A new, empty directory (Save As, the wizard's template).
    NewFolder,
    /// A folder that new projects are made in (New project's Browse…).
    Folder,
    /// A PDF file name (Export).
    SavePdf,
    /// The folder a DXF set goes into, empty or holding a DXF set only (Output ▸ Export DXF…).
    SaveDxf,
    /// An existing QElectroTech project file (Import).
    OpenQet,
    /// An existing parts file: a CSV or XLSX table, a DXF outline, an EPLAN parts file or a symbol file (Import… in
    /// Parts).
    OpenPartsFile,
    /// An image file the asset store accepts: SVG, PNG or JPEG (Insert, Image).
    OpenImage,
    /// The documents a part takes, one or several: PDF, PNG or JPEG (Add files… of a part's sheet).
    OpenDocument,
    /// A font file of one typeface, TTF or OTF (Text styles' Choose a font file…).
    OpenFont,
    /// A DXF drawing of a part's front (the sheet's Import outline…).
    OpenOutline,
    /// An existing keymap file (the keymap editor's Import…).
    OpenKeymap,
    /// A keymap file name (the keymap editor's Export…).
    SaveKeymap,
    /// A table file name, XLSX or CSV (a navigator table's Export table…).
    SaveTable,
    /// An existing table file, XLSX or CSV (Import table…).
    OpenTable,
    /// An `.ewz` file name (File ▸ Export .ewz…).
    SaveEwz,
    /// An existing `.ewz` (`file.open_ewz`).
    OpenEwz,
    /// An existing QElectroTech project, `.ewz`, DXF, DWG or PDF (File ▸ Import…).
    OpenImport,
    /// The program of the ODA File Converter (a DWG import).
    OpenConverter,
    /// A symbol file to import into Parts' drawing.
    OpenSymbol,
    /// A symbol authoring file name (the drawing's Export draft).
    SaveSymbol,
    /// A PLC exchange file name of the chosen format, whose extension (`aml`, `xlsx`, `xml`) this holds (PLC
    /// exchange…'s export).
    SavePlcExchange(&'static str),
    /// An existing PLC exchange file, AML or a TIA tag workbook (PLC exchange…'s import).
    OpenPlcExchange,
    /// The archive a rework list compares with: a release's, `.ewarchive`, or a project archive, `.ewz` (Rework list…'s
    /// Archive file…).
    OpenArchive,
    /// A rework list file name, XLSX or CSV (Rework list…'s Export…).
    SaveRework,
    /// The folder the label files go into (Labels…' Export).
    LabelFolder,
    /// The file the package for the workshop is written to (Package…' Choose…).
    SavePackage,
}

/// The answer a file dialog asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PickKind {
    /// A folder.
    Folder,
    /// An existing file.
    File,
    /// One existing file or several.
    Files,
    /// The name of a file to write.
    Save,
}

/// What the file dialog of a [`Prompt`] shows.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PromptSpec {
    /// The dialog's title.
    pub title: &'static str,
    /// The answer it asks for.
    pub kind: PickKind,
    /// The file name a save starts with.
    pub file_name: Option<String>,
    /// The filters in the order offered, each a name with its extensions.
    pub filters: Vec<(String, Vec<&'static str>)>,
}

impl Prompt {
    /// The file dialog of this prompt in the window's language.
    pub fn spec(self) -> PromptSpec {
        let title = |k| strings::text(k);
        let name = |k| Some(strings::text(k).to_owned());
        let filter = |name: &str, extensions: &[&'static str]| (name.to_owned(), extensions.to_vec());
        let (title, kind, file_name, filters) = match self {
            Prompt::OpenFolder => (title(key!("prompt-open-title")), PickKind::Folder, None, vec![]),
            Prompt::NewFolder => (
                title(key!("prompt-save-as-title")),
                PickKind::Folder,
                None,
                vec![],
            ),
            Prompt::OpenQet => (
                title(key!("prompt-open-qet-title")),
                PickKind::File,
                None,
                vec![filter("QElectroTech", &["qet"])],
            ),
            Prompt::OpenPartsFile => {
                let mut filters = vec![filter(
                    strings::text(key!("prompt-parts-filter")),
                    &super::imports::parts_import_extensions(),
                )];
                for ext in super::imports::PARTS_TABLE_EXTENSIONS {
                    filters.push(filter(&ext.to_ascii_uppercase(), &[ext]));
                }
                filters.push(filter("DXF", &super::imports::PARTS_OUTLINE_EXTENSIONS));
                filters.push(filter("EPLAN", &super::imports::eplan_parts_extensions()));
                filters.push(filter(
                    strings::text(key!("prompt-symbol-filter")),
                    &super::imports::symbol_only_extensions(),
                ));
                (
                    title(key!("prompt-open-parts-title")),
                    PickKind::Files,
                    None,
                    filters,
                )
            }
            Prompt::OpenImage => (
                title(key!("prompt-open-image-title")),
                PickKind::File,
                None,
                vec![filter(
                    strings::text(key!("prompt-image-filter")),
                    &["svg", "png", "jpg", "jpeg"],
                )],
            ),
            Prompt::OpenDocument => (
                title(key!("prompt-open-document-title")),
                PickKind::Files,
                None,
                vec![filter(
                    strings::text(key!("prompt-document-filter")),
                    &["pdf", "png", "jpg", "jpeg"],
                )],
            ),
            Prompt::OpenFont => (
                title(key!("prompt-open-font-title")),
                PickKind::File,
                None,
                vec![filter("TrueType, OpenType", &["ttf", "otf"])],
            ),
            Prompt::OpenOutline => (
                title(key!("prompt-open-outline-title")),
                PickKind::File,
                None,
                vec![filter("DXF", &["dxf"])],
            ),
            Prompt::SavePdf => (
                title(key!("prompt-export-title")),
                PickKind::Save,
                name(key!("prompt-pdf-name")),
                vec![filter("PDF", &["pdf"])],
            ),
            // Output ▸ Export DXF…: the folder the set goes into.
            Prompt::SaveDxf => (
                title(key!("prompt-export-dxf-title")),
                PickKind::Folder,
                None,
                vec![],
            ),
            // The keymap editor's Import… and Export….
            Prompt::OpenKeymap => (
                title(key!("prompt-open-keymap-title")),
                PickKind::File,
                None,
                vec![filter("TOML", &["toml"])],
            ),
            Prompt::SaveKeymap => (
                title(key!("prompt-save-keymap-title")),
                PickKind::Save,
                name(key!("prompt-keymap-name")),
                vec![filter("TOML", &["toml"])],
            ),
            // A navigator table's Export table… and Import table….
            Prompt::SaveTable => (
                title(key!("prompt-export-table-title")),
                PickKind::Save,
                name(key!("prompt-table-name")),
                vec![filter("XLSX", &["xlsx"]), filter("CSV", &["csv"])],
            ),
            Prompt::OpenTable => (
                title(key!("prompt-open-table-title")),
                PickKind::File,
                None,
                vec![filter("XLSX", &["xlsx"]), filter("CSV", &["csv"])],
            ),
            // File ▸ Export .ewz… and Open .ewz….
            Prompt::SaveEwz => (
                title(key!("prompt-export-ewz-title")),
                PickKind::Save,
                name(key!("prompt-ewz-name")),
                vec![filter("EWZ", &["ewz"])],
            ),
            Prompt::OpenEwz => (
                title(key!("prompt-open-ewz-title")),
                PickKind::File,
                None,
                vec![filter("EWZ", &["ewz"])],
            ),
            // The chosen format's file: its extension names the file and its one filter.
            Prompt::SavePlcExchange(extension) => (
                title(key!("prompt-plc-export-title")),
                PickKind::Save,
                Some(format!("plc.{extension}")),
                vec![filter(&extension.to_uppercase(), &[extension])],
            ),
            // Rework list…'s Archive file… and Export….
            Prompt::OpenArchive => (
                title(key!("prompt-open-archive-title")),
                PickKind::File,
                None,
                vec![filter("EWARCHIVE, EWZ", &["ewarchive", "ewz"])],
            ),
            Prompt::LabelFolder => (
                title(key!("prompt-label-folder-title")),
                PickKind::Folder,
                None,
                vec![],
            ),
            Prompt::SavePackage => (
                title(key!("prompt-package-title")),
                PickKind::Save,
                None,
                vec![filter("ZIP", &["zip"])],
            ),
            Prompt::SaveRework => (
                title(key!("prompt-save-rework-title")),
                PickKind::Save,
                name(key!("prompt-rework-name")),
                vec![filter("XLSX", &["xlsx"]), filter("CSV", &["csv"])],
            ),
            Prompt::OpenPlcExchange => (
                title(key!("prompt-plc-import-title")),
                PickKind::File,
                None,
                vec![filter("AutomationML", &["aml"]), filter("XLSX", &["xlsx"])],
            ),
            // File ▸ Import…: a QElectroTech project or a project archive, both offered at once.
            Prompt::OpenImport => (
                title(key!("prompt-import-title")),
                PickKind::File,
                None,
                vec![filter(
                    strings::text(key!("prompt-import-filter")),
                    &import_extensions(),
                )],
            ),
            // A DWG import's converter: any program file.
            Prompt::OpenConverter => (
                title(key!("prompt-converter-title")),
                PickKind::File,
                None,
                vec![],
            ),
            // The drawing's symbol files: an import, Export draft.
            Prompt::OpenSymbol => (
                title(key!("prompt-open-symbol-title")),
                PickKind::File,
                None,
                vec![filter(
                    strings::text(key!("prompt-symbol-filter")),
                    &super::symbol_document::FILE_EXTENSIONS,
                )],
            ),
            Prompt::SaveSymbol => (
                title(key!("prompt-save-symbol-title")),
                PickKind::Save,
                name(key!("prompt-symbol-name")),
                vec![filter("JSON", &["json"])],
            ),
            Prompt::Folder => (title(key!("prompt-folder-title")), PickKind::Folder, None, vec![]),
        };
        PromptSpec {
            title,
            kind,
            file_name,
            filters,
        }
    }
}
