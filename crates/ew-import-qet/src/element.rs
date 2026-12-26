// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading one element definition into library copies ([`read_element`]), and the importer of standalone
//! `.elmt` files ([`QetElementImporter`]).

use std::collections::BTreeMap;

use ew_ids::{Id, Uuid, v5};
use ew_interop_api::{
    Code, ImportBatch, ImportContext, ImportError, ImportInput, ImportReport, InputNameError, Limits,
    LineageInfo, QetSay, ReportEntry, Severity, SourceInfo, SourceRef, check_file_name,
};
use ew_mltext::{Ident, LangTag, MlText};
use ew_schema::{
    AnchorPolicy, CpDef, Discipline, FnDef, FnFlags, ImportLineage, ItemMeta, KeyedList, LibCopy,
    LibDocument, LibItem, LibRef, Library, LineageAnchor, Project, Record, RepType, Set, Sha256, SymbolCp,
    SymbolDef, starter,
    starter::{as_own, stands_for},
};
use ew_units::Grid;
use roxmltree::{Document, Node, ParsingOptions};
use serde::Serialize;
use serde_json::Value;
use sha2::Digest;

use crate::canon;
use crate::decimal::Decimal;
use crate::fndef::{self, Told};
use crate::prims::{self, Parsed, PrimCtx};
use crate::project::builtins::Builtins;

/// The semantic version of every imported library item: imports have no version of their own.
pub const ITEM_VERSION: &str = "1.0.0";

/// The source key of the `ImportLineage` record an import creates (`v5(namespace, "qet:lineage")`).
pub const LINEAGE_KEY: &str = "qet:lineage";

/// Where a definition comes from: the file name (never a path) and, for a definition embedded in a
/// project, its collection path (`embed://import/…`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ElementSource<'a> {
    file: &'a str,
    path: Option<&'a str>,
}

impl<'a> ElementSource<'a> {
    /// The source `file` name and, for a definition embedded in a project, its collection `path`
    /// (`embed://…`, not validated).
    ///
    /// # Errors
    ///
    /// [`InputNameError`] if `file` is empty or is a path (see [`check_file_name`]).
    pub fn new(file: &'a str, path: Option<&'a str>) -> Result<ElementSource<'a>, InputNameError> {
        check_file_name(file)?;
        Ok(ElementSource { file, path })
    }

    /// The source file name (never a path).
    pub fn file(&self) -> &'a str {
        self.file
    }

    /// The definition's collection path inside a project, if any.
    pub fn path(&self) -> Option<&'a str> {
        self.path
    }
}

/// The starter FnDef of a key, as the host's starter content has it.
pub type Starter<'a> = dyn Fn(&str) -> Option<FnDef> + Sync + 'a;

/// One imported definition.
#[derive(Clone, PartialEq, Debug)]
pub struct ElementImport {
    /// The symbol.
    pub symbol: LibCopy<SymbolDef>,
    /// The generated function definition; `None` when the symbol references a built-in one
    /// (`next_report`, `previous_report` → `ew.fn.ip`).
    pub fndef: Option<LibCopy<FnDef>>,
    /// Findings, in order.
    pub entries: Vec<ReportEntry>,
    /// The definition's `version` attribute.
    pub version: Option<String>,
    /// The definition's `link_type` (default `simple`).
    pub link_type: String,
    /// The definition's `kindInformations` (name → trimmed text): a master's `type` says where its cross-reference
    /// and its slaves' print (doc 14 §4.5), whatever FnDef its symbol names.
    pub kind: BTreeMap<String, String>,
    /// The identity key `qet:eldef:<hex>`.
    pub key: String,
}

/// Parses `xml` with the limits: DTDs refused, at most `max_xml_nodes` nodes, element depth at most
/// `max_xml_depth`, attribute values at most `max_attribute_bytes`.
pub(crate) fn parse_xml<'i>(xml: &'i str, limits: &Limits) -> Result<Document<'i>, ImportError> {
    let opts = ParsingOptions {
        allow_dtd: false,
        nodes_limit: limits.max_xml_nodes,
        ..ParsingOptions::default()
    };
    let doc = Document::parse_with_options(xml, opts).map_err(|e| match e {
        roxmltree::Error::NodesLimitReached => ImportError::limit(
            ew_interop_api::LimitWhat::XmlNodeCount,
            u64::from(limits.max_xml_nodes),
        ),
        roxmltree::Error::DtdDetected => ImportError::malformed(ew_interop_api::RefuseSay::Doctype, Some(1)),
        e => ImportError::malformed(
            ew_interop_api::RefuseSay::XmlReader {
                reason: ew_interop_api::ReaderSaid::of(e.to_string()),
            },
            Some(e.pos().row),
        ),
    })?;
    // Depth and attribute sizes, iteratively.
    let mut stack = vec![(doc.root_element(), 1u32)];
    while let Some((node, depth)) = stack.pop() {
        if depth > limits.max_xml_depth {
            return Err(ImportError::limit(
                ew_interop_api::LimitWhat::XmlDepth,
                u64::from(limits.max_xml_depth),
            ));
        }
        if node
            .attributes()
            .any(|a| a.value().len() > limits.max_attribute_bytes)
        {
            return Err(ImportError::limit(
                ew_interop_api::LimitWhat::XmlAttributeSize,
                limits.max_attribute_bytes as u64,
            ));
        }
        stack.extend(node.children().filter(Node::is_element).map(|c| (c, depth + 1)));
    }
    Ok(doc)
}

/// The child element of `node` named `name`.
pub(crate) fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children()
        .find(|c| c.is_element() && c.tag_name().name() == name)
}

/// SHA-256 over the canonical compact JSON of a library item (doc 05 §13.2).
fn item_sha256<T: Serialize>(item: &T) -> Sha256 {
    let json = serde_json::to_string(item).unwrap_or_default();
    Sha256(sha2::Sha256::digest(json.as_bytes()).into())
}

/// A library copy of `item` with ID `item_id` in the project's QET import library, whose `library_id` is
/// the project ID (doc 05 §13.2).
fn lib_copy<T: Serialize>(library: Id<Library>, item_id: Id<LibItem>, item: T) -> LibCopy<T> {
    LibCopy {
        id: v5::lib_copy_id(library.as_uuid(), item_id.as_uuid()),
        v: 1,
        library_id: library,
        item_id,
        version: ITEM_VERSION.to_owned(),
        sha256: item_sha256(&item),
        item,
    }
}

/// Reads one element definition from `xml` into the lineage `lineage`, as library copies of the QET import
/// library of `project` (see the crate documentation for the mapping). The nesting depth and the attribute
/// counts are checked by a flat scan first ([`crate::xml::prescan`]) and the tree is parsed on a thread with
/// a stack sized for the depth ([`crate::xml`]).
///
/// # Errors
///
/// [`ImportError::Malformed`] for malformed XML or a DOCTYPE; [`ImportError::LimitExceeded`] for an exceeded
/// node, depth, attribute-count, attribute-work, markup-character, text-node or attribute-size limit, or for a
/// definition with more than 65,535 terminals (`what` is `"terminals per element definition"`; EW-IMP-001
/// for the file);
/// [`ImportError::Unsupported`] if the root is not `<definition type="element">`.
///
/// `starter` gives the starter FnDef of a key, whose words the definition takes (doc 14 §4.18); without it the definition
/// stays in QElectroTech's words.
pub fn read_element(
    xml: &str,
    src: &ElementSource<'_>,
    lineage: &LineageInfo,
    project: Id<Project>,
    limits: &Limits,
    starter: &Starter<'_>,
) -> Result<ElementImport, ImportError> {
    let depth = crate::xml::prescan(xml, limits)?;
    let library: Id<Library> = Id::from_uuid(project.as_uuid());
    crate::xml::with_parser_stack(depth, || {
        read_on_stack(xml, src, lineage, library, limits, starter, false)
    })
}

/// [`read_element`] after the pre-scan, on the parser thread (the project importer calls it for every
/// embedded definition from inside its own parser thread, with `instance_texts`: see
/// [`PrimCtx::instance_texts`]).
pub(crate) fn read_on_stack(
    xml: &str,
    src: &ElementSource<'_>,
    lineage: &LineageInfo,
    library: Id<Library>,
    limits: &Limits,
    starter: &Starter<'_>,
    instance_texts: bool,
) -> Result<ElementImport, ImportError> {
    let doc = parse_xml(xml, limits)?;
    let root = doc.root_element();
    if root.tag_name().name() != "definition" || root.attribute("type") != Some("element") {
        return Err(ImportError::unsupported(
            ew_interop_api::RefuseSay::QetRootNotDefinition {
                root: ew_interop_api::Datum::from_file(root.tag_name().name()),
            },
        ));
    }
    let version = root.attribute("version").map(str::to_owned);
    let link_type = root.attribute("link_type").unwrap_or("simple").to_owned();
    let uuid = child(root, "uuid")
        .and_then(|n| n.attribute("uuid"))
        .map(str::to_owned);

    // Every finding goes through `ctx`: located by its line index and capped per definition.
    let mut ctx = PrimCtx::new(src.file(), src.path(), Decimal::ZERO, Decimal::ZERO);
    ctx.instance_texts = instance_texts;

    // Names.
    let mut names: Vec<(LangTag, String)> = Vec::new();
    let mut first_name: Option<String> = None;
    if let Some(n) = child(root, "names") {
        for name in n
            .children()
            .filter(|c| c.is_element() && c.tag_name().name() == "name")
        {
            // The text nodes around a comment join, and white space collapses, as in the canonical XML.
            let raw: String = name
                .children()
                .filter(Node::is_text)
                .filter_map(|c| c.text())
                .collect();
            let text = canon::collapse_whitespace(&raw);
            if first_name.is_none() && !text.is_empty() {
                first_name = Some(text.clone());
            }
            let lang = name.attribute("lang").unwrap_or("");
            match LangTag::parse_lenient(lang) {
                Ok(tag) => names.push((tag, text)),
                Err(_) => ctx.unsupported(
                    name,
                    QetSay::NameLanguageDropped {
                        value: ew_interop_api::Datum::from_file(lang),
                    },
                ),
            }
        }
    }

    // Kind informations.
    let mut kind: BTreeMap<String, String> = BTreeMap::new();
    if let Some(k) = child(root, "kindInformations") {
        for info in k
            .children()
            .filter(|c| c.is_element() && c.tag_name().name() == "kindInformation")
        {
            if let Some(name) = info.attribute("name") {
                kind.insert(name.to_owned(), info.text().unwrap_or("").trim().to_owned());
            }
        }
    }

    // Other children.
    let mut parsed = Parsed::default();
    for node in root.children().filter(Node::is_element) {
        match node.tag_name().name() {
            "description" => prims::parse_description(node, &mut ctx, &mut parsed),
            "uuid" | "names" | "kindInformations" | "informations" | "elementInformations" => {}
            other => ctx.unsupported(
                node,
                QetSay::ElementUnsupported {
                    name: ew_interop_api::Datum::from_file(other),
                },
            ),
        }
    }

    // CP indices are `u16`.
    let too_many_terminals = || {
        ImportError::limit(
            ew_interop_api::LimitWhat::TerminalsPerDefinition,
            u64::from(u16::MAX),
        )
    };
    if u16::try_from(parsed.terminals.len()).is_err() {
        return Err(too_many_terminals());
    }

    // Identity.
    let digest = canon::identity_sha256(root);
    let key = canon::identity_key(&digest);
    let fndef_key = format!("{key}#fndef");
    let symbol_item: Id<LibItem> = v5::imported_id(lineage.namespace, &key);
    let fndef_item: Id<LibItem> = v5::imported_id(lineage.namespace, &fndef_key);
    let source_ref = |k: &str| {
        serde_json::to_value(SourceRef {
            lineage: lineage.id,
            key: k.to_owned(),
            extra: BTreeMap::new(),
        })
        .unwrap_or(Value::Null)
    };

    let mut sources = vec![format!("qet.file:{}", src.file())];
    if let Some(p) = src.path() {
        sources.push(format!("qet.path:{p}"));
    }
    if let Some(n) = &first_name {
        sources.push(format!("qet.name:{n}"));
    }
    if let Some(u) = &uuid {
        sources.push(format!("qet.uuid:{u}"));
    }
    if let Some(v) = &version {
        sources.push(format!("qet.version:{v}"));
    }
    sources.push(format!("qet.key:{key}"));
    let meta = ItemMeta {
        sources,
        foreign_terms: true,
        ..ItemMeta::default()
    };

    // Function semantics.
    let told = fndef::read(&link_type, &kind, src.path(), parsed.terminals.len());
    let (fndef_ref, fndef_copy) = match told {
        Told::Builtin(builtin) => {
            let item: Id<LibItem> = Id::from_uuid(v5::library_item_id(starter::LIBRARY, builtin));
            let mut extra = BTreeMap::new();
            extra.insert("key".to_owned(), Value::String(builtin.to_owned()));
            let r = LibRef {
                library: Id::from_uuid(starter::LIBRARY),
                item,
                version_req: starter::VERSION_REQ.to_owned(),
                extra,
            };
            (r, None)
        }
        Told::Generated(g) => {
            let cps = parsed
                .terminals
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    let idx = u16::try_from(i).map_err(|_| too_many_terminals())?;
                    let mut extra = BTreeMap::new();
                    extra.insert("qet.type".to_owned(), Value::String(t.kind.clone()));
                    let designation = match Ident::from_input(&t.name) {
                        Ok(d) => d,
                        Err(_) => {
                            extra.insert("qet.name".to_owned(), Value::String(t.name.clone()));
                            Ident::from_input(&(i + 1).to_string())
                                .unwrap_or_else(|_| unreachable!("a decimal is an identifier"))
                        }
                    };
                    Ok(CpDef {
                        idx,
                        designation,
                        alias: None,
                        discipline: Discipline::Electrical,
                        potential_role: g.potential_role.clone(),
                        source_output: false,
                        optional: false,
                        level: None,
                        side: None,
                        clamp: None,
                        physical: true,
                        port_role: None,
                        extra,
                    })
                })
                .collect::<Result<Vec<_>, ImportError>>()?;
            // Terminals are numbered by definition order, so a duplicate `idx` cannot occur; `Malformed` is the
            // closest importer error (ImportError has no internal-error variant).
            let cps = KeyedList::from_vec(cps)
                .map_err(|_| ImportError::malformed(ew_interop_api::RefuseSay::QetFnDefDuplicateCps, None))?;
            let mut extra = BTreeMap::new();
            if !kind.is_empty() {
                let obj = kind
                    .iter()
                    .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                    .collect::<serde_json::Map<_, _>>();
                extra.insert("qet.kind".to_owned(), Value::Object(obj));
            }
            extra.insert("source_ref".to_owned(), source_ref(&fndef_key));
            let def = FnDef {
                valve_model: None,
                meta: meta.clone(),
                category: g.category,
                contact_kind: g.contact_kind,
                cps,
                internal: g.internal,
                flags: FnFlags::default(),
                extra,
            };
            // What it is among the program's functions (doc 14 §4.18); the report says what stays a box.
            if let Some(say) = g.box_say.filter(|_| stands_for(&def).is_none()) {
                ctx.report(root, Code::BLACK_BOX, Severity::Warning, say);
            }
            let def = as_own(&def, starter).unwrap_or(def);
            let r = LibRef {
                library,
                item: fndef_item,
                version_req: "^1".to_owned(),
                extra: BTreeMap::new(),
            };
            (r, Some(lib_copy(library, fndef_item, def)))
        }
    };

    // Symbol.
    let cps = parsed
        .terminals
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let idx = u16::try_from(i).map_err(|_| too_many_terminals())?;
            let mut extra = BTreeMap::new();
            if let Some(u) = &t.uuid {
                extra.insert("qet.uuid".to_owned(), Value::String(u.clone()));
            }
            Ok(SymbolCp {
                idx,
                fn_cp: idx,
                pos: t.pos,
                dir: t.dir.clone(),
                discipline: Discipline::Electrical,
                interface: None,
                port_label: None,
                extra,
            })
        })
        .collect::<Result<Vec<_>, ImportError>>()?;
    // Terminals are numbered by definition order, so a duplicate `idx` cannot occur; `Malformed` is the
    // closest importer error (ImportError has no internal-error variant).
    let cps = KeyedList::from_vec(cps)
        .map_err(|_| ImportError::malformed(ew_interop_api::RefuseSay::QetSymbolDuplicateCps, None))?;
    let mut extra = BTreeMap::new();
    extra.insert("qet.link_type".to_owned(), Value::String(link_type.clone()));
    extra.insert("source_ref".to_owned(), source_ref(&key));
    let symbol = SymbolDef {
        meta,
        name: MlText::from_langs(names),
        keywords: Set::default(),
        rep_type: if link_type == "thumbnail" {
            RepType::Graphic
        } else {
            RepType::MultiLine
        },
        fndef: fndef_ref,
        grid: Grid::QET_10PX,
        graphics: parsed.graphics,
        cps,
        text_slots: parsed.slots,
        arrangements: Vec::new(),
        anchor: AnchorPolicy::Origin,
        link_points: Vec::new(),
        extra_variants: Vec::new(),
        iec60617_ref: None,
        iso1219_ref: None,
        extra,
    };

    Ok(ElementImport {
        symbol: lib_copy(library, symbol_item, symbol),
        fndef: fndef_copy,
        entries: ctx.take_entries(),
        version,
        link_type,
        kind,
        key,
    })
}

impl ElementImport {
    /// Appends `slots` to the symbol's text slots and hashes the symbol again: the slots a project's placed
    /// elements need beyond the definition's own (the cross-reference and interruption-point name slots of
    /// doc 14 §4.6, in the styles the elements print them in).
    pub(crate) fn add_slots(&mut self, slots: Vec<ew_schema::TextSlot>) {
        if slots.is_empty() {
            return;
        }
        self.symbol.item.text_slots.extend(slots);
        self.symbol.sha256 = item_sha256(&self.symbol.item);
    }

    /// The definition bound by the symbol map's row `b` (doc 14 §4.17): its symbol names the row's starter FnDef, each
    /// terminal the CP the row gives it, and no FnDef is generated; the symbol is another item than the unmapped one
    /// (its key carries the row's FnDef and CPs), so a re-import adds it beside the copy the project holds.
    ///
    /// # Errors
    ///
    /// The refusal when the row's CPs do not fit the definition's terminals: a message kind with arguments.
    pub(crate) fn bind(
        &mut self,
        b: &crate::symbol_map::Binding,
        namespace: Uuid,
        name: &str,
    ) -> Result<(), ew_interop_api::RefuseSay> {
        use ew_interop_api::RefuseSay as R;
        let terminals = self.symbol.item.cps.as_slice().len();
        let fn_cps: Vec<u16> = match &b.cps {
            Some(cps) if cps.len() == terminals => cps.clone(),
            Some(cps) => {
                return Err(R::QetMapCpsCount {
                    line: b.line.into(),
                    name: ew_interop_api::Datum::from_file(name),
                    terminals: terminals.into(),
                    count: cps.len().into(),
                });
            }
            None => {
                let own: Vec<u16> = b.fndef.item.cps.iter().map(|c| c.idx).collect();
                if terminals > own.len() {
                    return Err(R::QetMapCpsFewer {
                        line: b.line.into(),
                        name: ew_interop_api::Datum::from_file(name),
                        terminals: terminals.into(),
                        key: ew_interop_api::Datum::from_file(b.key.as_str()),
                        count: own.len().into(),
                    });
                }
                own[..terminals].to_vec()
            }
        };
        let cps: Vec<SymbolCp> = self
            .symbol
            .item
            .cps
            .as_slice()
            .iter()
            .zip(&fn_cps)
            .map(|(cp, f)| SymbolCp {
                fn_cp: *f,
                ..cp.clone()
            })
            .collect();
        self.symbol.item.cps =
            KeyedList::from_vec(cps).map_err(|_| R::QetMapCpsDuplicate { line: b.line.into() })?;
        let mut extra = BTreeMap::new();
        extra.insert("key".to_owned(), Value::String(b.key.clone()));
        self.symbol.item.fndef = LibRef {
            library: Id::from_uuid(b.fndef.library_id.as_uuid()),
            item: Id::from_uuid(b.fndef.item_id.as_uuid()),
            version_req: starter::VERSION_REQ.to_owned(),
            extra,
        };
        let list: Vec<String> = fn_cps.iter().map(u16::to_string).collect();
        self.symbol
            .item
            .meta
            .sources
            .push(format!("qet.map:{}:{}", b.key, list.join(" ")));
        let item: Id<LibItem> = v5::imported_id(
            namespace,
            &format!("{}#map:{}:{}", self.key, b.key, list.join(" ")),
        );
        self.symbol.item_id = item;
        self.symbol.id = v5::lib_copy_id(self.symbol.library_id.as_uuid(), item.as_uuid());
        self.symbol.sha256 = item_sha256(&self.symbol.item);
        self.fndef = None;
        // No generic black box stands for it any more.
        self.entries.retain(|e| e.code != ew_interop_api::Code::BLACK_BOX);
        Ok(())
    }
}

/// The importer of standalone `.elmt` element definition files.
///
/// A file imported without a target lineage starts a new one anchored on the file's SHA-256
/// (`FirstImportSha256`, importer `"qet"`), whose `ImportLineage` record (ID `v5(namespace, "qet:lineage")`)
/// is part of the batch.
#[derive(Clone, Debug, Default)]
pub struct QetElementImporter {
    starter: Builtins,
}

impl QetElementImporter {
    /// The importer that writes what an element is by the starter content `docs` (`content/fndefs`; doc 14 §4.18).
    pub fn with_library(docs: impl IntoIterator<Item = LibDocument>) -> QetElementImporter {
        QetElementImporter {
            starter: Builtins::new(docs),
        }
    }

    /// Imports one file.
    ///
    /// # Errors
    ///
    /// [`ImportError`] when the file as a whole cannot be read; item-level problems are report entries.
    pub fn import(&self, input: &ImportInput, ctx: &mut ImportContext) -> Result<ImportBatch, ImportError> {
        let size = input.bytes().len() as u64;
        // The context's limits apply where stricter than the element-definition preset (16 MiB input), so a
        // context carrying the general defaults reads a standalone definition under the preset.
        let limits = ctx.limits.stricter(Limits::element_definition());
        if size > limits.max_input_bytes {
            return Err(ImportError::limit(
                ew_interop_api::LimitWhat::InputSize,
                limits.max_input_bytes,
            ));
        }
        let bytes = input
            .bytes()
            .strip_prefix(b"\xEF\xBB\xBF")
            .unwrap_or(input.bytes());
        let xml = std::str::from_utf8(bytes).map_err(|e| {
            ImportError::unsupported(ew_interop_api::RefuseSay::NotUtf8At {
                byte: e.valid_up_to().into(),
            })
        })?;

        let mut records = Vec::new();
        let lineage = match ctx.lineage {
            Some(l) => l,
            None => {
                let namespace = v5::lineage_namespace(
                    crate::IMPORTER_ID,
                    &v5::LineageAnchor::FirstImportSha256(input.sha256()),
                )
                .unwrap_or_else(|_| unreachable!("\"qet\" is a valid importer name"));
                let id: Id<ImportLineage> = v5::imported_id(namespace, LINEAGE_KEY);
                records.push(Record::ImportLineage(ImportLineage {
                    id,
                    v: 1,
                    importer: Ident::from_input(crate::IMPORTER_ID)
                        .unwrap_or_else(|_| unreachable!("\"qet\" is an identifier")),
                    source_name: input.name().to_owned(),
                    anchor: LineageAnchor::FirstImportSha256(Sha256(input.sha256())),
                    namespace: Id::from_uuid(namespace),
                    last_source_sha256: Some(Sha256(input.sha256())),
                    last_run: None,
                    extra: BTreeMap::new(),
                }));
                LineageInfo { id, namespace }
            }
        };

        let src = ElementSource::new(input.name(), None)
            .map_err(|e| ImportError::unsupported(ew_interop_api::Say::from(e)))?;
        let el = read_element(xml, &src, &lineage, ctx.project, &limits, &|key| {
            self.starter.fndef(key).map(|c| c.item.clone())
        })?;

        let mut report = ImportReport::new(
            crate::IMPORTER_ID,
            crate::IMPORTER_VERSION,
            SourceInfo {
                name: input.name().to_owned(),
                sha256: input.sha256(),
                size,
                format: "qet-element".to_owned(),
                format_version: el.version.clone(),
                detail: Some(format!("link type {}", el.link_type)),
            },
        );
        for e in el.entries {
            report.push(e);
        }
        let mut lib = vec![LibDocument::Symbol(el.symbol)];
        if let Some(f) = el.fndef {
            lib.push(LibDocument::Fndef(f));
        }
        lib.sort_by_key(|d| match d {
            LibDocument::Fndef(c) => (0, c.id.as_uuid()),
            LibDocument::Symbol(c) => (1, c.id.as_uuid()),
            _ => (2, Uuid::nil()),
        });
        for r in &records {
            *report
                .stats
                .per_kind
                .entry(r.kind_name().unwrap_or("?").to_owned())
                .or_default() += 1;
        }
        for d in &lib {
            let k = d.kind().map_or("?", |k| k.name());
            *report.stats.per_kind.entry(k.to_owned()).or_default() += 1;
        }
        Ok(ImportBatch {
            records,
            lib,
            assets: Vec::new(),
            report,
        })
    }
}
