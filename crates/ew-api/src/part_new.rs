// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A new part made in the window (`parts.new`): [`Session::new_part_draft`] opens Parts on an empty
//! draft; [`Session::new_part_command`] turns the draft into the part and the one command that brings it into the
//! project.
//!
//! **Where it is saved.** With [`PartSheet::to_library`] and a user library folder, the part goes into the person's
//! own parts library ("My parts", [`crate::eplan::USER_PARTS_KEY`], where the EPLAN import adds parts too) and the
//! project embeds that library copy (`library.embed`): the next project finds it there, and a change of it in
//! Parts gives My parts its next version ([`Session::own_parts_save`]). The parts only in this project that it names
//! (its plate, what it comes with, a piece's symbol) go into My parts with it in the same write, and the command is
//! then the `part.keep` that moves their uses to the kept copies (`Session::keep_named`). Otherwise it is a
//! project-local part (`parts.import`). A new part never overwrites another: its item ID is new, and a part of the
//! same number and manufacturer in the project or in My parts refuses the save at the part number.
//!
//! **What it holds.** The identity, the technical values and the bus section the form gives. Its function template
//! is the one a placement needs: a part without pins whose first interface has a starter port function is drawn by
//! that port (a switch or a device with ports, placed as a box with every socket); any other part with bus interfaces
//! keeps no template, so its ports are placed from the device's row (Place port).

use ew_commands::commands::{EmbedLibraryCopies, ImportParts};
use ew_format::library_copy_hash;
use ew_ids::{Id, Uuid, v5};
use ew_library::starter;
use ew_mltext::Ident;
use ew_schema::{ItemMeta, Kind, LibCopy, LibDocument, LibRef, Manufacturer, Part, Sha256, TemplateFn};
use serde_json::{Value, json};

use crate::part_editor::{BusRow, PartDraftError, PartSheet, bus_section, message, said};
use crate::{AnyCommand, Session};

/// What saving a new part does: the command that brings it into the project and the library it was added to.
#[derive(Clone, Debug)]
pub struct NewPart {
    /// `library.embed` of the library copy, or `parts.import` of a project-local part.
    pub command: AnyCommand,
    /// The name of the library the part was added to, as a person reads it ([`crate::parts::library_words`]); `None`
    /// for a project-local part.
    pub library: Option<crate::Text>,
    /// The parts only in this project that it names, kept in that library with it, each by its maker and number.
    pub with: Vec<String>,
}

/// What taking a part out of My parts did ([`Session::remove_own_part`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RemovedPart {
    /// Its part number.
    pub number: String,
    /// The tags of the project's devices that keep using the project's copy of it, sorted.
    pub devices: Vec<String>,
}

/// The starter document of `key`.
pub(crate) fn starter_doc(key: &str) -> Option<LibDocument> {
    LibDocument::from_json(starter::item(key)?.json).ok()
}

/// The reference to starter FnDef copy `c`, with its key for the reader and the caret requirement of its version.
pub(crate) fn fndef_ref(c: &LibCopy<ew_schema::FnDef>) -> LibRef {
    copy_ref(c, c.item.meta.key.as_ref())
}

/// The reference to library copy `c` of key `key`: its library and item, the versions of its minor version, its key
/// beside them.
pub(crate) fn copy_ref<T>(c: &LibCopy<T>, key: Option<&ew_mltext::Ident>) -> LibRef {
    let minor = c.version.split('.').take(2).collect::<Vec<_>>().join(".");
    let mut r = LibRef {
        library: Id::from_uuid(c.library_id.as_uuid()),
        item: Id::from_uuid(c.item_id.as_uuid()),
        version_req: format!("^{minor}"),
        extra: Default::default(),
    };
    if let Some(key) = key {
        r.extra
            .insert("key".into(), Value::String(key.as_str().to_owned()));
    }
    r
}

/// The starter port function that draws a port of `bus` (the FnDef of its starter port symbol), with its category.
fn port_fndef(bus: &ew_schema::BusSystem) -> Option<LibCopy<ew_schema::FnDef>> {
    let symbol = crate::output::bus_port_symbol_key(bus)?;
    let LibDocument::Symbol(s) = starter_doc(&symbol)? else {
        return None;
    };
    let key = s.item.fndef.extra.get("key")?.as_str()?.to_owned();
    match starter_doc(&key)? {
        LibDocument::Fndef(f) => Some(f),
        _ => None,
    }
}

/// Saving refuses a valve terminal's range of positions it cannot be made in, at its field
/// (`ew_derive::position_range_refusal`, doc 11 §3.2).
pub(crate) fn check_position_range(p: &Part) -> Result<(), PartDraftError> {
    match ew_derive::position_range_refusal(p) {
        Some((field, why)) => Err(PartDraftError::Field(said(field, why))),
        None => Ok(()),
    }
}

impl Session {
    /// The draft of a new part (`parts.new`): no manufacturer or number yet, kind device, unit piece, no bus interface,
    /// saved to My parts too.
    ///
    /// # Errors
    ///
    /// [`PartDraftError::Refused`] (`error-part-new-id`) when no new item ID can be drawn (no entropy).
    pub fn new_part_draft(&self) -> Result<PartSheet, PartDraftError> {
        let item = self
            .ids
            .try_next::<()>()
            .map_err(|_| PartDraftError::Refused(key!("error-part-new-id")))?
            .as_uuid();
        let original: Part = serde_json::from_value(json!({
            "manufacturer": {"library": Uuid::nil(), "item": Uuid::nil(), "version_req": "*"},
            "part_number": "-",
        }))
        .expect("a minimal part");
        let fields = crate::part_editor::identity_fields()
            .map(|f| {
                let text = match f {
                    "kind" => "device",
                    "unit" => "piece",
                    _ => "",
                };
                (f, text.to_owned())
            })
            .collect();
        let (rows, tables) = self.part_rows(&self.query(), &original);
        Ok(PartSheet {
            source: None,
            start: None,
            pieces: Vec::new(),
            levels: Vec::new(),
            bus_symbol: String::new(),
            copy: item,
            fields,
            tech: Vec::new(),
            rows,
            tables,
            outline: original
                .mech
                .as_ref()
                .map(|m| m.front_2d.clone())
                .unwrap_or_default(),
            messages: Vec::new(),
            library: None,
            version: "0.1.0".to_owned(),
            functions: Vec::new(),
            pins: Vec::new(),
            box_: None,
            defined: Vec::new(),
            box_part: false,
            added: Vec::new(),
            new: true,
            bus: Vec::<BusRow>::new(),
            to_library: true,
            own: false,
            users: 0,
            plc: crate::part_plc::PlcRows::new_part(),
            formed: Vec::new(),
            set_aside: Vec::new(),
            taken_over: Vec::new(),
            coils_gone: Vec::new(),
            followed: None,
            ports_drawn: Vec::new(),
            type_read: None,
            cable: crate::part_cable::CableRows::new_cable(),
            terminal: crate::part_terminal::TerminalRows::default(),
            drawn_with: None,
            drawn_faces: Vec::new(),
            fndef: None,
            manufacturer: (original.manufacturer.clone(), Vec::new()),
            // No category and no function yet.
            listed: None,
            fndefs: ew_derive::part_fields::Pieces::default(),
            read: original.clone(),
            original,
        })
    }

    /// The draft of a new part drawn with the symbol at `address` (`library:<library>:<item>`, the symbol editor's
    /// saved symbol): the symbol's function definition becomes the part's main function, so a device placed from the
    /// part is drawn with that symbol.
    ///
    /// # Errors
    ///
    /// [`PartDraftError::Refused`] (`reason-part-symbol-unsaved`) when no installed library holds that symbol;
    /// as [`Session::new_part_draft`].
    pub fn new_part_draft_for_symbol(&self, address: &str) -> Result<PartSheet, PartDraftError> {
        let symbol = self
            .installed_symbol(address)
            .ok_or(PartDraftError::Refused(key!("reason-part-symbol-unsaved")))?;
        let mut draft = self.new_part_draft()?;
        let name = symbol
            .item
            .name
            .as_neutral()
            .map(str::to_owned)
            .unwrap_or_else(|| {
                symbol
                    .item
                    .name
                    .languages()
                    .next()
                    .and_then(|l| symbol.item.name.get(l))
                    .unwrap_or_default()
                    .to_owned()
            });
        draft.drawn_with = Some(name);
        draft.fndef = Some(symbol.item.fndef.clone());
        Ok(draft)
    }

    /// The new part's item from a draft: the fields, the bus section and the function template a placement needs
    /// (see the module documentation); the manufacturer is the caller's.
    fn new_part_item(&self, draft: &PartSheet) -> Result<Part, PartDraftError> {
        let mut p = self.sectioned_item(draft)?;
        p.meta.key = Some(p.part_number.clone());
        Ok(p)
    }

    /// The item of a new part or of a part of the person's own (`PartSheet::own`): the identity fields over the held
    /// item, and the bus and PLC sections of the forms over the held sections, keeping every member the forms do not
    /// show (a port's connector and signal map, a valve terminal's positions), then the PLC section's own rows (a
    /// station's I/O lengths, the outputs' ratings) as typed. The pins and
    /// the function template are made again only when the PLC form's channels, pin pattern or supply pins changed;
    /// a template is given only to a part that has none.
    pub(crate) fn sectioned_item(&self, draft: &PartSheet) -> Result<Part, PartDraftError> {
        let (mut p, _) = self.draft_part(draft)?;
        let original = &draft.original;
        // A form left as it was leaves its section as it was, byte for byte.
        let held_bus: Vec<crate::part_editor::BusRow> = original
            .sections
            .bus
            .as_ref()
            .map(|b| b.ports.iter().map(crate::part_editor::BusRow::of).collect())
            .unwrap_or_default();
        if draft.new || draft.bus != held_bus {
            p.sections.bus =
                crate::part_editor::merge_bus(original.sections.bus.as_ref(), bus_section(&draft.bus)?);
        }
        if let Some(m) = crate::part_plc::check_plc(&draft.plc).into_iter().next() {
            return Err(PartDraftError::Field(m));
        }
        let held_plc = original.sections.plc.as_ref().map(crate::part_plc::rows_of);
        let untouched = !draft.new
            && draft.plc
                == held_plc
                    .clone()
                    .unwrap_or_else(crate::part_plc::PlcRows::new_part);
        let made = (!untouched)
            .then(|| crate::part_plc::plc_section(&draft.plc))
            .flatten();
        if !untouched && made.is_none() && draft.plc.role.trim().is_empty() {
            p.sections.plc = None;
        }
        // The PLC section; its pins are the sheet's with those its form gives, which `apply_pins` writes with a black-box
        // main function over them where the part has none, as the starter cards carry.
        if let Some((mut section, _)) = made {
            crate::part_plc::keep_unshown(&mut section, original.sections.plc.as_ref(), &draft.plc);
            p.sections.plc = Some(section);
        }
        self.apply_plc_rows(draft, &mut p)?;
        crate::part_terminal::apply(&draft.terminal, &crate::part_terminal::rows_of(original), &mut p);
        // A part made for a symbol is drawn with it: its function definition is the main template entry.
        if p.function_template.is_empty()
            && let Some(r) = &draft.fndef
        {
            p.function_template = vec![TemplateFn {
                fndef: r.clone(),
                main: true,
                cps: Vec::new(),
                symbol: None,
                extra: Default::default(),
            }];
        }
        // A cable part's cores from its section, a section left as it was byte for byte (the cores when only the outer
        // diameter changed, the bus systems when they did not); a new one without a description reads as the cable
        // does ("3G1.5 · BN BU GNYE").
        let held_cable = crate::part_cable::rows_of_part(original);
        if p.kind == ew_schema::PartKind::Cable && (draft.new || draft.cable != held_cable) {
            let without_diameter = |r: &crate::part_cable::CableRows| crate::part_cable::CableRows {
                diameter: String::new(),
                ..r.clone()
            };
            if draft.new || without_diameter(&draft.cable) != without_diameter(&held_cable) {
                p.sections.cable_cores = self
                    .cable_cores(&draft.cable, &original.sections.cable_cores)
                    .map_err(PartDraftError::Field)?;
            }
            // The outer diameter's one home is the cable section (doc 12 §3.9); an older part's technical value goes.
            if draft.new || draft.cable.diameter != held_cable.diameter {
                let diameter = crate::output::parse_mm(&draft.cable.diameter)
                    .filter(|n| *n > 0)
                    .and_then(|n| i64::try_from(n).ok())
                    .map(ew_units::Nm);
                let mut cable = p.sections.cable.take().unwrap_or_default();
                cable.outer_diameter = diameter;
                p.sections.cable = (cable != ew_schema::CableSection::default()).then_some(cable);
                let old = p
                    .tech_data
                    .iter()
                    .filter(|t| t.key.as_str() != crate::part_cable::OLD_DIAMETER)
                    .cloned()
                    .collect();
                p.tech_data = ew_schema::KeyedList::from_vec(old).unwrap_or_default();
            }
            // The bus systems the cable is made for (New bus cable…), beside the ports the section keeps.
            if draft.new || draft.cable.bus != held_cable.bus {
                let cable_for: Vec<ew_schema::BusSystem> = draft
                    .cable
                    .bus
                    .split_whitespace()
                    .filter_map(|w| serde_json::from_value(Value::String(w.to_owned())).ok())
                    .collect();
                let mut section = p.sections.bus.take().unwrap_or_default();
                section.cable_for = cable_for;
                p.sections.bus = (section != ew_schema::BusSection::default()).then_some(section);
            }
            if draft.new
                && draft.text("description").trim().is_empty()
                // Stored: one form in every language, with the point.
                && let Some(reads) = draft.cable.preview(false, draft.name())
            {
                // A cable called by its series already names it.
                let series = draft.text("type_designation").trim();
                let said = if reads.starts_with(&format!("{series} \u{b7}")) {
                    reads
                } else {
                    format!("{series} {reads}")
                };
                p.description.set_neutral(said.trim());
            }
        }
        // A plug (an accessory with a bus interface) is no device drawn by its port: it has no template. A part with
        // pins of its own is drawn by them (its box, its pieces, its levels), never by its port.
        let first_port = p.sections.bus.as_ref().and_then(|b| b.ports.first());
        if p.function_template.is_empty()
            && draft.pins.is_empty()
            && p.kind != ew_schema::PartKind::Accessory
            && let Some(def) = first_port.and_then(|port| port_fndef(&port.bus))
        {
            p.function_template = vec![TemplateFn {
                fndef: fndef_ref(&def),
                main: true,
                cps: Vec::new(),
                symbol: None,
                extra: Default::default(),
            }];
        }
        self.apply_pins(draft, &mut p)?;
        self.apply_pieces(draft, &mut p)?;
        check_position_range(&p)?;
        Ok(p)
    }

    /// Whether part `number` of manufacturer `maker` is among `parts` (part number and name compared without regard to
    /// case). A maker the project does not hold is read in its library.
    pub(crate) fn same_part<'a>(
        &self,
        parts: impl IntoIterator<Item = &'a Part>,
        number: &str,
        maker: &str,
    ) -> bool {
        let q = self.query();
        let in_library = |r: &LibRef| {
            let makers = self
                .libraries()
                .documents(r.library.as_uuid(), Kind::Manufacturer);
            makers.iter().any(|d| match d {
                LibDocument::Manufacturer(c) => c.item_id == r.item && maker_named(c, maker),
                _ => false,
            })
        };
        parts.into_iter().any(|p| {
            p.part_number.as_str().eq_ignore_ascii_case(number)
                && (ew_derive::manufacturer_name(&q, &p.manufacturer).eq_ignore_ascii_case(maker)
                    || in_library(&p.manufacturer))
        })
    }

    /// Saves a new part (see the module documentation): into My parts and the command that embeds it, or the
    /// `parts.import` of a project-local part when the draft keeps it to the project or the window has no user
    /// library folder.
    ///
    /// # Errors
    ///
    /// [`PartDraftError::Field`] for the first field that does not parse; on `part_number` (`error-part-exists`) when
    /// the project or My parts holds a part of that number and manufacturer; on `part` when My parts cannot be written.
    pub fn new_part_command(&mut self, draft: &PartSheet) -> Result<NewPart, PartDraftError> {
        let part = self.new_part_item(draft)?;
        let maker = draft.text("manufacturer").trim().to_owned();
        let number = part.part_number.as_str().to_owned();
        let exists = || {
            PartDraftError::Field(message(
                "part_number",
                key!("error-part-exists"),
                &[&number, &maker],
            ))
        };
        {
            let q = self.query();
            let project = q.project().id.as_uuid();
            let held: Vec<Part> = q.parts().iter().map(|(_, c)| c.item.clone()).collect();
            let key_taken = q
                .parts()
                .iter()
                .any(|(_, c)| c.library_id.as_uuid() == project && c.item.meta.key == part.meta.key);
            if key_taken || self.same_part(&held, &number, &maker) {
                return Err(exists());
            }
        }
        let ids = self.ids();
        let library = draft
            .to_library
            .then(|| crate::eplan::user_parts_library(self.libraries_mut(), &ids).ok())
            .flatten();
        let item = draft.copy;
        let Some(lib) = library else {
            return self.project_part(part, &maker, item);
        };
        // The parts only in this project that it names go into My parts with it, in the one write.
        let mut kept = crate::parts::Kept::default();
        let (name, part) = self.my_part(part, lib, draft, &mut kept)?;
        kept.written.push(LibDocument::Part(part));
        kept.items.push(item);
        let copies = self.write_kept(lib, &kept)?;
        let command = match kept.moves.split_first() {
            None => AnyCommand::of(&EmbedLibraryCopies { copies }),
            Some((first, also)) => AnyCommand::of(&crate::parts::keep_command(*first, also, copies)),
        }
        .map_err(|_| PartDraftError::Field(crate::part_editor::said("part", text!("error-part-internal"))))?;
        Ok(NewPart {
            command,
            library: Some(name),
            with: kept.with.into_iter().map(|(_, w)| w).collect(),
        })
    }

    /// Saves a new part into My parts alone, no project taking it (Parts without a project, doc 07 §5.8): the library
    /// it was added to, its ID and its name as a person reads it; the part's item there is the draft's `copy`.
    ///
    /// # Errors
    ///
    /// As [`Session::new_part_command`]; on `part` (`error-part-no-my-parts`) when My parts cannot be made here.
    pub fn new_part_in_my_parts(&mut self, draft: &PartSheet) -> Result<(Uuid, crate::Text), PartDraftError> {
        let part = self.new_part_item(draft)?;
        let ids = self.ids();
        let lib = crate::eplan::user_parts_library(self.libraries_mut(), &ids)
            .map_err(|_| PartDraftError::Field(message("part", key!("error-part-no-my-parts"), &[])))?;
        let mut kept = crate::parts::Kept::default();
        let (name, part) = self.my_part(part, lib, draft, &mut kept)?;
        kept.written.push(LibDocument::Part(part));
        kept.items.push(draft.copy);
        self.write_kept(lib, &kept)?;
        Ok((lib, name))
    }

    /// The new part `part` of `draft` as an item of My parts `lib`, its maker made there where it has none (into
    /// `kept`'s documents) and the parts only in this project that it names kept with it ([`Session::keep_named`]),
    /// with the library's name as a person reads it; nothing is written. Refused on `part_number` (`error-part-exists`)
    /// where My parts holds another part of that number and maker.
    fn my_part(
        &self,
        part: Part,
        lib: Uuid,
        draft: &PartSheet,
        kept: &mut crate::parts::Kept,
    ) -> Result<(crate::Text, LibCopy<Part>), PartDraftError> {
        let maker = draft.text("manufacturer").trim().to_owned();
        let number = part.part_number.as_str().to_owned();
        let item = draft.copy;
        let docs = self.libraries().documents(lib, Kind::Part);
        let mine: Vec<Part> = docs
            .iter()
            .filter_map(|d| match d {
                // Itself, where a Save is tried again whose step the project does not have.
                LibDocument::Part(c) if c.item_id.as_uuid() == item => None,
                LibDocument::Part(c) => Some(c.item.clone()),
                _ => None,
            })
            .collect();
        if self.same_part(&mine, &number, &maker) {
            return Err(PartDraftError::Field(message(
                "part_number",
                key!("error-part-exists"),
                &[&number, &maker],
            )));
        }
        let bad = |e: serde_json::Error| PartDraftError::Field(said("part", crate::serde_error_text(&e)));
        let mut value = serde_json::to_value(&part).map_err(bad)?;
        self.keep_named(&mut value, lib, kept)?;
        let mut part: Part = serde_json::from_value(value).map_err(bad)?;
        part.manufacturer = self.my_maker(lib, &maker, &part.meta, &mut kept.written)?;
        let copy = finish(
            LibCopy {
                id: v5::lib_copy_id(lib, item),
                v: 1,
                library_id: Id::from_uuid(lib),
                item_id: Id::from_uuid(item),
                version: draft.version.clone(),
                sha256: Sha256([0; 32]),
                item: part,
            },
            LibDocument::Part,
        );
        let name = self
            .library_words(lib)
            .unwrap_or_else(|| crate::Text::bare(String::new()));
        Ok((name, copy))
    }

    /// The manufacturer named `maker` in library `lib`: its record there or among `written`, else a new one made with
    /// the part whose facts are `with` ([`new_maker`]), added to `written`.
    pub(crate) fn my_maker(
        &self,
        lib: Uuid,
        maker: &str,
        with: &ItemMeta,
        written: &mut Vec<LibDocument>,
    ) -> Result<LibRef, PartDraftError> {
        if let Some(r) = (self.libraries().documents(lib, Kind::Manufacturer).iter())
            .chain(written.iter())
            .find_map(|d| match d {
                LibDocument::Manufacturer(c) if maker_named(c, maker) => {
                    Some(lib_ref(c.library_id.as_uuid(), c.item_id.as_uuid()))
                }
                _ => None,
            })
        {
            return Ok(r);
        }
        let copy = new_maker(lib, maker, with)?;
        let r = lib_ref(lib, copy.item_id.as_uuid());
        written.push(LibDocument::Manufacturer(copy));
        Ok(r)
    }

    /// The part number of part `item` when My parts, the person's own writable library, is `library` and holds it:
    /// what [`Session::remove_own_part`] can take out; `None` for any other.
    pub fn own_part_number(&self, library: Uuid, item: Uuid) -> Option<String> {
        self.own_part(library, item)
            .map(|c| c.item.part_number.as_str().to_owned())
    }

    /// Part `item` as My parts holds it, when My parts is `library`; `None` for any other library.
    pub(crate) fn own_part(&self, library: Uuid, item: Uuid) -> Option<LibCopy<Part>> {
        let registry = self.libraries();
        registry
            .libraries()
            .iter()
            .any(|l| l.id == library && l.key == crate::eplan::USER_PARTS_KEY && l.writable)
            .then(|| {
                registry
                    .documents(library, Kind::Part)
                    .into_iter()
                    .find_map(|d| match d {
                        LibDocument::Part(c) if c.item_id.as_uuid() == item => Some(c),
                        _ => None,
                    })
            })
            .flatten()
    }

    /// Takes part `item` out of My parts, the person's own library `library` (`parts.remove`, doc 07
    /// §2.5): the next projects no longer offer it. A project that holds a copy of it keeps the copy, and its devices
    /// keep their part: each project embeds the parts it uses, so no project loses a part this way. The devices of
    /// this project that use its copy are named in the answer.
    ///
    /// # Errors
    ///
    /// [`PartDraftError::Refused`] (`reason-part-not-own`) when `library` is not My parts or holds no such part;
    /// [`PartDraftError::Field`] on `part` when My parts cannot be written (nothing is taken out then).
    pub fn remove_own_part(&mut self, library: Uuid, item: Uuid) -> Result<RemovedPart, PartDraftError> {
        let mine = self
            .libraries()
            .libraries()
            .into_iter()
            .find(|l| l.id == library && l.key == crate::eplan::USER_PARTS_KEY && l.writable);
        let (Some(mine), Some(number)) = (mine, self.own_part_number(library, item)) else {
            return Err(PartDraftError::Refused(key!("reason-part-not-own")));
        };
        self.libraries_mut()
            .remove(library, Kind::Part, &[item])
            .map_err(|e| {
                PartDraftError::Field(message(
                    "part",
                    key!("error-part-library"),
                    &[&mine.display_name(), &e.to_string()],
                ))
            })?;
        let q = self.query();
        let held: Id<Part> = v5::lib_copy_id(library, item);
        let mut devices: Vec<String> = (q.parts().get(held))
            .map(|c| crate::library_ops::where_used(&q, &LibDocument::Part((**c).clone())).0)
            .unwrap_or_default()
            .into_iter()
            .map(|id| ew_derive::short_tag(&q, id))
            .collect();
        devices.sort();
        Ok(RemovedPart { number, devices })
    }

    /// A new part's draft with everything the draft `held` of a part has (a held copy's, or a library part's that the
    /// project does not hold, [`Session::library_part_draft`]) but who it is and where it comes from: Make my own and
    /// New part like this; Save makes it a part of his own. Of the other part's facts (`meta`) it keeps where the data
    /// came from and the licence; its key is its own number's and its status a new part's. The numbers that order an
    /// article are the other's: neither the draft nor a variant of it has one, so a list prints his number for both.
    ///
    /// # Errors
    ///
    /// As [`Session::new_part_draft`].
    pub fn new_part_draft_copying(&self, held: &PartSheet) -> Result<PartSheet, PartDraftError> {
        let new = self.new_part_draft()?;
        // The held item keeps what the forms do not show (pins, template, other sections), where its data came from and
        // its licence; it has a new item ID and key, and the status of a new part of one's own. Nothing else of its
        // facts is carried: a fork's source, its confidence and its date are the other part's.
        let mut original = held.original.clone();
        original.meta = ItemMeta {
            licence: held.original.meta.licence.clone(),
            sources: held.original.meta.sources.clone(),
            ..Default::default()
        };
        // What it took from a file is the other part's too: all of the new one is its person's.
        original.as_read = None;
        let mut sheet = PartSheet {
            // Who it is and where it comes from are a new part's: a new item and version, from no library, used by no
            // device yet (so no device draws its pins), saved to My parts.
            copy: new.copy,
            version: new.version,
            library: new.library,
            source: new.source,
            new: new.new,
            own: new.own,
            users: new.users,
            drawn_faces: new.drawn_faces,
            to_library: new.to_library,
            original,
            // Everything else as the other part's sheet holds it: what a member left out here would be lost.
            ..held.clone()
        };
        for field in ["order_number", "gtin"] {
            let _ = self.set_draft_field(&mut sheet, field, "");
        }
        let variants = sheet.table("variants").map_or(0, |t| t.rows.len());
        for row in 0..variants {
            for column in ["part_number", "order_number", "gtin"] {
                let _ = self.set_draft_field(&mut sheet, &format!("variants[{row}].{column}"), "");
            }
        }
        Ok(sheet)
    }

    fn project_part(&self, mut part: Part, maker: &str, item: Uuid) -> Result<NewPart, PartDraftError> {
        let q = self.query();
        let project = q.project().id.as_uuid();
        let mut copies = Vec::new();
        let held = q.manufacturers().iter().find_map(|(_, c)| {
            let r = lib_ref(c.library_id.as_uuid(), c.item_id.as_uuid());
            ew_derive::manufacturer_name(&q, &r)
                .eq_ignore_ascii_case(maker)
                .then_some(r)
        });
        part.manufacturer = match held {
            Some(r) => r,
            None => {
                let copy = new_maker(project, maker, &part.meta)?;
                let r = lib_ref(project, copy.item_id.as_uuid());
                copies.push(
                    serde_json::to_value(LibDocument::Manufacturer(copy))
                        .expect("a manufacturer has a JSON form"),
                );
                r
            }
        };
        let copy = finish(
            LibCopy {
                id: v5::lib_copy_id(project, item),
                v: 1,
                library_id: Id::from_uuid(project),
                item_id: Id::from_uuid(item),
                version: "0.1.0".to_owned(),
                sha256: Sha256([0; 32]),
                item: part,
            },
            LibDocument::Part,
        );
        copies.insert(
            0,
            serde_json::to_value(LibDocument::Part(copy)).expect("a part has a JSON form"),
        );
        let command = AnyCommand::of(&ImportParts { copies }).map_err(|_| {
            PartDraftError::Field(crate::part_editor::said("part", text!("error-part-internal")))
        })?;
        Ok(NewPart {
            command,
            library: None,
            with: Vec::new(),
        })
    }
}

/// A reference to item `item` of library `library`.
fn lib_ref(library: Uuid, item: Uuid) -> LibRef {
    LibRef {
        library: Id::from_uuid(library),
        item: Id::from_uuid(item),
        version_req: "^0.1".to_owned(),
        extra: Default::default(),
    }
}

/// Whether manufacturer copy `c` is named `name` (its key or a name, without regard to case).
fn maker_named(c: &LibCopy<Manufacturer>, name: &str) -> bool {
    c.item.key.as_str().eq_ignore_ascii_case(name)
        || c.item
            .name
            .languages()
            .any(|l| c.item.name.get(l).is_some_and(|n| n.eq_ignore_ascii_case(name)))
        || c.item
            .name
            .as_neutral()
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
}

/// A new manufacturer record `name` in library `library`: item `v5(library, "manufacturer:<name>")`. It is made
/// together with a new part whose facts are `with`, and takes that part's licence and sources: the maker's name comes
/// from the same place as the part.
fn new_maker(library: Uuid, name: &str, with: &ItemMeta) -> Result<LibCopy<Manufacturer>, PartDraftError> {
    let key = Ident::from_input(name).map_err(|e| {
        PartDraftError::Field(crate::part_editor::said(
            "manufacturer",
            crate::ident_error_text(&e),
        ))
    })?;
    let item = v5::manufacturer_item_id(library, name);
    Ok(finish(
        LibCopy {
            id: v5::lib_copy_id(library, item),
            v: 1,
            library_id: Id::from_uuid(library),
            item_id: Id::from_uuid(item),
            version: "0.1.0".to_owned(),
            sha256: Sha256([0; 32]),
            item: Manufacturer {
                meta: ItemMeta {
                    licence: with.licence.clone(),
                    sources: with.sources.clone(),
                    ..Default::default()
                },
                key,
                name: ew_mltext::MlText::neutral(name),
                aliases: Vec::new(),
                brands: Vec::new(),
                extra: Default::default(),
            },
        },
        LibDocument::Manufacturer,
    ))
}

/// A copy with its hash (EW-CORE-014); `doc` makes the library document the hash is taken of.
pub(crate) fn finish<T: Clone>(mut copy: LibCopy<T>, doc: fn(LibCopy<T>) -> LibDocument) -> LibCopy<T> {
    copy.sha256 = Sha256(library_copy_hash(&doc(copy.clone())).unwrap_or([0; 32]));
    copy
}
