// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A kind's field catalogue (see the module documentation of `fields`): the walk of its record schema, the type
//! of each node, and the route a field is edited by, or why it is read-only.

#[allow(clippy::wildcard_imports)]
use super::*;
use crate::commands::{
    ApplyLayout, AttachChildren, BindChannel, Command as _, Connect, EditJunction, MarkSupplyIn, MoveReps,
    MoveTerminals, RenumberPages, ReorderPages, RouteConnection, SetAnchorPolicy, SetCheckSchemes,
    SetCompany, SetFields, SetProjectSettings, SetTypeface, TransformReps,
};

/// The kinds the catalogue covers: the implemented kinds that are not library documents, in kind-rank order.
pub fn catalogue_kinds() -> impl Iterator<Item = Kind> {
    Kind::ALL
        .into_iter()
        .filter(|k| k.status() == KindStatus::Implemented && !k.is_library())
}

/// The kind named `name` among [`catalogue_kinds`].
pub(crate) fn catalogue_kind(name: &str) -> Option<Kind> {
    catalogue_kinds().find(|k| k.name() == name)
}

/// The fields of `kind` for the commands of `registry`: one entry per node of the kind's field tree in tree
/// order; `None` for a reserved, library or unknown kind. The `HumanOnly` rule reads the registry's metadata, so
/// the catalogue of a registry in which `fields.set` is `HumanOnly` has no editable `fields.set` row (PG1).
pub fn field_catalogue_for(registry: &CommandRegistry, kind: &str) -> Option<Arc<[FieldSpec]>> {
    let k = catalogue_kind(kind)?;
    let schema = ew_schema::kind_schema(k)?;
    let exposure = |name: &str| registry.get(name).map(|e| e.meta().exposure);
    Some(walk_kind(k, &schema, &exposure).into())
}

/// [`field_catalogue_for`] over the built-in registry, computed once per kind per process.
pub fn field_catalogue(kind: &str) -> Option<Arc<[FieldSpec]>> {
    static TABLE: OnceLock<BTreeMap<&'static str, Arc<[FieldSpec]>>> = OnceLock::new();
    TABLE
        .get_or_init(|| {
            catalogue_kinds()
                .filter_map(|k| {
                    Some((
                        k.name(),
                        field_catalogue_for(CommandRegistry::builtin(), k.name())?,
                    ))
                })
                .collect()
        })
        .get(kind)
        .cloned()
}

/// The name a `$ref` points at (`#/$defs/Name` → `Name`).
fn ref_name(node: &Value) -> Option<&str> {
    node.get("$ref")?.as_str()?.rsplit('/').next()
}

/// The enums whose unit variants the grid leaves out so that the payload variants open as a group: a
/// function's `kind` (`normal` and `black_box` have no member, an interruption point's `ip` has its name, direction,
/// sort and star). Data, as the narrowing table: the other enums of that shape (a PLC slot, a channel address, a
/// junction style) keep their JSON editor, their value shown in words.
const UNIT_VARIANT_GROUPS: &[&str] = &["FunctionKind"];

/// The variants of an externally tagged enum whose every variant carries an object payload (`{"graphic":
/// {…}}`): a group of the variants, each optional (one is present); `None` for any other `oneOf`. With
/// `units` (an enum of [`UNIT_VARIANT_GROUPS`]) its unit variants (a `const` word) are left out, so long as
/// one variant carries a payload.
fn tagged_variants(root: &Value, branches: &[Value], depth: usize, units: bool) -> Option<Vec<FieldNode>> {
    let unit = |b: &Value| units && b.get("const").is_some_and(Value::is_string);
    let variants: Option<Vec<FieldNode>> = branches
        .iter()
        .filter(|b| !unit(b))
        .map(|b| {
            let props = b.get("properties").and_then(Value::as_object)?;
            let (tag, payload) = props.iter().next().filter(|_| props.len() == 1)?;
            let payload_type = node_type(root, payload, depth + 1);
            matches!(payload_type, FieldType::Group(_)).then(|| FieldNode {
                name: tag.clone(),
                ty: FieldType::Optional(Box::new(payload_type)),
            })
        })
        .collect();
    variants.filter(|v| !v.is_empty())
}

/// The branches of the `oneOf` that `node` is, through a `$ref`.
fn branches_of<'a>(root: &'a Value, node: &'a Value, depth: usize) -> Option<&'a [Value]> {
    if depth > MAX_DEPTH {
        return None;
    }
    let node = ref_name(node)
        .and_then(|n| root.get("$defs").and_then(|d| d.get(n)))
        .unwrap_or(node);
    node.get("oneOf").and_then(Value::as_array).map(Vec::as_slice)
}

/// The forms of a `oneOf` of words and one-member objects (`"dot"`, `{"bevel": {…}}`); `None` for any other branch.
fn forms(root: &Value, branches: &[Value], depth: usize) -> Option<Vec<Form>> {
    branches
        .iter()
        .map(|b| match b.get("const").and_then(Value::as_str) {
            Some(word) => Some(Form {
                name: word.to_owned(),
                payload: None,
            }),
            None => {
                let props = b.get("properties").and_then(Value::as_object)?;
                let (tag, payload) = props.iter().next().filter(|_| props.len() == 1)?;
                Some(Form {
                    name: tag.clone(),
                    payload: Some(node_type(root, payload, depth + 1)),
                })
            }
        })
        .collect()
}

/// Whether `node` (through a `$ref`) is such a tagged enum.
fn is_tagged_enum(root: &Value, node: &Value, depth: usize) -> bool {
    branches_of(root, node, depth).is_some_and(|b| tagged_variants(root, b, depth, false).is_some())
}

/// Whether `node` holds nothing but what a person reads (a description, a title, a default).
fn says_nothing(node: &Value) -> bool {
    node.as_object().is_some_and(|m| {
        m.keys().all(|k| {
            matches!(
                k.as_str(),
                "description" | "title" | "default" | "examples" | "$comment"
            )
        })
    })
}

/// The schema type of `node`.
fn node_type(root: &Value, node: &Value, depth: usize) -> FieldType {
    if depth > MAX_DEPTH {
        return FieldType::Json;
    }
    if let Some(name) = ref_name(node) {
        return match name {
            "MlText" => FieldType::MlText,
            "Ident" => FieldType::Ident,
            "Dec3" => FieldType::Dec3,
            "Quantity" => FieldType::Quantity,
            "Csa" => FieldType::Csa,
            "ColourSpec" => FieldType::Colour,
            "Nm" => FieldType::Nm,
            "Pt2" | "SurfacePt2" | "Vec2Nm" => FieldType::Point,
            "Date" => FieldType::Date,
            "PartRef" => FieldType::Link { kind: "part".into() },
            "Slot" => FieldType::Slot,
            "Uuid" => FieldType::Uuid,
            "Endpoint" => FieldType::Endpoint,
            other => match root.get("$defs").and_then(|d| d.get(other)) {
                Some(def) if UNIT_VARIANT_GROUPS.contains(&other) => def
                    .get("oneOf")
                    .and_then(Value::as_array)
                    .and_then(|b| tagged_variants(root, b, depth + 1, true))
                    .map_or_else(|| node_type(root, def, depth + 1), FieldType::Group),
                Some(def) => node_type(root, def, depth + 1),
                None => FieldType::Json,
            },
        };
    }
    if let Some(branches) = node.get("anyOf").and_then(Value::as_array)
        && branches.len() == 2
    {
        let is_null = |b: &Value| b.get("type").and_then(Value::as_str) == Some("null");
        match (is_null(&branches[0]), is_null(&branches[1])) {
            (false, true) => {
                return FieldType::Optional(Box::new(node_type(root, &branches[0], depth)));
            }
            (true, false) => {
                return FieldType::Optional(Box::new(node_type(root, &branches[1], depth)));
            }
            _ => {}
        }
    }
    // Two types or more, told apart by the JSON type of the value (a technical value).
    if let Some(branches) = node.get("anyOf").and_then(Value::as_array) {
        let is_null = |b: &Value| b.get("type").and_then(Value::as_str) == Some("null");
        let types: Vec<FieldType> = branches
            .iter()
            .filter(|b| !is_null(b))
            .map(|b| node_type(root, b, depth + 1))
            .collect();
        if types.len() >= 2 {
            let either = FieldType::Either(types);
            return if branches.iter().any(is_null) {
                FieldType::Optional(Box::new(either))
            } else {
                either
            };
        }
    }
    if let Some(branches) = node.get("oneOf").and_then(Value::as_array) {
        if let Some(variants) = tagged_variants(root, branches, depth, false) {
            return FieldType::Group(variants);
        }
        let options: Option<Vec<String>> = branches
            .iter()
            .map(|b| b.get("const").and_then(Value::as_str).map(str::to_owned))
            .collect();
        return match options {
            Some(options) if !options.is_empty() => FieldType::Enum { options },
            _ => forms(root, branches, depth).map_or(FieldType::Json, FieldType::Variant),
        };
    }
    match node.get("type") {
        Some(Value::Array(types)) => {
            let non_null: Vec<&Value> = types.iter().filter(|t| t.as_str() != Some("null")).collect();
            if types.len() == 2 && non_null.len() == 1 {
                let mut inner = node.clone();
                if let Value::Object(m) = &mut inner {
                    m.insert("type".into(), non_null[0].clone());
                }
                return FieldType::Optional(Box::new(node_type(root, &inner, depth)));
            }
            FieldType::Json
        }
        Some(Value::String(t)) => match t.as_str() {
            "boolean" => FieldType::Bool,
            "integer" => FieldType::Int {
                min: node.get("minimum").and_then(Value::as_i64),
                max: node.get("maximum").and_then(Value::as_i64),
            },
            "string" => match node.get("enum").and_then(Value::as_array) {
                Some(words) => FieldType::Enum {
                    options: words
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect(),
                },
                None if node.get("const").is_none() => FieldType::Text,
                None => FieldType::Json,
            },
            "array" => match (
                node.get("prefixItems").and_then(Value::as_array),
                node.get("items"),
            ) {
                (Some(items), _) => {
                    FieldType::Tuple(items.iter().map(|i| node_type(root, i, depth + 1)).collect())
                }
                // A list of tagged-enum values (a black box's inner graphics) is a list of one variant type: its
                // items are not rows.
                (None, Some(items)) if is_tagged_enum(root, items, depth) => branches_of(root, items, depth)
                    .and_then(|b| forms(root, b, depth))
                    .map_or(FieldType::Json, |f| {
                        FieldType::List(Box::new(FieldType::Variant(f)))
                    }),
                (None, Some(items)) if items.is_object() => {
                    FieldType::List(Box::new(node_type(root, items, depth)))
                }
                _ => FieldType::Json,
            },
            "object" => match node.get("properties").and_then(Value::as_object) {
                Some(props) if !props.is_empty() => FieldType::Group(
                    props
                        .iter()
                        .filter(|(name, _)| name.as_str() != "$k")
                        .map(|(name, v)| FieldNode {
                            name: name.clone(),
                            ty: node_type(root, v, depth + 1),
                        })
                        .collect(),
                ),
                // Members under free keys: each of the type the schema gives, else any.
                _ => FieldType::Map(Box::new(match node.get("additionalProperties") {
                    Some(values) if values.is_object() => node_type(root, values, depth + 1),
                    _ => FieldType::Any,
                })),
            },
            _ => FieldType::Json,
        },
        // A word the schema names alone (`{"const": "deleted"}`) is a closed list of that one word.
        None if node.get("const").is_some_and(Value::is_string) => FieldType::Enum {
            options: node
                .get("const")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .into_iter()
                .collect(),
        },
        // A schema that says nothing of the value (`true`, `{}`, a description or a title alone): any JSON value. A
        // node that says something the walker does not read (`properties`, `items`, `not`) is a shape it does not know.
        None if node.as_bool() == Some(true) || says_nothing(node) => FieldType::Any,
        _ => FieldType::Json,
    }
}

/// The project settings members that are rows even when absent, in byte order of their names.
pub(crate) const FIXED_SETTINGS: [&str; 5] = [
    "checks",
    "colour_profile",
    "numbering",
    "size_profile",
    "xref_format",
];

/// The project settings members the program writes into `ProjectSettings.extra` (the drawing settings, the frame
/// defaults), which are rows when the project holds them: the schema does not list them, so the catalogue does, and
/// they are fields with their words like any other.
pub(crate) const WRITTEN_SETTINGS: [&str; 2] = ["drawing", "frames"];

/// The outgoing identifiers of FR-UI-044 rule 2 (§6.1.3), with a potential's name and a structure node's code.
const IDENTIFIERS: &[(&str, &str)] = &[
    ("device", "tag.letter"),
    ("device", "tag.counter"),
    ("device", "tag.frozen"),
    ("device", "tag.scheme"),
    ("device", "terminal.designation"),
    ("device", "terminal.seq"),
    ("connection", "number"),
    ("device", "plc_module.start"),
    ("device", "plc_module.slot"),
    // Names that must be unique are identifiers.
    ("potential_def", "name"),
    ("structure_node", "code"),
];

/// Why a row is narrowed, by its text: one function per reason, so that the table names it.
type Why = fn() -> crate::Text;

/// Why a revision's author and checker are narrowed.
const SIGN_OFF: Why = || text!("narrowed-sign-off");

/// Why a page item's kind is narrowed.
const KIND: Why = || text!("narrowed-item-kind");

/// Why a wire marker's wires are narrowed.
const GROUP: Why = || text!("narrowed-marker-wires");

/// Why a surface view is narrowed: a panel page has one view, set by its own command.
const VIEW: Why = || text!("narrowed-panel-view");

/// Why a page item or a structure box does not move across pages.
const PAGE: Why = || text!("narrowed-own-page");

/// The narrowing table: paths the grid shows read-only for a reason of their own and settable paths. `below` matches the path and its members and list items; without it only the path itself
/// matches (its settable members keep their `fields.set` route).
const NARROWED: &[(&str, &str, bool, Why)] = &[
    ("revision", "author", true, SIGN_OFF),
    ("revision", "checker", true, SIGN_OFF),
    ("page_item", "kind", false, KIND),
    ("page_item", "kind.graphic", false, KIND),
    ("page_item", "kind.free_text", false, KIND),
    ("page_item", "kind.wire_marker", false, KIND),
    // An image's asset and rectangle are fixed in place: it moves with `rep.move`.
    ("page_item", "kind.image", true, KIND),
    // The view's surface, datum and label mode go through `page.surface_view.set`.
    ("page_item", "kind.surface_view", true, VIEW),
    ("page_item", "kind.wire_marker.connections", true, GROUP),
    ("page_item", "kind.wire_marker.fields", true, GROUP),
    ("page_item", "page", false, PAGE),
    ("structure_box", "page", false, PAGE),
];

/// Where a person does what another command owns, by its text: one function per place, so that the table names it.
type Place = Option<fn() -> crate::Text>;

/// The canvas.
const CANVAS: Place = Some(|| text!("where-edited-canvas"));

/// Junction sequence…, on a junction.
const JUNCTION: Place = Some(|| text!("where-edited-junction"));

/// Renumber pages…, in the Page menu.
const RENUMBER: Place = Some(|| text!("where-edited-renumber-pages"));

/// Show crossings as hops, in the Draw menu.
const CROSSINGS: Place = Some(|| text!("where-edited-crossings"));

/// The rack of a station, where its cards and valves are moved.
const RACK: Place = Some(|| text!("where-edited-rack"));

/// A channel's row dragged onto its pin on the canvas.
const BIND: Place = Some(|| text!("where-edited-bind-channel"));

/// The anchor policy, which only the script command sets.
const ANCHOR: Place = Some(|| text!("where-edited-anchor-policy"));

/// The company standard's wizard.
const WIZARD: Place = Some(|| text!("where-edited-company-standard"));

/// The members other commands own: kind, path (`*`: every member), command, where a person does it.
const OTHER_COMMANDS: &[(&str, &str, &str, Place)] = &[
    (
        "project",
        "settings.checks",
        SetCheckSchemes::NAME,
        Some(|| text!("where-edited-check-level")),
    ),
    ("project", "[ew.company]", SetCompany::NAME, WIZARD),
    ("project", "settings.frames", SetProjectSettings::NAME, WIZARD),
    // The font file comes in with its command, which checks it (doc 09 §4.8).
    (
        "project",
        "settings.typeface",
        SetTypeface::NAME,
        Some(|| text!("where-edited-text-styles")),
    ),
    ("project", "languages", SetProjectSettings::NAME, WIZARD),
    ("project", "settings.formatting", SetProjectSettings::NAME, WIZARD),
    ("project", "settings.drawing", SetProjectSettings::NAME, CROSSINGS),
    ("representation", "pos", MoveReps::NAME, CANVAS),
    ("representation", "orient", TransformReps::NAME, CANVAS),
    ("representation", "page", MoveReps::NAME, CANVAS),
    ("connection", "a", Connect::NAME, CANVAS),
    ("connection", "b", Connect::NAME, CANVAS),
    ("connection", "route", RouteConnection::NAME, CANVAS),
    // The program's mark on a route: Route sets it, the route editor clears it (docs/design/06a-drafting.md §2.4).
    (
        "connection",
        "computed",
        ApplyLayout::NAME,
        Some(|| text!("where-edited-route")),
    ),
    ("junction", "style", EditJunction::NAME, JUNCTION),
    ("junction", "wiring", EditJunction::NAME, JUNCTION),
    ("junction", "sequence", EditJunction::NAME, JUNCTION),
    ("junction", "*", EditJunction::NAME, CANVAS),
    ("page", "folio", RenumberPages::NAME, RENUMBER),
    ("device", "parent", AttachChildren::NAME, RACK),
    // A channel is bound by dragging its row onto a pin (the PLC panel), which runs `plc.bind_channel`.
    ("channel", "binding", BindChannel::NAME, BIND),
    ("device", "position", AttachChildren::NAME, RACK),
    // No window sets an anchor policy yet: the reason says so, in words, and names the script command.
    ("representation", "anchor", SetAnchorPolicy::NAME, ANCHOR),
    // An external connection point's target is chosen when it is placed (the IP tool's external field); a placed
    // point is marked as where the supply comes in by `ip.supply_in`.
    (
        "function",
        "kind.ip.external",
        MarkSupplyIn::NAME,
        Some(|| text!("where-edited-supply-in")),
    ),
];

/// A form made elsewhere: kind, field path, form, place.
type FormPlace = (&'static str, &'static str, &'static str, fn() -> crate::Text);

/// The forms of a tagged value that no grid makes, because a number or a reference they hold has no neutral value, each
/// with the place in the window that makes it.
const FORM_PLACES: &[FormPlace] = &[
    ("connection", "kind", "core", || text!("where-edited-cable-cores")),
    ("connection", "kind", "bridge", || text!("where-edited-bridge")),
];

/// The place in the window that makes the form `form` of the field `path` of `kind`, where the grid does not.
pub fn form_place(kind: &str, path: &str, form: &str) -> Option<crate::Text> {
    FORM_PLACES
        .iter()
        .find(|(k, p, f, _)| *k == kind && *p == path && *f == form)
        .map(|(_, _, _, place)| place())
}

/// Whether the field `path` of `kind` (or the member of one) has a typed reader of its own for the forms of its value (a
/// scale's `1:5`, a cable's length, a wire number, a PLC address, a bus address): it reads a form's word and what follows.
pub fn typed_reader(kind: &str, path: &str) -> bool {
    typed_reader_of(kind, path, true)
}

/// [`typed_reader`] for the field and what lies below it (`below`) or for a field that is typed itself.
fn typed_reader_of(kind: &str, path: &str, below: bool) -> bool {
    // Each field with whether its own text is read (a heading over typed members is not).
    const FIELDS: &[(&str, &str, bool)] = &[
        ("page", "scale", true),
        ("device", "cable.length", true),
        ("device", "plc_module.slot", true),
        ("device", "plc_module.start", false),
        ("connection", "number", true),
        ("function", "bus_port.address", true),
        ("channel", "address", true),
        // A frozen tag and a channel's target are groups or references typed by their own readers; a page's grid is typed in
        // millimetres.
        ("device", "tag.frozen", true),
        ("channel", "target", true),
        ("page", "grid", true),
        // A page's section is typed as a choice's words: the front matter, or a section ("4 – Control").
        ("page", "folio.section", true),
        ("device", "terminal.strip", true),
        // An actuator's duty: each member typed in its unit ("400 N"), the first one typed making the group.
        ("device", "duty", false),
    ];
    FIELDS
        .iter()
        .any(|(k, p, own)| *k == kind && if below { under(path, p) } else { *own && path == *p })
}

/// The members of `project.settings.set` that have a dialog of their own in place of an editor (doc 16 §9.2).
pub const STANDARD_EDITORS: &[&str] = &["size_profile", "colour_profile", "numbering"];

/// Whether the row of the field `path` of `kind`, of type `ty` and `route`, offers Edit: a person can edit it and an
/// editor of words exists for it, a typed reader of its own or a dialog. The one decision the row's actions, its menu and
/// the editor's opening all follow.
pub fn edit_offered(kind: &str, path: &str, ty: &FieldType, route: &EditRoute) -> bool {
    if !route.is_editable() {
        return false;
    }
    let dialog =
        matches!(route, EditRoute::SettingsMember { member } if STANDARD_EDITORS.contains(&member.as_str()));
    dialog || ty.has_editor() || typed_reader_of(kind, &settable_form(path), false)
}

/// Whether the optional group of fields at `path` of `kind` (of type `ty`), while it is not there, is made by setting one
/// of its members: its members then stand as empty rows under its heading, and clearing its last member takes it away
/// again. It is when it has one member, when every member has a value with nothing chosen, when a typed reader of its own
/// reads it, and for the project's supply and the workshop's Rail fixing and Duct fixing (doc 12 §10.3). A device's aspect
/// and a group in one, and a group of the project's settings, is made where its aspect or its settings are, and is there
/// with nothing set (a strip with its defaults, a fail-safe module without its F-parameters); [`absent_place`] names that
/// place.
pub(crate) fn made_by_a_member(kind: &str, path: &str, ty: &FieldType) -> bool {
    let FieldType::Group(members) = ty.inner() else {
        return false;
    };
    let flat = settable_form(path);
    let listed = kind == "project"
        && (under(&flat, "supply")
            || matches!(
                flat.as_str(),
                "settings.workshop.rail_fixing" | "settings.workshop.duct_fixing"
            ));
    let elsewhere = (kind == "device" && ew_commands::commands::ASPECTS.iter().any(|a| under(&flat, a)))
        || (kind == "project" && flat.starts_with("settings."));
    listed
        || typed_reader(kind, &flat)
        || (!elsewhere && (members.len() == 1 || ty.inner().default_value().is_some()))
}

/// The script command `fields.set`, where no setting of the window sets a field yet.
const SCRIPT_FIELDS: Place = Some(|| text!("where-edited-set-property"));

/// The script command `project.settings.set`, where no setting of the window sets a setting yet.
const SCRIPT_SETTINGS: Place = Some(|| text!("where-edited-set-project-settings"));

/// The bus line's Plugs row, whose Edit opens its cable form.
const BUS_PLUGS: Place = Some(|| text!("where-edited-bus-plugs"));

/// A module row's Safety data… in the PLC navigator.
const SAFETY_DATA: Place = Some(|| text!("where-edited-safety-data"));

/// Import from PLC software…, in the PLC menu.
const PLC_IMPORT: Place = Some(|| text!("where-edited-plc-import"));

/// New station…, in the PLC menu.
const NEW_STATION: Place = Some(|| text!("where-edited-new-station"));

/// The groups that, while they are not there, no one member of them makes (a [`made_by_a_member`] that is false) and
/// that say no other kind of thing ([`another_kind_of_thing`]): kind, path, the place that makes them, which the group's
/// heading names.
const ABSENT_PLACES: &[(&str, &str, Place)] = &[
    ("connection", "kind.bus.plug_a", BUS_PLUGS),
    ("connection", "kind.bus.plug_b", BUS_PLUGS),
    ("device", "plc_module.safety", SAFETY_DATA),
    ("device", "plc_module.safety.range", SCRIPT_FIELDS),
    ("device", "plc_module.type_ident", PLC_IMPORT),
    ("report_block", "group", SCRIPT_FIELDS),
];

/// Whether the group at row path `path` of `kind`, while it is not there, says what the thing is not, and so has no row:
/// a device's aspect (a strip, a terminal, a cable, an assembly), a function's bus port and interruption point, a page
/// item's other variants (a free text is no graphic) and a graphic's other shapes.
pub(crate) fn another_kind_of_thing(kind: &str, path: &str) -> bool {
    match (kind, path) {
        ("device", _) => ew_commands::commands::ASPECTS.contains(&path),
        ("function", "bus_port" | "kind.ip") => true,
        ("page_item", _) => ["kind.", "kind.graphic.shape."]
            .iter()
            .any(|v| path.strip_prefix(v).is_some_and(|rest| !rest.contains('.'))),
        _ => false,
    }
}

/// The place that makes the group at `path` of `kind` while it is not there, where no one member of it makes it.
pub(crate) fn absent_place(kind: &str, path: &str) -> Option<crate::Text> {
    let flat = settable_form(path);
    ABSENT_PLACES
        .iter()
        .find(|(k, p, _)| *k == kind && *p == flat)
        .and_then(|(_, _, place)| place.map(|p| p()))
}

/// The settable fields that no row of the grid edits (a list of records, a reference, a value no words type): kind, path,
/// the command that sets them, and the place in the window that does, or the script command where none does yet. The
/// row is read-only and names the place; the rows of its members keep their own routes.
const ELSEWHERE: &[(&str, &str, &str, Place)] = &[
    (
        "project",
        "parties",
        SetFields::NAME,
        Some(|| text!("where-edited-title-block")),
    ),
    ("project", "user_props", SetFields::NAME, OWN_FIELDS),
    (
        "project",
        "settings.fluid",
        SetProjectSettings::NAME,
        SCRIPT_SETTINGS,
    ),
    (
        "project",
        "settings.text_styles",
        SetProjectSettings::NAME,
        Some(|| text!("where-edited-text-styles")),
    ),
    (
        "project",
        "settings.xref_format",
        SetProjectSettings::NAME,
        WIZARD,
    ),
    (
        "project",
        "settings.workshop.label_profile",
        SetProjectSettings::NAME,
        Some(|| text!("where-edited-label-file")),
    ),
    (
        "project",
        "supply.origin.source",
        MarkSupplyIn::NAME,
        Some(|| text!("where-edited-supply-in")),
    ),
    ("page", "user_props", SetFields::NAME, OWN_FIELDS),
    (
        "device",
        "tech_data",
        SetFields::NAME,
        Some(|| text!("where-edited-tech-data")),
    ),
    ("device", "accessory_choices", SetFields::NAME, SCRIPT_FIELDS),
    ("device", "assembly.configs", SetFields::NAME, SCRIPT_FIELDS),
    (
        "device",
        "plc_station.config_project",
        SetFields::NAME,
        NEW_STATION,
    ),
    (
        "device",
        "strip.accessories",
        SetFields::NAME,
        Some(|| text!("where-edited-strip-editor")),
    ),
    (
        "device",
        "strip.groups",
        SetFields::NAME,
        Some(|| text!("where-edited-strip-editor")),
    ),
    ("device", "terminal.levels", SetFields::NAME, SCRIPT_FIELDS),
    // A port's nets follow the bus lines drawn between the ports (normaliser 14b).
    ("function", "bus_port.logical_net", SetFields::NAME, CANVAS),
    ("function", "bus_port.physical_net", SetFields::NAME, CANVAS),
    (
        "function",
        "cp_overrides",
        SetFields::NAME,
        Some(|| text!("where-edited-cp-rows")),
    ),
    (
        "representation",
        "text_slots",
        SetFields::NAME,
        Some(|| text!("where-edited-text-slots")),
    ),
    ("channel", "safety.pair", SetFields::NAME, SCRIPT_FIELDS),
    ("structure_box", "external", SetFields::NAME, SCRIPT_FIELDS),
    ("structure_box", "outline", SetFields::NAME, CANVAS),
    (
        "page_item",
        "kind.graphic.shape.polyline.points",
        SetFields::NAME,
        CANVAS,
    ),
    (
        "page_item",
        "kind.graphic.shape.polygon.points",
        SetFields::NAME,
        CANVAS,
    ),
    (
        "report_block",
        "columns",
        SetFields::NAME,
        Some(|| text!("where-edited-list-columns")),
    ),
    (
        "report_block",
        "added_rows",
        SetFields::NAME,
        Some(|| text!("where-edited-own-rows")),
    ),
    ("report_block", "sort", SetFields::NAME, SCRIPT_FIELDS),
    ("report_block", "manual.include", SetFields::NAME, SCRIPT_FIELDS),
    ("report_block", "manual.exclude", SetFields::NAME, SCRIPT_FIELDS),
    ("revision", "page_notes", SetFields::NAME, SCRIPT_FIELDS),
    ("physical_net", "order_hint", SetFields::NAME, SCRIPT_FIELDS),
    ("structure_node", "aliases", SetFields::NAME, SCRIPT_FIELDS),
];

/// The fields of the project's own: their rows and New field of your own….
const OWN_FIELDS: Place = Some(|| text!("where-edited-own-fields"));

/// The reasons a settable field is read-only in the grid, or a form is not made by it, each naming what edits it instead
/// or where: the narrowing table's, the table of members other commands own and the table of forms made elsewhere.
pub fn place_reasons() -> Vec<crate::Text> {
    let forms = FORM_PLACES.iter().map(|(_, _, _, place)| place());
    let narrowed = NARROWED.iter().map(|(_, _, _, why)| why());
    let commands = OTHER_COMMANDS
        .iter()
        .chain(ELSEWHERE)
        .filter_map(|(_, _, _, place)| place.map(|p| p()));
    let absent = ABSENT_PLACES
        .iter()
        .filter_map(|(_, _, place)| place.map(|p| p()));
    forms.chain(narrowed).chain(commands).chain(absent).collect()
}

/// Whether `path` is `prefix` or lies below it.
fn under(path: &str, prefix: &str) -> bool {
    path == prefix
        || path
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('.') || rest.starts_with('['))
}

/// The segments of a catalogue path without its list items (`parts[].qty` → `parts.qty`).
fn settable_form(path: &str) -> String {
    path.replace("[]", "")
}

/// The edit route of the node at `path` of `kind`; `exposure` reads a command's exposure (`None`:
/// unregistered).
pub(crate) fn route_of(kind: &str, path: &str, exposure: &dyn Fn(&str) -> Option<Exposure>) -> EditRoute {
    // A route through `command`: no command when unregistered, read-only when `HumanOnly`, its confirmed step
    // `step` or, where the table names none, its own.
    let through = |command: &str, step: Place, route: EditRoute| match exposure(command) {
        None => EditRoute::ReadOnly(FieldReadOnly::NoCommand),
        Some(Exposure::Edit) => route,
        Some(Exposure::HumanOnly) => EditRoute::ReadOnly(FieldReadOnly::HumanOnly {
            command: command.to_owned(),
            step: step.map_or_else(|| text!("human-only-step"), |p| p()),
        }),
        Some(_) => EditRoute::ReadOnly(FieldReadOnly::NoCommand),
    };
    // 1. Identity.
    if path == "id" {
        return EditRoute::ReadOnly(FieldReadOnly::Identity);
    }
    // 2. The narrowing table.
    if let Some((_, _, _, why)) = NARROWED.iter().find(|(k, p, below, _)| {
        *k == kind
            && if *below {
                under(path, p)
            } else {
                settable_form(path) == *p
            }
    }) {
        return EditRoute::ReadOnly(FieldReadOnly::Narrowed { why: why() });
    }
    // A page's section is chosen by moving the page there (doc 03 §6): `page.reorder` to the end of the section chosen;
    // its number stays Renumber's.
    if (kind, path) == ("page", "folio.section") {
        return through(
            ReorderPages::NAME,
            None,
            EditRoute::Command {
                command: ReorderPages::NAME.to_owned(),
            },
        );
    }
    // A terminal's strip is changed as its number is: `terminal.move` to the strip chosen (doc 08 §6.11).
    if (kind, path) == ("device", "terminal.strip") {
        return through(
            MoveTerminals::NAME,
            None,
            EditRoute::Command {
                command: MoveTerminals::NAME.to_owned(),
            },
        );
    }
    // The project's edited date is the save's.
    if (kind, path) == ("project", "master.edited") {
        return EditRoute::ReadOnly(FieldReadOnly::OnSave);
    }
    // A settable field no row edits names the place that sets it (its members keep their routes).
    if let Some((_, _, command, place)) = ELSEWHERE.iter().find(|(k, p, _, _)| *k == kind && *p == path) {
        return through(
            command,
            *place,
            EditRoute::ReadOnly(FieldReadOnly::Command {
                command: (*command).to_owned(),
                action: place.map(|p| p()),
            }),
        );
    }
    let flat = settable_form(path);
    // 3. `fields.set` by the longest settable prefix.
    let settable = SETTABLE
        .iter()
        .find(|(k, _)| k.kind().name() == kind)
        .map_or(&[][..], |(_, paths)| *paths);
    let segments: Vec<&str> = flat.split('.').collect();
    for n in (1..=segments.len()).rev() {
        let prefix = segments[..n].join(".");
        if settable.contains(&prefix.as_str()) {
            return through(
                SetFields::NAME,
                None,
                EditRoute::FieldsSet {
                    kind: kind.to_owned(),
                    path: prefix,
                },
            );
        }
    }
    // 4. The members of `project.settings.set`.
    if kind == "project"
        && let Some(member) = path.strip_prefix("settings.")
        && SETTABLE_SETTINGS.iter().any(|s| s.name() == member)
    {
        return through(
            SetProjectSettings::NAME,
            None,
            EditRoute::SettingsMember {
                member: member.to_owned(),
            },
        );
    }
    // The members of the workshop settings set one by one, `workshop.<member>` of `project.settings.set` (doc 13 §2.3).
    if kind == "project"
        && let Some(member) = path.strip_prefix("settings.workshop.")
        && ew_commands::commands::SETTABLE_WORKSHOP.contains(&member)
    {
        return through(
            SetProjectSettings::NAME,
            None,
            EditRoute::SettingsMember {
                member: format!("{}{member}", ew_commands::commands::WORKSHOP_PREFIX),
            },
        );
    }
    // The members of the supply, `supply.<path>` of `project.settings.set` (ADR-0008 amendment 6).
    if kind == "project"
        && let Some(member) = path.strip_prefix("supply.")
        && ew_commands::commands::SETTABLE_SUPPLY.contains(&member)
    {
        return through(
            SetProjectSettings::NAME,
            None,
            EditRoute::SupplyMember {
                path: member.to_owned(),
            },
        );
    }
    // 5. The members other commands own.
    // The company's notice and name, through its one command (the property sheet's company rows).
    if kind == "project" && matches!(path, "[ew.company].notice" | "party.panel_builder.name") {
        return through(
            SetCompany::NAME,
            None,
            EditRoute::Command {
                command: SetCompany::NAME.to_owned(),
            },
        );
    }
    if let Some((_, _, command, place)) = OTHER_COMMANDS
        .iter()
        .find(|(k, p, _, _)| *k == kind && (*p == "*" || under(path, p)))
    {
        return through(
            command,
            *place,
            EditRoute::ReadOnly(FieldReadOnly::Command {
                command: (*command).to_owned(),
                action: place.map(|p| p()),
            }),
        );
    }
    // 6. Nothing.
    EditRoute::ReadOnly(FieldReadOnly::NoCommand)
}

/// A member name as a path segment: in brackets when it contains a dot (`[ew.company]`).
pub(crate) fn segment(name: &str) -> String {
    if name.contains('.') {
        format!("[{name}]")
    } else {
        name.to_owned()
    }
}

/// The fields of a library document kind (a part: the sheet's declared rows), each with its value type; no
/// command edits them, so every route is "no command".
pub(crate) fn library_fields(kind: Kind) -> Vec<FieldSpec> {
    ew_schema::kind_schema(kind)
        .map(|schema| walk_kind(kind, &schema, &|_| None))
        .unwrap_or_default()
}

/// The catalogue of one kind over its schema.
pub(super) fn walk_kind(
    kind: Kind,
    schema: &Value,
    exposure: &dyn Fn(&str) -> Option<Exposure>,
) -> Vec<FieldSpec> {
    let name = kind.name();
    let mut out = Vec::new();
    let Some(props) = schema.get("properties").and_then(Value::as_object) else {
        return out;
    };
    for (member, node) in props {
        // The record's own bookkeeping (`$k` its kind, `$v` its schema version) is no property, nor is a list the
        // program keeps for itself.
        if member.starts_with('$') || ew_schema::kept_by_program(kind, member) {
            continue;
        }
        let ty = node_type(schema, node, 1);
        let category = match Category::of_member(member, true) {
            // A medium's colour marks its lines on the page: it is no electrical value (a medium's Colour
            // stood under Electrical).
            Category::Electrical if name == "medium" => Category::Identity,
            c => c,
        };
        push_node(name, &segment(member), &ty, category, exposure, &mut out);
        if name == "project" && member == "settings" {
            // The rows that exist even when absent, after the listed members of `settings`.
            for fixed in FIXED_SETTINGS {
                let path = format!("settings.{fixed}");
                out.push(spec(name, &path, FieldType::Any, category, exposure));
            }
            for written in WRITTEN_SETTINGS {
                let path = format!("settings.{written}");
                out.push(spec(name, &path, FieldType::Any, category, exposure));
            }
        }
    }
    if name == "project" {
        // A member of `project.settings.set` is one JSON value, which the command replaces whole: a typed member
        // (`fluid`) is one row, not its fields. A member that is one value (`process_tag_scheme`, a text) keeps its type.
        for s in SETTABLE_SETTINGS {
            let path = format!("settings.{}", s.name());
            let inner = format!("{path}.");
            let structured = out.iter().any(|f| f.path.starts_with(&inner));
            out.retain(|f| !f.path.starts_with(&inner));
            if structured && let Some(f) = out.iter_mut().find(|f| f.path == path) {
                f.ty = FieldType::Any;
            }
        }
        // Notice (`[ew.company].notice`) lives under `ew.company` in `extra` and edits cleanly via `project.company.set`.
        out.push(spec(
            name,
            "[ew.company].notice",
            FieldType::MlText,
            Category::Texts,
            exposure,
        ));
        // The logo beside it: read-only, the company standard's wizard chooses it (the company member's route).
        out.push(spec(
            name,
            "[ew.company].logo",
            FieldType::Text,
            Category::Texts,
            exposure,
        ));
    }
    if name == "page" || name == "report_block" {
        // The form a page or a block prints on is one of the project's forms, chosen by its name (doc 09 §3.8).
        let form = FieldType::Link {
            kind: "form".to_owned(),
        };
        for f in out.iter_mut().filter(|f| f.path == "form") {
            f.ty = match f.ty {
                FieldType::Optional(_) => FieldType::Optional(Box::new(form.clone())),
                _ => form.clone(),
            };
        }
    }
    if name == "medium" {
        // What a tube carries is no wire's or bus's: the kinds a medium has (doc 11 §2.5).
        for f in out.iter_mut().filter(|f| f.path == "discipline") {
            f.ty = FieldType::Enum {
                options: ["pneumatic", "vacuum", "hydraulic"].map(str::to_owned).to_vec(),
            };
        }
        // Its default tube as a person chooses it, a tube part (`default_tube.part`).
        out.push(spec(
            name,
            TUBE_PART,
            FieldType::Optional(Box::new(FieldType::Link {
                kind: "part".to_owned(),
            })),
            Category::Part,
            exposure,
        ));
    }
    if name == "device" {
        // The part of the sensors mounted on an actuator (`fields.set` `sensor_part`), the Actuator table's cell; not a
        // row of Properties, where each sensor shows its own part (doc 11 §3.4).
        out.push(spec(
            name,
            SENSOR_PART,
            FieldType::Link {
                kind: "part".to_owned(),
            },
            Category::Part,
            exposure,
        ));
    }
    if name == "connection" {
        // A fluid line's line kind, `fields.set` path `line_kind` (`kind.fluid.line_kind`); the sheet
        // shows it on fluid lines only.
        out.push(spec(
            name,
            LINE_KIND,
            line_kind_type(),
            Category::Identity,
            exposure,
        ));
        // Its tube part override and manual length (`kind.fluid.tube.part`, `kind.fluid.length`), fluid lines only.
        out.push(spec(
            name,
            TUBE_PART,
            FieldType::Optional(Box::new(FieldType::Link {
                kind: "part".to_owned(),
            })),
            Category::Part,
            exposure,
        ));
        out.push(spec(
            name,
            TUBE_LENGTH,
            FieldType::Optional(Box::new(FieldType::Nm)),
            Category::Part,
            exposure,
        ));
        // The fittings at its ends (`kind.fluid.fitting_a`, `fitting_b`): the tube table's Fitting cells.
        for path in FITTING_PATHS {
            out.push(spec(
                name,
                path,
                FieldType::Optional(Box::new(FieldType::Link {
                    kind: "part".to_owned(),
                })),
                Category::Part,
                exposure,
            ));
        }
    }
    out
}

/// The `fields.set` path of a fluid line's line kind.
pub(crate) const LINE_KIND: &str = "line_kind";

/// The `fields.set` path of a fluid line's tube part override, and of a medium's default tube.
pub(crate) const TUBE_PART: &str = "tube_part";

/// The leaf member of a wire's or potential definition's wire part (`overrides.wire_part`, `props.wire_part`).
pub(crate) const WIRE_PART: &str = "wire_part";

/// The `fields.set` path of the part of an actuator's sensors.
pub(crate) const SENSOR_PART: &str = "sensor_part";

/// The `fields.set` path of a fluid line's manual length.
pub(crate) const TUBE_LENGTH: &str = "tube_length";

/// The rows a connection shows on fluid lines only.
pub(crate) const FLUID_LINE_PATHS: [&str; 3] = [LINE_KIND, TUBE_PART, TUBE_LENGTH];

/// The `fields.set` paths of the fittings at a fluid line's ends a and b: the tube table's Fitting cells, no row of
/// Properties.
pub(crate) const FITTING_PATHS: [&str; 2] = ["fitting_a", "fitting_b"];

/// The `fields.set` path of a tee's part (doc 11 §2.8 rule 21).
pub(crate) const TEE_FITTING: &str = "fitting";

/// The type of a fluid line's line kind: the five line kinds in schema order.
pub(crate) fn line_kind_type() -> FieldType {
    FieldType::Enum {
        options: ["working", "pilot", "exhaust", "drain", "flexible"]
            .map(str::to_owned)
            .to_vec(),
    }
}

/// One catalogue entry.
fn spec(
    kind: &str,
    path: &str,
    ty: FieldType,
    category: Category,
    exposure: &dyn Fn(&str) -> Option<Exposure>,
) -> FieldSpec {
    let flat = settable_form(path);
    FieldSpec {
        kind: kind.to_owned(),
        path: path.to_owned(),
        category,
        route: route_of(kind, path, exposure),
        identifier: IDENTIFIERS.iter().any(|(k, p)| *k == kind && *p == flat),
        ty,
    }
}

/// The node at `path` and its subtree, depth first.
fn push_node(
    kind: &str,
    path: &str,
    ty: &FieldType,
    category: Category,
    exposure: &dyn Fn(&str) -> Option<Exposure>,
    out: &mut Vec<FieldSpec>,
) {
    out.push(spec(kind, path, ty.clone(), category, exposure));
    match ty.inner() {
        FieldType::Group(children) => {
            for c in children {
                push_node(
                    kind,
                    &format!("{path}.{}", segment(&c.name)),
                    &c.ty,
                    category,
                    exposure,
                    out,
                );
            }
        }
        FieldType::List(item) => push_node(kind, &format!("{path}[]"), item, category, exposure, out),
        // The members of a form's payload are nodes too, so that each has its label.
        FieldType::Variant(forms) => {
            for (form, payload) in forms.iter().filter_map(|f| Some((f, f.payload.as_ref()?))) {
                let form_path = format!("{path}.{}", segment(&form.name));
                push_node(kind, &form_path, payload, category, exposure, out);
            }
        }
        _ => {}
    }
}
