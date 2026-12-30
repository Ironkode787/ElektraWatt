// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The library item kind `part` (doc 07 §2.5): a catalogue part, its variants and accessories, its connection points
//! and contacts, its mechanical data, its alternatives, its configured components and its template.

use super::*;

/// A catalogue part (doc 07 §2.5), library item kind `part`; embedded as a [`LibCopy`]`<`[`Part`]`>`.
///
/// The typed members follow doc 07 §2.5's order: a copy's `sha256` is taken over the item's
/// compact JSON in declaration order, so the order is fixed once, before the first format release, including the
/// places of the members that are not typed yet. The MVP data levels L0 to L3 are typed: identity, technical
/// data, CP pattern, function template, mechanical data, the cable-core, PLC and carrier
/// sections, accessories, alternatives, the configured product, variants, macro links and documents.
/// Classification (after `category`), 3D model, 3D CPs and drilling (after `mech`), commercial and logistics
/// arrive with their work packages and are kept in `extra` (or in `sections.extra`) until then.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Part {
    /// Provenance.
    #[serde(default, skip_serializing_if = "ItemMeta::is_empty")]
    pub meta: ItemMeta,
    /// Part kind; default device.
    #[serde(default, skip_serializing_if = "is_default")]
    pub kind: PartKind,
    /// The manufacturer record.
    pub manufacturer: LibRef,
    /// Part number, verbatim.
    #[schemars(with = "IdentS")]
    pub part_number: Ident,
    /// Type designation ("PT 2.5-TWIN").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub type_designation: Option<Ident>,
    /// Order number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub order_number: Option<Ident>,
    /// GTIN.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub gtin: Option<Ident>,
    /// A noun phrase, never ratings (D-35).
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub description: MlText,
    /// Function category for compatibility filters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<CategoryKeyS>")]
    pub category: Option<CategoryKey>,
    /// Technical data, keyed by `key`.
    #[serde(default, skip_serializing_if = "KeyedList::is_empty")]
    pub tech_data: KeyedList<TechValue>,
    /// Free properties, keyed by `key`.
    #[serde(default, skip_serializing_if = "KeyedList::is_empty")]
    pub free_props: KeyedList<FreeProp>,
    /// Order unit; default piece.
    #[serde(default, skip_serializing_if = "is_default")]
    pub unit: OrderUnit,
    /// CP pattern, keyed by `idx` (FR-PRT-008).
    #[serde(default, skip_serializing_if = "KeyedList::is_empty")]
    pub cp_pattern: KeyedList<CpData>,
    /// Function template (FR-PRT-007).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub function_template: Vec<TemplateFn>,
    /// Mechanical data, level L3 (FR-PRT-011, doc 12 §2.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mech: Option<MechData>,
    /// Domain sections.
    #[serde(default, skip_serializing_if = "PartSections::is_empty")]
    pub sections: PartSections,
    /// What the part brings with it (FR-PRT-005, FR-REP-051, doc 07 §2.5 "Accessories"): an end plate per strip, the
    /// end brackets per rail group, a duct's cover per metre.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accessories: Vec<PartAccessory>,
    /// Alternative parts (FR-PRT-004).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternatives: Vec<AlternativeRef>,
    /// The order code and components of a configured product (FR-PRT-006), beside [`PartKind::Configured`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub configured: Option<Configured>,
    /// The part as its maker also sells it under its own number (FR-PRT-003, doc 07 §2.5 "Variants"), keyed by
    /// `key`, the `PartRef.variant` a part use stores.
    #[serde(default, skip_serializing_if = "KeyedList::is_empty")]
    pub variants: KeyedList<PartVariant>,
    /// Macros per representation type (FR-PRT-027).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub macros: Vec<MacroLink>,
    /// The device box (doc 07 §2.5, "The device box"): how a device of the part is drawn as a box, its size and
    /// where each pin stands on it; absent: the box is drawn by two clicks, its pins half on top and half below. An
    /// optional member without cascade semantics (ADR-0011 amendment 6): an older build keeps it and lays the pins
    /// out its own way.
    #[serde(rename = "box", default, skip_serializing_if = "Option::is_none")]
    pub box_: Option<PartBox>,
    /// His own bus symbol (doc 10 §2.7): a symbol of his that draws every device of the part on a bus page in place of
    /// the one the program derives from the network ports; it comes with the part (its embed closure). Absent: the
    /// derived one. An optional member without cascade semantics (ADR-0011 amendment 8): an older build keeps it and
    /// draws the derived symbol, or the part's boxes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bus_symbol: Option<LibRef>,
    /// What strip accessory the part is (doc 07 §2.5, doc 08 §4): an end plate, a partition plate, a cover or a marker
    /// carrier, the kind Add accessory offers it for; absent: not said. It means something only on a part of kind
    /// [`PartKind::Accessory`]; on another kind it is not written, and a value read there is kept and ignored. An
    /// optional member without cascade semantics (ADR-0011 amendment 8): an older build keeps it unread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessory_kind: Option<crate::AccessoryKind>,
    /// What the part took from a maker's file, as it took it (doc 14 §5.2.3): a later reading corrects what still
    /// stands as taken and leaves out what a person took out. Absent: nothing (a part made in Parts). No value of the
    /// part: nothing prints or compares it. An optional member without cascade semantics (ADR-0011 amendment 8): an
    /// older build keeps it unread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_read: Option<AsRead>,
    /// Documents attached to the part (doc 07 §2.5, §3.6): datasheets, manuals, drawings and web addresses.
    /// Absent when empty so hashes of parts without documents stay unchanged. An optional member without cascade
    /// semantics (ADR-0011 amendment 10): an older build keeps it in `extra`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub documents: Vec<PartDocument>,
    /// Unknown members and plugin keys.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// Why `text` is no web address this program accepts (doc 07 §2.5, §3.6), `None` for one it accepts: `http://` or
/// `https://`, then an authority that names a host and no user or password, and nowhere white space, a control
/// character or a backslash (which the system that opens an address may read as a path or a share).
///
/// Checked when a part is written and again before an address is opened; not checked when reading a persisted
/// record, so a library holding another address still opens.
pub fn web_address_cause(text: &str) -> Option<ValueCause> {
    let Some(rest) = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"))
    else {
        return Some(ValueCause::WebAddress);
    };
    // The authority names the server, up to the path, the query or the fragment. An `@` in it sends a name and a
    // password along, or shows one site and opens another.
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return Some(ValueCause::WebAddressUser);
    }
    let bad = authority.is_empty()
        || authority.starts_with(':')
        || (rest.chars()).any(|c| c == '\\' || c.is_whitespace() || c.is_control());
    bad.then_some(ValueCause::WebAddress)
}

/// Whether `text` is a web address this program accepts ([`web_address_cause`]).
pub fn is_web_address(text: &str) -> bool {
    web_address_cause(text).is_none()
}

/// One document attached to a part ([`Part::documents`], doc 07 §2.5, §3.6): a title, a kind, and either a file
/// kept in the library (`assets/<sha256>.<ext>`) or a web address (exactly one of `file` and `url` must be
/// present).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, JsonSchema)]
pub struct PartDocument {
    /// Title shown to the user ("Datasheet", "Manual (German)").
    pub title: String,
    /// What sort of document it is; default `document`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub kind: DocumentKind,
    /// A PDF, PNG or JPEG kept in the library; exactly one of `file` and `url` must be present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<crate::AssetRef>,
    /// A web address starting with `http://` or `https://`; exactly one of `file` and `url` must be present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<WebAddressS>")]
    pub url: Option<String>,
    /// Unknown members.
    #[serde(flatten)]
    pub extra: Extra,
}

impl<'de> Deserialize<'de> for PartDocument {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let Value::Object(mut map) = buffer(deserializer)? else {
            return Err(raise(invalid("expected a part document object")));
        };
        let read = || -> Result<PartDocument, SchemaError> {
            let title: String = match map.remove("title") {
                Some(value) => de_member("title", &value)?,
                None => return Err(invalid("missing field `title`")),
            };
            let kind: DocumentKind = match map.remove("kind") {
                Some(value) => de_member("kind", &value)?,
                None => DocumentKind::default(),
            };
            let file: Option<crate::AssetRef> = match map.remove("file") {
                Some(value) => de_member("file", &value)?,
                None => None,
            };
            let url: Option<String> = match map.remove("url") {
                Some(value) => de_member("url", &value)?,
                None => None,
            };
            if file.is_some() == url.is_some() {
                return Err(caused(crate::Cause::Value(ValueCause::DocumentSource)));
            }
            let extra = de_extra(crate::track::ValueDe(&Value::Object(map))).map_err(|e| e.0)?;
            Ok(PartDocument {
                title,
                kind,
                file,
                url,
                extra,
            })
        };
        read().map_err(raise)
    }
}

/// What sort of document a [`PartDocument`] is (doc 07 §2.5).
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "DocumentKind")]
pub enum DocumentKind {
    /// Datasheet.
    Datasheet,
    /// Manual.
    Manual,
    /// Design guide.
    DesignGuide,
    /// Certificate.
    Certificate,
    /// Drawing.
    Drawing,
    /// Picture.
    Picture,
    /// Any other document (the default).
    #[default]
    Document,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// What a part took from the readings of a maker's file ([`Part::as_read`], doc 14 §5.2.3).
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct AsRead {
    /// The pieces it took.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<AsReadPiece>,
    /// The names of the pins it took outside the pieces.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(with = "Vec<IdentS>")]
    pub pins: Vec<Ident>,
    /// The document files it took from a maker's file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub documents: Vec<AsReadDocument>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// One document file a part took from a maker's file ([`AsRead::documents`], doc 14 §5.2.3).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct AsReadDocument {
    /// The file's name as the archive carried it.
    pub name: String,
    /// SHA-256 of the file's bytes as read.
    pub sha256: Sha256,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// One piece a part took from a file ([`AsRead::pieces`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct AsReadPiece {
    /// Its function definition.
    pub fndef: LibRef,
    /// The names of its pins, in the piece's order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(with = "Vec<IdentS>")]
    pub pins: Vec<Ident>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The part number of a placeholder part, which says that a part belongs to the device and that its type is not known
/// yet (FR-CHK-034, doc 07 §3.3).
pub const PLACEHOLDER_PART_NUMBER: &str = "TBD";

impl Part {
    /// The words a search finds the part by besides its number, type, maker and description: its key, its order
    /// number, its GTIN, the value of each property of its own, in every language it has (doc 07 §5.3), and its data: its
    /// technical values ("400 V"), its cores' and its clamps' cross-sections. The libraries' index, the search of the
    /// parts a project holds and Insert device all read them.
    pub fn search_keywords(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        out.extend(self.meta.key.as_ref().map(|k| k.as_str().to_owned()));
        out.extend(self.order_number.as_ref().map(|k| k.as_str().to_owned()));
        out.extend(self.gtin.as_ref().map(|k| k.as_str().to_owned()));
        for p in self.free_props.iter() {
            let words: Vec<&str> = p
                .value
                .languages()
                .filter_map(|l| p.value.get(l))
                .chain(p.value.as_neutral())
                .collect();
            out.push(words.join(" / "));
        }
        for value in self.tech_data.iter().map(|t| &t.value) {
            match value {
                crate::TechVal::Quantity(q) => out.push(format!("{} {}", q.value, q.unit.symbol())),
                crate::TechVal::Ident(word) => out.push(word.as_str().to_owned()),
                crate::TechVal::Unknown(_) => {}
            }
        }
        let cores = self.sections.cable_cores.iter().filter_map(|c| match &c.csa {
            Some(crate::Csa::Mm2(size)) => Some(*size),
            _ => None,
        });
        let sizes: std::collections::BTreeSet<Dec3> = cores
            .chain(self.cp_pattern.iter().filter_map(|c| c.csa_max))
            .collect();
        out.extend(sizes.into_iter().map(|size| format!("{size} mm\u{b2}")));
        out
    }

    /// Whether the part is a placeholder: its number is [`PLACEHOLDER_PART_NUMBER`].
    pub fn is_placeholder(&self) -> bool {
        self.part_number.as_str() == PLACEHOLDER_PART_NUMBER
    }

    /// The variant of key `key`, if the part holds it.
    pub fn variant(&self, key: &str) -> Option<&PartVariant> {
        self.variants.iter().find(|v| v.key.as_str() == key)
    }

    /// The part as its variant `key` is listed (doc 07 §2.5 "Variants"): the part number, order number, type
    /// designation, GTIN and description the variant gives, else the part's, and its technical values winning by key
    /// over the part's. A variant without a description of its own is described by the part's words with its name after
    /// them ("Feed-through terminal, Blue"), in each language of either. The part itself without a key or for a key it does not hold (EW-CORE-085 reports that).
    pub fn with_variant(&self, key: Option<&str>) -> Cow<'_, Part> {
        let Some(v) = key.and_then(|k| self.variant(k)) else {
            return Cow::Borrowed(self);
        };
        let mut p = self.clone();
        if let Some(n) = &v.part_number {
            p.part_number = n.clone();
        }
        if v.order_number.is_some() {
            p.order_number = v.order_number.clone();
        }
        if v.type_designation.is_some() {
            p.type_designation = v.type_designation.clone();
        }
        if v.gtin.is_some() {
            p.gtin = v.gtin.clone();
        }
        p.description = if v.description.is_empty() {
            described_with(&self.description, &v.name)
        } else {
            v.description.clone()
        };
        if !v.tech_data.is_empty() {
            let mut values: Vec<TechValue> = p
                .tech_data
                .iter()
                .filter(|t| v.tech_data.iter().all(|o| o.key != t.key))
                .cloned()
                .collect();
            values.extend(v.tech_data.iter().cloned());
            if let Ok(list) = KeyedList::from_vec(values) {
                p.tech_data = list;
            }
        }
        Cow::Owned(p)
    }
}

/// The text `words` with `name` after it, in each language of either; the one of them that is not empty.
fn described_with(words: &MlText, name: &MlText) -> MlText {
    if words.is_empty() || name.is_empty() {
        return if words.is_empty() { name } else { words }.clone();
    }
    let both = |lang| format!("{}, {}", words.text_in(lang), name.text_in(lang));
    if words.is_neutral() && name.is_neutral() {
        return MlText::neutral(&both(None));
    }
    let languages = words.languages().chain(name.languages());
    MlText::from_langs(languages.map(|l| (l.clone(), both(Some(l)))))
}

/// One accessory of a part (doc 07 §2.5 "Accessories"): the accessory part, how many in its order unit, and per what.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PartAccessory {
    /// The accessory part, a library reference (embedding the part embeds it).
    pub part: LibRef,
    /// How many, in the accessory's order unit.
    #[schemars(with = "Dec3S")]
    pub qty: Dec3,
    /// Per what the quantity counts.
    pub per: AccessoryPer,
    /// What the accessory is to a strip (End plate, End bracket …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<crate::AccessoryKind>,
    /// An accessory a person may take that the part does not need: no list counts it until he takes it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub optional: bool,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// Per what an accessory counts (doc 07 §2.5 "Accessories").
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "AccessoryPer")]
pub enum AccessoryPer {
    /// Per piece of the part a device uses, or per metre of a part sold by the metre.
    Unit,
    /// Once per terminal strip whose terminals use the part, after the last of them.
    Strip,
    /// The end brackets of a run of strips on one rail: k abutting strips take k + 1.
    RailGroup,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// One variant of a part (FR-PRT-003, doc 07 §2.5 "Variants"): what it changes of the part, each member absent where
/// it is the part's. It changes nothing of the pins, the template, the size, the sections or the accessories.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PartVariant {
    /// The key a part use stores (`BU`).
    #[schemars(with = "IdentS")]
    pub key: Ident,
    /// Its name in the reader's language ("Blue").
    #[schemars(with = "MlTextS")]
    pub name: MlText,
    /// Its own part number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub part_number: Option<Ident>,
    /// Its own order number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub order_number: Option<Ident>,
    /// Its own type designation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub type_designation: Option<Ident>,
    /// Its own GTIN.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub gtin: Option<Ident>,
    /// Its own description; empty, it follows the part's ([`Part::with_variant`]).
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub description: MlText,
    /// Its own technical values (the colour among them, key `colour`), keyed by `key`.
    #[serde(default, skip_serializing_if = "KeyedList::is_empty")]
    pub tech_data: KeyedList<TechValue>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The device box of a part ([`Part::box_`]): the rectangle a device of the part is drawn as and the pins on its
/// edges. A placed box is a copy of it on the page's connection grid (`box.black`); the page's box is then the
/// person's to reshape, and a later change of the part asks before it redraws.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PartBox {
    /// The box's width.
    #[schemars(with = "NmS")]
    pub width: Nm,
    /// The box's height.
    #[schemars(with = "NmS")]
    pub height: Nm,
    /// The pins on the box's edges. A pin of the CP pattern that is not listed stands on the bottom edge, after the
    /// listed ones.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<PartBoxPin>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// One pin of a part's device box ([`PartBox::pins`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PartBoxPin {
    /// The pin: an index into `cp_pattern`.
    pub idx: u16,
    /// The edge the pin stands on, named by the direction its wire leaves in: `up` is the top edge, `down` the
    /// bottom, `left` and `right` the sides.
    pub side: Dir4,
    /// The pin's distance along its edge from the box's top-left corner: to the right on the top and bottom
    /// edges, down on the left and right ones.
    #[schemars(with = "NmS")]
    pub at: Nm,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// Part kinds (doc 07 §2.5).
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "PartKind")]
pub enum PartKind {
    /// A device (the default).
    #[default]
    Device,
    /// Terminal.
    Terminal,
    /// Cable.
    Cable,
    /// Wire.
    Wire,
    /// Ferrule.
    Ferrule,
    /// Marker.
    Marker,
    /// Duct.
    Duct,
    /// Rail.
    Rail,
    /// Busbar.
    Busbar,
    /// End bracket.
    EndBracket,
    /// Enclosure.
    Enclosure,
    /// Mounting plate.
    MountingPlate,
    /// Tube.
    Tube,
    /// Accessory.
    Accessory,
    /// Configured product.
    Configured,
    /// A cable gland (doc 12 §3.9).
    Gland,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// The kinds a workshop stock holds (doc 07 §2.5), in the order Parts' Workshop stock lists them: wires, ferrules and
/// lugs, markers, cable glands. Declared here once; `workshop.stock` refuses a part of another kind
/// ([`PartKind::in_stock`]), and Parts' Workshop stock view and the part chooser read the same list through
/// `ew_api::stock`.
pub const STOCK_KINDS: [PartKind; 4] = [
    PartKind::Wire,
    PartKind::Ferrule,
    PartKind::Marker,
    PartKind::Gland,
];

impl PartKind {
    /// Whether a part of the kind may stand in the workshop stock ([`STOCK_KINDS`]).
    pub fn in_stock(&self) -> bool {
        STOCK_KINDS.contains(self)
    }

    /// Whether a wire consumes the part (a wire, a ferrule, a marker): the consumables count it from the wires, and it
    /// is no accessory of another part (doc 07 §2.5).
    pub fn is_consumable(&self) -> bool {
        matches!(self, PartKind::Wire | PartKind::Ferrule | PartKind::Marker)
    }
}

/// Order unit of a part (FR-PRT-026).
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "OrderUnit")]
pub enum OrderUnit {
    /// Piece (the default).
    #[default]
    Piece,
    /// Metre, written `m` like the unit of a `Quantity` (doc 05 §3.2).
    #[serde(rename = "m")]
    Metre,
    /// Set.
    Set,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// A free property (EPLAN free properties, user fields).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct FreeProp {
    /// Key.
    #[schemars(with = "IdentS")]
    pub key: Ident,
    /// Value.
    #[schemars(with = "MlTextS")]
    pub value: MlText,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// One CP of a part's pattern (doc 07 §2.5, L1), with the clamp data of FR-PRT-008 (clamp type, cross-section
/// range, maximum conductors, twin-ferrule permission). The load current (1.0) is kept in `extra` until its
/// work package.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct CpData {
    /// Index.
    pub idx: u16,
    /// Designation.
    #[schemars(with = "IdentS")]
    pub designation: Ident,
    /// Potential role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub potential_role: Option<PotentialType>,
    /// What the pin gives (doc 08 §14.6): it is an output of a source. Absent: the part does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<PinOutput>,
    /// Terminal level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    /// Terminal side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<Side>,
    /// Terminal clamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clamp: Option<ClampKey>,
    /// The kind of clamp (FR-PRT-008).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clamp_type: Option<ClampType>,
    /// The smallest conductor cross-section the clamp takes, in mm².
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Dec3S>")]
    pub csa_min: Option<Dec3>,
    /// The largest conductor cross-section the clamp takes, in mm².
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Dec3S>")]
    pub csa_max: Option<Dec3>,
    /// The most conductors the clamp takes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_conductors: Option<u8>,
    /// The clamp takes a twin ferrule.
    #[serde(default, skip_serializing_if = "is_false")]
    pub twin_ferrule: bool,
    /// The edge of the part's footprint a wire leaves the pin at, in the part's frame (doc 12 §8.1); absent: where
    /// the drawing shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<PinFace>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// What an output pin of a source gives ([`CpData::output`], doc 08 §14.6).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PinOutput {
    /// The voltage in V; 0 at the return.
    #[schemars(with = "Dec3S")]
    pub voltage: Dec3,
    /// AC or DC; absent at a return, and where nobody said it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ac_dc: Option<AcDc>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The edge of a part's footprint a pin is wired at ([`CpData::face`], doc 12 §8.1).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "PinFace")]
pub enum PinFace {
    /// The top edge.
    Top,
    /// The bottom edge.
    Bottom,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// The kind of a CP's clamp (FR-PRT-008, doc 12 §2.5).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "ClampType")]
pub enum ClampType {
    /// Screw clamp.
    Screw,
    /// Spring clamp.
    Spring,
    /// Push-in clamp.
    PushIn,
    /// Insulation displacement.
    Idc,
    /// Ring-tongue stud.
    RingStud,
    /// Plug.
    Plug,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// Mechanical data of a part, level L3 (FR-PRT-011, doc 12 §2.5): lengths in nanometres, the mass in grams.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct MechData {
    /// Width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<NmS>")]
    pub width: Option<Nm>,
    /// Height.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<NmS>")]
    pub height: Option<Nm>,
    /// Depth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<NmS>")]
    pub depth: Option<Nm>,
    /// How the part mounts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mount_kind: Option<MountKind>,
    /// The vector from the rail pose to the part origin, `[x, y]` in nanometres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Vec2NmS>")]
    pub rail_offset: Option<Vec2Nm>,
    /// The clearance kept free around the part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clearance: Option<Clearance>,
    /// The 2D front outline: polylines in the part frame.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(with = "Vec<Vec<Pt2S>>")]
    pub front_2d: Vec<Vec<Pt2>>,
    /// The mass in grams.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mass: Option<u32>,
    /// The outline drawn when the part has no imported outline; absent: a rectangle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front_shape: Option<FrontShape>,
    /// The drilling pattern: each hole's centre in the part frame and its hole (doc 12 §2.5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<PartHole>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

impl MountKind {
    /// Whether it mounts the part in its own right (D8 case 5): every kind but Not mounted and on its parent, a kind of a
    /// newer format included.
    pub fn mounts(&self) -> bool {
        !matches!(self, MountKind::None | MountKind::OnParent)
    }
}

impl MechData {
    /// Whether the front is drawn round: the shape `round` on a front whose width is its height (doc 12 §2.5).
    pub fn front_is_round(&self) -> bool {
        self.front_shape == Some(FrontShape::Round) && self.width.is_some() && self.width == self.height
    }
}

/// The shape of a part's front (doc 12 §2.5).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "FrontShape")]
pub enum FrontShape {
    /// A rectangle of the part's width and height.
    Rectangle,
    /// A circle of the part's width.
    Round,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// One hole of a part's drilling pattern ([`MechData::holes`]): its centre in the part frame (`x` right, `y` up, from
/// the front's bottom-left corner).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PartHole {
    /// The centre's `x`.
    #[schemars(with = "NmS")]
    pub x: Nm,
    /// The centre's `y`.
    #[schemars(with = "NmS")]
    pub y: Nm,
    /// The hole.
    pub hole: crate::Hole,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// How a part mounts (doc 12 §2.5); also the profile of a rail section.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "MountKind")]
pub enum MountKind {
    /// Top-hat rail 35 × 7.5 mm.
    #[serde(rename = "ts35x7_5")]
    Ts35x7_5,
    /// Top-hat rail 35 × 15 mm.
    #[serde(rename = "ts35x15")]
    Ts35x15,
    /// G rail 32 mm.
    #[serde(rename = "ts32")]
    Ts32,
    /// Miniature top-hat rail 15 mm.
    #[serde(rename = "ts15")]
    Ts15,
    /// Screwed to the mounting surface.
    Screw,
    /// On a busbar adapter.
    BusbarAdapter,
    /// In a door cut-out.
    DoorCutout,
    /// On its parent device.
    OnParent,
    /// Not mounted.
    None,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// The clearance around a part (doc 12 §2.5), in nanometres; an absent side is zero.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct Clearance {
    /// Above the part.
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(with = "NmS")]
    pub top: Nm,
    /// Below the part.
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(with = "NmS")]
    pub bottom: Nm,
    /// Left of the part.
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(with = "NmS")]
    pub left: Nm,
    /// Right of the part.
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(with = "NmS")]
    pub right: Nm,
    /// In front of the part.
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(with = "NmS")]
    pub front: Nm,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// A part that may replace another (FR-PRT-004).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct AlternativeRef {
    /// The alternative part.
    pub part: LibRef,
    /// How it relates to this part.
    pub kind: AlternativeKind,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// How an alternative part relates to a part (FR-PRT-004).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "AlternativeKind")]
pub enum AlternativeKind {
    /// Equivalent in form, fit and function.
    Equivalent,
    /// The successor of this part.
    Successor,
    /// Approved as a replacement.
    Approved,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// A configured product (FR-PRT-006): its order code and its components.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Configured {
    /// The order code.
    #[schemars(with = "IdentS")]
    pub order_code: Ident,
    /// The components.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<ConfiguredComponent>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// One component of a configured product (doc 07 §2.5 `Component`).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ConfiguredComponent {
    /// The component part.
    pub part: LibRef,
    /// The quantity in the component part's order unit.
    #[schemars(with = "Dec3S")]
    pub qty: Dec3,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The macro of a part for one representation type (FR-PRT-027).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct MacroLink {
    /// The representation type.
    pub rep_type: RepType,
    /// The macro, written `macro`.
    #[serde(rename = "macro")]
    pub macro_ref: LibRef,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// One function of a part's template (FR-PRT-007).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct TemplateFn {
    /// The function definition.
    pub fndef: LibRef,
    /// The main function of the part.
    #[serde(default, skip_serializing_if = "is_false")]
    pub main: bool,
    /// Indices into `cp_pattern`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cps: Vec<u16>,
    /// The symbol that draws this function of this part (doc 07 §2.5); absent: any symbol of the function.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<LibRef>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}
