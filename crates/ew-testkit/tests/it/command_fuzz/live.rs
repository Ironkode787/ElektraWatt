// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The live records of the current snapshot that the generator picks its targets from (read through
//! `session.query()`, once per generated step). A generator that needs a record kind the snapshot no longer
//! has returns `None` for its arm (the no-op rule of doc 18 §3.3: a step whose fixture row is gone is not
//! generated).

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::Q;
use ew_schema::{Endpoint, Function, FunctionKind};
use serde_json::{Value, json};

pub fn id_json<T: serde::Serialize>(id: T) -> Value {
    serde_json::to_value(id).expect("an ID serialises")
}

/// The text of a JSON ID (the ID of a record is a string).
pub fn id_text(v: &Value) -> String {
    v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string())
}

pub struct PageInfo {
    pub id: Value,
    /// The page type in its JSON form (`multi_line`, `fluid`, …).
    pub kind: String,
    pub section: Option<Value>,
    pub number: u32,
    pub label: Option<String>,
    /// The page grid, `(num, den)` in nm: `t * num` is on the grid for every integer `t`.
    pub grid: (u64, u64),
}

pub struct SectionInfo {
    pub id: Value,
    pub number: u16,
    pub range: (u32, u32),
}

pub struct NodeInfo {
    pub id: Value,
    /// The aspect in its JSON form (`location`, `function`, …).
    pub aspect: String,
    pub parent: Option<Value>,
    pub code: String,
}

pub struct SymInfo {
    pub id: Value,
    /// The representation type in its JSON form.
    pub rep_type: String,
    pub cps: Vec<u16>,
    /// The embedded copy of the symbol's function definition, when the project has it.
    pub fndef: Option<Value>,
}

pub struct FnDefInfo {
    pub id: Value,
}

/// A representation, for `rep.exchange_symbol`.
pub struct RepInfo {
    pub id: Value,
    /// The page type of its page in its JSON form.
    pub page_kind: String,
    /// The embedded-or-not copy ID of its first function's definition.
    pub fndef: Value,
    /// Whether its first function is an interruption point.
    pub ip: bool,
    /// The symbol copy that draws it.
    pub symbol: Value,
}

/// A D3-eligible representation for `rep.join_device`: its device has exactly one function (the
/// representation's, normal), no part and no other representation, and is no terminal or strip.
pub struct JoinInfo {
    pub rep: Value,
    pub device: Value,
    /// The devices that take its FnDef by the rule: `(device, removes a function)`. A slot of the FnDef removes the
    /// old function.
    pub targets: Vec<(Value, bool)>,
    /// The other devices (not the representation's own), which the rule refuses.
    pub refused: Vec<Value>,
}

/// A part copy with a function template, for the `from_part` target: per entry, the FnDef copy and whether it is a
/// black box, `None` when the project does not embed the entry's FnDef.
pub struct PartTemplate {
    pub part: Value,
    pub entries: Vec<Option<(Value, bool)>>,
    /// The number of entries flagged `main`: a device needs exactly one main function (EW-INV-002), so a template
    /// with none or several cannot be placed whole.
    pub mains: usize,
}

/// A function definition that a live `LibRef` names but the project does not embed.
pub struct UnembeddedRef {
    /// The `LibRef`'s library and item.
    pub library: Value,
    pub item: Value,
    /// The function-definition CPs that the symbols naming it draw (`SymbolCp.fn_cp`): a copy embedded for
    /// it should have them.
    pub fn_cps: BTreeSet<u16>,
}

/// A black-box representation whose outline is an axis-aligned rectangle (four vertices), for `box.reshape`.
pub struct BoxInfo {
    pub rep: Value,
    /// The numerator of its page's grid: a multiple of it added to a vertex keeps the vertex on the grid.
    pub grid_num: i64,
    /// The outline vertices, relative to the representation.
    pub outline: Vec<(i64, i64)>,
    /// The box CPs: function CP index, relative position, direction in its JSON form.
    pub cps: Vec<(u16, (i64, i64), String)>,
}

pub struct FuncInfo {
    pub id: Value,
    pub ip: bool,
}

pub struct StripInfo {
    pub id: Value,
    /// (terminal device, designation)
    pub terminals: Vec<(Value, String)>,
    pub seqs: BTreeSet<u32>,
    /// The terminals in mounting order: (seq, terminal device), sorted by seq, then ID.
    pub order: Vec<(u32, Value)>,
    /// The terminals of each bridge group of the strip.
    pub bridge_groups: Vec<Vec<Value>>,
}

impl StripInfo {
    /// Whether the mounting order `order` (terminal devices; a new terminal is any value not in a group) leaves a
    /// bridge group over terminals that are not consecutive (CI-06, which EW-TERM-004 prevents).
    pub fn splits_a_bridge_group(&self, order: &[Value]) -> bool {
        self.bridge_groups.iter().any(|g| {
            let at: Vec<usize> = order
                .iter()
                .enumerate()
                .filter(|(_, t)| g.contains(t))
                .map(|(i, _)| i)
                .collect();
            at.windows(2).any(|w| w[1] != w[0] + 1)
        })
    }
}

pub struct CableInfo {
    pub id: Value,
    pub cores: BTreeSet<String>,
}

pub struct TreeDev {
    pub id: Value,
    pub key: String,
    pub parent: Option<String>,
    pub position: Option<u32>,
    /// Its position is one of its parent's row of modules, which never meets the row of valve positions.
    pub module: bool,
}

pub struct ChannelInfo {
    pub id: Value,
    /// Signal CPs the channel may bind: a CP of a function on the module or one of its descendants.
    pub targets: Vec<(Value, u16)>,
    /// A CP of a function that is not on the module's subtree.
    pub outside: Option<(Value, u16)>,
}

pub struct RevInfo {
    pub id: Value,
    pub label: String,
    /// The state in its JSON form (`open`, `released`, `withdrawn`).
    pub state: String,
    pub author: Option<String>,
    pub checker: Option<String>,
    /// On a withdrawal record, the revision it withdraws.
    pub withdraws: Option<Value>,
}

pub struct IpInfo {
    pub function: Value,
    pub page: Value,
    pub grid: (u64, u64),
    pub name: String,
    /// Whether `ip.continue` of it leaves its name with at most one source point: it is no target, or no other
    /// point of its name is a source, or one of them is the flagged star source (a second source without a star
    /// source is EW-CORE-052, which prevents it).
    pub continues_cleanly: bool,
}

pub struct RouteInfo {
    pub connection: Value,
    /// Where the CPs at its two ends are drawn on the connection's page.
    pub a: (i64, i64),
    pub b: (i64, i64),
    pub grid_num: i64,
    /// Its page.
    pub page: Value,
}

pub struct AsmInfo {
    pub device: Value,
    /// The assembly device and its descendants.
    pub subtree: Vec<Value>,
    /// The devices its configs cover now.
    pub covers: BTreeSet<String>,
}

/// What the generator reads of the initial project, once per run: the settings the settings command can
/// restore, the form, symbol and function-definition copies that `library.embed` re-embeds with a new lineage
/// and the project ID.
pub struct Fixture {
    pub initial_settings: BTreeMap<String, Value>,
    /// (copy ID, the copy in its library-document JSON form with `$k`).
    pub form_json: Vec<(Value, Value)>,
    /// The symbol copies, likewise.
    pub symbol_json: Vec<(Value, Value)>,
    /// The function-definition copies, likewise.
    pub fndef_json: Vec<(Value, Value)>,
    /// The part copies, likewise (from the starter library in the sample, one project-local).
    pub part_json: Vec<(Value, Value)>,
    pub project_id: Value,
}

/// Every copy of a library table in its library-document JSON form with `$k`.
fn lib_json<T: serde::Serialize>(
    rows: impl Iterator<Item = (ew_ids::Id<T>, std::sync::Arc<ew_schema::LibCopy<T>>)>,
    kind: &str,
) -> Vec<(Value, Value)> {
    rows.filter_map(|(id, copy)| {
        let mut v = serde_json::to_value(&*copy).ok()?;
        v["$k"] = json!(kind);
        Some((id_json(id), v))
    })
    .collect()
}

impl Fixture {
    pub fn of(q: &Q) -> Fixture {
        let initial_settings = ["numbering", "colour_profile", "size_profile", "xref_format"]
            .iter()
            .filter_map(|m| {
                q.project()
                    .settings
                    .extra
                    .get(*m)
                    .map(|v| ((*m).to_owned(), v.clone()))
            })
            .collect();
        Fixture {
            initial_settings,
            form_json: lib_json(
                q.forms().iter().map(|(id, c)| (id, std::sync::Arc::clone(c))),
                "form",
            ),
            symbol_json: lib_json(
                q.symbols().iter().map(|(id, c)| (id, std::sync::Arc::clone(c))),
                "symbol",
            ),
            fndef_json: lib_json(
                q.fndefs().iter().map(|(id, c)| (id, std::sync::Arc::clone(c))),
                "fndef",
            ),
            part_json: lib_json(
                q.parts().iter().map(|(id, c)| (id, std::sync::Arc::clone(c))),
                "part",
            ),
            project_id: id_json(q.project().id),
        }
    }
}

/// The snapshot's live records.
pub struct Live {
    pub fixture: std::rc::Rc<Fixture>,
    pub reps: Vec<Value>,
    pub devices: Vec<Value>,
    /// Devices that are not terminals or strips (a tag, a function text, a state make sense).
    pub plain_devices: Vec<Value>,
    pub connections: Vec<Value>,
    pub junctions: Vec<Value>,
    /// (section ID, first folio number) of the sections that hold pages.
    pub sections: Vec<(Value, u32)>,
    pub pages: Vec<Value>,
    /// The strips with at least two terminals: (terminal ID, designation) per strip.
    pub strips: Vec<Vec<(Value, Value)>>,
    /// The functions drawn on each page that has at least two: function IDs.
    pub page_functions: Vec<(Value, Vec<Value>)>,
    pub page_info: Vec<PageInfo>,
    pub section_info: Vec<SectionInfo>,
    pub nodes: Vec<NodeInfo>,
    pub ext_refs: Vec<Value>,
    pub symbols: Vec<SymInfo>,
    /// (symbol, function definition) pairs of the interruption points drawn now.
    pub ip_syms: Vec<(Value, Value)>,
    /// The `ip_syms` pairs whose function-definition copy has exactly one CP that the symbol draws: what
    /// `connection.draw_to_ip` takes at the end of a wire.
    pub ip_end_syms: Vec<(Value, Value)>,
    /// (symbol, function definition) pairs of the black boxes drawn now.
    pub bb_syms: Vec<(Value, Value)>,
    /// The representations with a rectangular box, and the ones with no box.
    pub box_infos: Vec<BoxInfo>,
    pub plain_reps: Vec<Value>,
    pub fndefs: Vec<FnDefInfo>,
    /// Every representation whose first function exists.
    pub rep_infos: Vec<RepInfo>,
    /// The part copies with a non-empty function template.
    pub part_templates: Vec<PartTemplate>,
    /// Every `LibRef` of a symbol or a part's function template whose function definition the project does
    /// not embed (it names nothing), outside the project's own library, by `(library, item)` without repeats:
    /// what `library.embed` can embed to make the `LibRef` a link.
    pub unembedded_fndef_refs: Vec<UnembeddedRef>,
    pub forms: Vec<Value>,
    /// The form copies a page can take as its frame (kind `frame`, `cover` or `divider`), and the others.
    pub frame_forms: Vec<Value>,
    pub other_forms: Vec<Value>,
    /// Whether the project row has a panel-builder party (`project.company.set`).
    pub has_panel_builder: bool,
    pub parts: Vec<Value>,
    pub functions: Vec<FuncInfo>,
    pub strip_infos: Vec<StripInfo>,
    /// The function definition the terminals use.
    pub term_fndef: Option<Value>,
    pub cables: Vec<CableInfo>,
    pub tree: Vec<TreeDev>,
    /// (from, to, kind) of the device links.
    pub links: BTreeSet<(String, String, String)>,
    pub channels: Vec<ChannelInfo>,
    pub cfg_names: BTreeSet<String>,
    /// The names of the logical and of the physical bus nets.
    pub lnet_names: BTreeSet<String>,
    pub pnet_names: BTreeSet<String>,
    pub ip_infos: Vec<IpInfo>,
    pub routes: Vec<RouteInfo>,
    /// The wires between two connection points: the ID, and the ends as command parameters.
    pub wire_ends: Vec<(Value, [Value; 2])>,
    /// The members of `ProjectSettings.extra` the settings command edits, as stored now.
    pub settings: BTreeMap<String, Value>,
    pub has_supply: bool,
    pub assemblies: Vec<AsmInfo>,
    /// Station devices (a `plc_station` aspect) and module devices (a `plc_module` aspect).
    pub stations: Vec<Value>,
    pub modules: Vec<Value>,
    /// The `plc_config_project` IDs.
    pub cfgs: Vec<Value>,
    /// Every report block.
    pub blocks: Vec<Value>,
    /// Every conductor and potential definition.
    pub conductors: Vec<Value>,
    pub potential_defs: Vec<Value>,
    /// The location-aspect structure nodes.
    pub locations: Vec<Value>,
    pub revisions: Vec<RevInfo>,
    /// Whether a revision has a release record (the typed `release` member).
    pub any_release: bool,
    /// `(item, page)` of every page item of a typed variant, and of every structure box.
    pub page_items: Vec<(Value, Value)>,
    pub structure_boxes: Vec<(Value, Value)>,
    /// The connections drawn on each page that has one: `(page, connections)`.
    pub page_connections: Vec<(Value, Vec<Value>)>,
    /// `(waiver, rule, fingerprint)` of every waiver.
    pub waivers: Vec<(Value, String, String)>,
    /// The D3-eligible representations, and the representations of devices with several functions.
    pub joins: Vec<JoinInfo>,
    pub join_blocked: Vec<Value>,
    /// The embedded FnDef copies that are contacts (NO, NC, change-over).
    pub contact_fndefs: Vec<Value>,
    /// The fluid lines that are joints, and the tubes with one end that goes into the port at the other.
    pub joints: Vec<Value>,
    pub screwable: Vec<Value>,
    /// The representations Turn it round takes.
    pub turnable: Vec<Value>,
    /// The layout records.
    pub layout: LayoutLive,
    /// Every live record and library copy as `(kind name, ID)`: what the schema-driven default arm
    /// ([`super::schema_arm`]) draws its IDs from.
    pub all_ids: Vec<(&'static str, Value)>,
}

/// Every live record and library copy of the snapshot as `(kind name, ID)`, in kind order, then ID order.
fn all_ids(q: &Q) -> Vec<(&'static str, Value)> {
    use ew_schema::Kind;
    fn rows<T>(kind: Kind, ids: impl Iterator<Item = ew_ids::Id<T>>) -> Vec<(&'static str, Value)>
    where
        ew_ids::Id<T>: serde::Serialize,
    {
        ids.map(|id| (kind.name(), id_json(id))).collect()
    }
    let mut out = Vec::new();
    out.extend(rows(Kind::Project, std::iter::once(q.project().id)));
    out.extend(rows(Kind::StructureNode, q.structure_nodes().ids()));
    out.extend(rows(Kind::Section, q.sections().ids()));
    out.extend(rows(Kind::ExternalRef, q.external_refs().ids()));
    out.extend(rows(Kind::Page, q.pages().ids()));
    out.extend(rows(Kind::Device, q.devices().ids()));
    out.extend(rows(Kind::Function, q.functions().ids()));
    out.extend(rows(Kind::Representation, q.reps().ids()));
    out.extend(rows(Kind::Connection, q.connections().ids()));
    out.extend(rows(Kind::Junction, q.junctions().ids()));
    out.extend(rows(Kind::Conductor, q.conductors().ids()));
    out.extend(rows(Kind::PotentialDef, q.potential_defs().ids()));
    out.extend(rows(Kind::Bond, q.bonds().ids()));
    out.extend(rows(Kind::ReportBlock, q.report_blocks().ids()));
    out.extend(rows(Kind::DeviceLink, q.table::<ew_schema::DeviceLink>().ids()));
    out.extend(rows(Kind::LogicalNet, q.table::<ew_schema::LogicalNet>().ids()));
    out.extend(rows(Kind::PhysicalNet, q.table::<ew_schema::PhysicalNet>().ids()));
    out.extend(rows(
        Kind::PlcConfigProject,
        q.table::<ew_schema::PlcConfigProject>().ids(),
    ));
    out.extend(rows(Kind::Channel, q.table::<ew_schema::Channel>().ids()));
    out.extend(rows(Kind::Revision, q.table::<ew_schema::Revision>().ids()));
    out.extend(rows(Kind::Waiver, q.table::<ew_schema::Waiver>().ids()));
    out.extend(rows(Kind::PageItem, q.page_items().ids()));
    out.extend(rows(Kind::StructureBox, q.structure_boxes().ids()));
    out.extend(rows(Kind::LayoutSpace, q.table::<ew_schema::LayoutSpace>().ids()));
    out.extend(rows(Kind::Enclosure, q.table::<ew_schema::Enclosure>().ids()));
    out.extend(rows(
        Kind::MountingSurface,
        q.table::<ew_schema::MountingSurface>().ids(),
    ));
    out.extend(rows(Kind::Carrier, q.table::<ew_schema::Carrier>().ids()));
    out.extend(rows(Kind::Placement, q.table::<ew_schema::Placement>().ids()));
    out.extend(rows(
        Kind::CommittedRoute,
        q.table::<ew_schema::CommittedRoute>().ids(),
    ));
    out.extend(rows(Kind::Part, q.parts().ids()));
    out.extend(rows(Kind::Symbol, q.symbols().ids()));
    out.extend(rows(Kind::Fndef, q.fndefs().ids()));
    out.extend(rows(Kind::Form, q.forms().ids()));
    out
}

/// A rail of the layout: its ID and length in nanometres (an invalid path: length 0).
pub struct RailInfo {
    pub id: Value,
    pub length: i64,
}

/// A placement of the layout.
pub struct PlacementInfo {
    pub id: Value,
    pub device: Value,
    /// The rail it sits on (with its length), or `None` on a surface or another carrier.
    pub rail: Option<(Value, i64)>,
    /// The surface it sits on itself, or `None` on a carrier.
    pub surface: Option<Value>,
}

/// The layout records the `layout.*` arms pick from.
pub struct LayoutLive {
    /// The location nodes without a layout space, and with one.
    pub free_locations: Vec<Value>,
    pub spaces: Vec<Value>,
    /// The spaces without an enclosure.
    pub empty_spaces: Vec<Value>,
    pub enclosures: Vec<Value>,
    pub surfaces: Vec<Value>,
    pub rails: Vec<RailInfo>,
    pub ducts: Vec<Value>,
    /// Every carrier with its number of placements.
    pub carriers: Vec<(Value, usize)>,
    pub placements: Vec<PlacementInfo>,
    /// The devices with a part use whose copy carries an enclosure section.
    pub enclosure_devices: Vec<Value>,
    /// Every hole by hand or gland hole (`SurfaceFeature`).
    pub features: Vec<Value>,
    /// The gland holes, each a cable's.
    pub gland_holes: Vec<Value>,
    /// The number of surfaces of each enclosure, by its ID: a delete of the enclosure takes them all.
    pub surfaces_of: BTreeMap<String, isize>,
    /// The surfaces a gland goes through: the sides, the top and the bottom.
    pub walls: Vec<Value>,
    /// The cables whose gland waits to be placed in a cabinet, its part known.
    pub waiting_glands: Vec<Value>,
    /// The spaces, enclosures with any placement below them (a delete is refused).
    pub occupied: BTreeSet<String>,
}

impl LayoutLive {
    fn read(q: &Q) -> LayoutLive {
        use ew_schema::{
            Carrier, CarrierKind, CarrierRef, Enclosure, LayoutSpace, MountingSurface, Placement,
        };
        let spaces = q.table::<LayoutSpace>();
        let spaced: BTreeSet<String> = spaces.iter().map(|(_, s)| s.location.to_string()).collect();
        let enclosures = q.table::<Enclosure>();
        let surfaces = q.table::<MountingSurface>();
        let carriers = q.table::<Carrier>();
        let placements = q.table::<Placement>();
        let length = |c: &Carrier| match c.path.as_slice() {
            [a, b] if a.x == b.x || a.y == b.y => (b.x.0 - a.x.0).abs() + (b.y.0 - a.y.0).abs(),
            _ => 0,
        };
        let rails: Vec<RailInfo> = carriers
            .iter()
            .filter(|(_, c)| c.kind == CarrierKind::Rail)
            .map(|(id, c)| RailInfo {
                id: id_json(id),
                length: length(c),
            })
            .collect();
        let rail_length: BTreeMap<String, i64> = rails.iter().map(|r| (id_text(&r.id), r.length)).collect();
        // the space and enclosure of every carrier, for the occupied set
        let mut occupied = BTreeSet::new();
        for (_, p) in placements.iter() {
            let surface = match p.carrier {
                CarrierRef::Carrier(c) => carriers.get(c).map(|c| c.surface),
                CarrierRef::Surface(s) => Some(s),
                CarrierRef::Unknown(_) => None,
            };
            let enclosure = surface.and_then(|s| surfaces.get(s)).map(|s| s.enclosure);
            if let Some(e) = enclosure {
                occupied.insert(e.to_string());
                if let Some(encl) = enclosures.get(e) {
                    occupied.insert(encl.space.to_string());
                }
            }
        }
        let with_enclosure: BTreeSet<String> = enclosures.iter().map(|(_, e)| e.space.to_string()).collect();
        let encl_part = |d: &ew_schema::Device| {
            d.parts.iter().any(|u| {
                q.parts()
                    .get(u.part.copy)
                    .is_some_and(|c| c.item.sections.enclosure.is_some())
            })
        };
        LayoutLive {
            free_locations: q
                .structure_nodes()
                .iter()
                .filter(|(id, n)| {
                    n.aspect == ew_schema::Open::Known(ew_rds::Aspect::Location)
                        && !spaced.contains(&id.to_string())
                })
                .map(|(id, _)| id_json(id))
                .collect(),
            spaces: spaces.ids().map(id_json).collect(),
            empty_spaces: spaces
                .ids()
                .filter(|id| !with_enclosure.contains(&id.to_string()))
                .map(id_json)
                .collect(),
            enclosures: enclosures.ids().map(id_json).collect(),
            surfaces: surfaces.ids().map(id_json).collect(),
            ducts: carriers
                .iter()
                .filter(|(_, c)| c.kind == CarrierKind::Duct)
                .map(|(id, _)| id_json(id))
                .collect(),
            carriers: carriers
                .ids()
                .map(|id| (id_json(id), q.idx().placements_by_carrier(id).count()))
                .collect(),
            placements: placements
                .iter()
                .map(|(id, p)| PlacementInfo {
                    id: id_json(id),
                    device: id_json(p.device),
                    rail: match p.carrier {
                        CarrierRef::Carrier(c) => rail_length.get(&c.to_string()).map(|l| (id_json(c), *l)),
                        _ => None,
                    },
                    surface: match p.carrier {
                        CarrierRef::Surface(s) => Some(id_json(s)),
                        _ => None,
                    },
                })
                .collect(),
            rails,
            enclosure_devices: q
                .devices()
                .iter()
                .filter(|(_, d)| encl_part(d))
                .map(|(id, _)| id_json(id))
                .collect(),
            occupied,
            features: q
                .table::<ew_schema::SurfaceFeature>()
                .ids()
                .map(id_json)
                .collect(),
            gland_holes: q
                .table::<ew_schema::SurfaceFeature>()
                .iter()
                .filter(|(_, f)| f.cable.is_some())
                .map(|(id, _)| id_json(id))
                .collect(),
            surfaces_of: surfaces.iter().fold(BTreeMap::new(), |mut m, (_, s)| {
                *m.entry(s.enclosure.to_string()).or_insert(0) += 1;
                m
            }),
            walls: surfaces
                .iter()
                .filter(|(_, s)| {
                    matches!(
                        s.kind,
                        ew_schema::SurfaceKind::Left
                            | ew_schema::SurfaceKind::Right
                            | ew_schema::SurfaceKind::Top
                            | ew_schema::SurfaceKind::Bottom
                    )
                })
                .map(|(id, _)| id_json(id))
                .collect(),
            waiting_glands: spaces
                .ids()
                .flat_map(|s| {
                    q.get::<ew_derive::layout::CableGlands>(s)
                        .iter()
                        .filter(|g| g.placed.is_none() && g.part.is_ok())
                        .map(|g| id_json(g.cable))
                        .collect::<Vec<_>>()
                })
                .collect(),
        }
    }
}

/// `rep.join_device`'s sources and targets, by the command's own rules (doc 06 §3.3): a source without a part joins
/// a slot of its FnDef, else any device but a terminal, a strip or a cable as a new auxiliary function; a source with
/// a part that joins whole (its main symbol, or contacts only) becomes an added part of any such device, every
/// function with it. A source with a part whose symbol draws a spare function is left to the command's refusals.
fn join_infos(q: &Q) -> (Vec<JoinInfo>, Vec<Value>) {
    use ew_commands::commands::{JoinClass, JoinWay, takes_no_function};
    let idx = q.idx();
    let terminal_or_strip = |d: &ew_schema::Device| d.aspects.terminal.is_some() || d.aspects.strip.is_some();
    let fndef = |d: ew_ids::Id<ew_schema::FnDef>| q.fndefs().get(d).map(|c| c.item.clone());
    let mut joins = Vec::new();
    let mut blocked = Vec::new();
    for (rid, r) in q.reps().iter() {
        let [f] = r.functions.as_slice() else { continue };
        let Some(func) = q.functions().get(*f) else {
            continue;
        };
        let Some(source) = func.device else { continue };
        let Some(sd) = q.devices().get(source) else {
            continue;
        };
        if func.kind != FunctionKind::Normal || terminal_or_strip(sd) {
            continue;
        }
        let fns: Vec<_> = idx.functions_of_device(source).collect();
        let all: Vec<&ew_schema::Function> = fns
            .iter()
            .filter_map(|g| q.functions().get(*g).map(AsRef::as_ref))
            .collect();
        let way = JoinWay::of(sd, func, all, fndef);
        let linked = q
            .table::<ew_schema::DeviceLink>()
            .iter()
            .any(|(_, l)| l.from == source || l.to == source);
        if way == JoinWay::Whole {
            if linked {
                continue;
            }
            let targets = (q.devices().iter())
                .filter(|(did, d)| *did != source && !takes_no_function(d))
                .map(|(did, _)| (id_json(did), false))
                .collect();
            joins.push(JoinInfo {
                rep: id_json(rid),
                device: id_json(source),
                targets,
                refused: Vec::new(),
            });
            continue;
        }
        if fns.len() > 1 {
            blocked.push(id_json(rid));
            continue;
        }
        if !sd.parts.is_empty() || idx.reps_of_function(*f).count() != 1 {
            continue;
        }
        let takes_any =
            fndef(func.def).is_some_and(|d| matches!(JoinClass::of(&d), JoinClass::Contact | JoinClass::Own));
        let mut targets = Vec::new();
        let mut refused = Vec::new();
        for (did, d) in q.devices().iter() {
            if did == source {
                continue;
            }
            let slot = idx.functions_of_device(did).any(|s| {
                q.functions().get(s).is_some_and(|x| {
                    x.def == func.def
                        && x.kind == FunctionKind::Normal
                        && idx.reps_of_function(s).next().is_none()
                })
            });
            if slot || (takes_any && !takes_no_function(d)) {
                targets.push((id_json(did), slot));
            } else {
                refused.push(id_json(did));
            }
        }
        joins.push(JoinInfo {
            rep: id_json(rid),
            device: id_json(source),
            targets,
            refused,
        });
    }
    (joins, blocked)
}

/// Whether a form of this kind can be a page's frame (the frame defaults of `project.settings.set`).
fn is_frame_form(kind: &ew_schema::FormKind) -> bool {
    matches!(
        kind,
        ew_schema::FormKind::Frame | ew_schema::FormKind::Cover | ew_schema::FormKind::Divider
    )
}

fn grid_of(g: ew_units::Grid) -> (u64, u64) {
    (g.num(), g.den())
}

fn kind_text<T: serde::Serialize>(v: &T) -> String {
    match serde_json::to_value(v) {
        Ok(Value::String(s)) => s,
        Ok(other) => other.to_string(),
        Err(_) => String::new(),
    }
}

impl Live {
    pub fn read(q: &Q, fixture: &std::rc::Rc<Fixture>) -> Live {
        let reps: Vec<Value> = q.reps().ids().map(id_json).collect();
        let mut devices = Vec::new();
        let mut plain_devices = Vec::new();
        let mut strips: BTreeMap<String, Vec<(Value, Value)>> = BTreeMap::new();
        let mut strip_infos: Vec<StripInfo> = Vec::new();
        let mut cables = Vec::new();
        let mut tree = Vec::new();
        let (mut stations, mut modules) = (Vec::new(), Vec::new());
        let mut asm_devices = Vec::new();
        for (id, d) in q.devices().iter() {
            devices.push(id_json(id));
            tree.push(TreeDev {
                id: id_json(id),
                key: id.to_string(),
                parent: d.parent.map(|p| p.to_string()),
                position: d.position,
                module: ew_derive::in_module_row(d),
            });
            match &d.aspects.terminal {
                Some(t) => strips
                    .entry(id_json(t.strip).to_string())
                    .or_default()
                    .push((id_json(id), id_json(&t.designation))),
                None if d.aspects.strip.is_none() => plain_devices.push(id_json(id)),
                None => {}
            }
            if d.aspects.strip.is_some() {
                let mut terminals = Vec::new();
                let mut seqs = BTreeSet::new();
                let mut order = Vec::new();
                for t in q.idx().terminals_of_strip(id) {
                    if let Some(td) = q.devices().get(t).and_then(|x| x.aspects.terminal.clone()) {
                        seqs.insert(td.seq);
                        order.push((td.seq, t));
                        terminals.push((id_json(t), td.designation.as_str().to_owned()));
                    }
                }
                order.sort();
                let bridge_groups = q
                    .get::<ew_derive::StripBridges>(id)
                    .iter()
                    .map(|g| g.terminals.iter().map(|t| id_json(*t)).collect())
                    .collect();
                strip_infos.push(StripInfo {
                    bridge_groups,
                    id: id_json(id),
                    terminals,
                    seqs,
                    order: order.into_iter().map(|(seq, t)| (seq, id_json(t))).collect(),
                });
            }
            if d.aspects.cable.is_some() {
                let cores = q
                    .idx()
                    .conductors_of_cable(id)
                    .filter_map(|c| q.conductors().get(c).map(|c| c.core.as_str().to_owned()))
                    .collect();
                cables.push(CableInfo {
                    id: id_json(id),
                    cores,
                });
            }
            if d.aspects.plc_station.is_some() {
                stations.push(id_json(id));
            }
            if d.aspects.plc_module.is_some() {
                modules.push(id_json(id));
            }
            if d.aspects.assembly.is_some() {
                asm_devices.push(id);
            }
        }
        // Descendants per device.
        let mut children: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, t) in tree.iter().enumerate() {
            if let Some(p) = &t.parent {
                children.entry(p.clone()).or_default().push(i);
            }
        }
        let subtree_of = |root: usize| -> Vec<usize> {
            let mut out = vec![root];
            let mut at = 0;
            while at < out.len() && out.len() <= tree.len() {
                if let Some(cs) = children.get(&tree[out[at]].key) {
                    for c in cs {
                        if !out.contains(c) {
                            out.push(*c);
                        }
                    }
                }
                at += 1;
            }
            out
        };
        let index_of: BTreeMap<String, usize> =
            tree.iter().enumerate().map(|(i, t)| (t.key.clone(), i)).collect();
        let assemblies = asm_devices
            .iter()
            .filter_map(|id| {
                let i = *index_of.get(&id.to_string())?;
                let d = q.devices().get(*id)?;
                let asm = d.aspects.assembly.as_ref()?;
                Some(AsmInfo {
                    device: id_json(id),
                    subtree: subtree_of(i).into_iter().map(|j| tree[j].id.clone()).collect(),
                    covers: asm
                        .configs
                        .iter()
                        .flat_map(|c| c.covers.iter().map(ToString::to_string))
                        .collect(),
                })
            })
            .collect();

        let mut by_section: BTreeMap<String, u32> = BTreeMap::new();
        let mut pages = Vec::new();
        let mut page_info = Vec::new();
        for (id, p) in q.pages().iter() {
            pages.push(id_json(id));
            if let Some(s) = p.folio.section {
                let n = by_section.entry(id_json(s).to_string()).or_insert(p.folio.number);
                *n = (*n).min(p.folio.number);
            }
            page_info.push(PageInfo {
                id: id_json(id),
                kind: kind_text(&p.kind),
                section: p.folio.section.map(id_json),
                number: p.folio.number,
                label: p.folio.label.as_ref().map(|l| l.as_str().to_owned()),
                grid: grid_of(p.grid),
            });
        }
        let mut page_functions = Vec::new();
        for page in q.pages().ids() {
            let mut functions: Vec<Value> = Vec::new();
            for rep in q.idx().reps_by_page(page) {
                if let Some(r) = q.reps().get(rep) {
                    functions.extend(r.functions.iter().map(id_json));
                }
            }
            functions.sort_by_key(Value::to_string);
            functions.dedup();
            if functions.len() >= 2 {
                page_functions.push((id_json(page), functions));
            }
        }

        let section_info = q
            .sections()
            .iter()
            .map(|(id, s)| SectionInfo {
                id: id_json(id),
                number: s.number,
                range: s.folio_range,
            })
            .collect();
        let nodes: Vec<NodeInfo> = q
            .structure_nodes()
            .iter()
            .map(|(id, n)| NodeInfo {
                id: id_json(id),
                aspect: kind_text(&n.aspect),
                parent: n.parent.map(id_json),
                code: n.code.as_str().to_owned(),
            })
            .collect();
        let locations = nodes
            .iter()
            .filter(|n| n.aspect == "location")
            .map(|n| n.id.clone())
            .collect();

        let fndefs: Vec<FnDefInfo> = q
            .fndefs()
            .iter()
            .map(|(id, _)| FnDefInfo { id: id_json(id) })
            .collect();
        let rep_infos: Vec<RepInfo> = q
            .reps()
            .iter()
            .filter_map(|(id, r)| {
                let f = q.functions().get(*r.functions.first()?)?;
                let page = q.pages().get(r.page)?;
                Some(RepInfo {
                    id: id_json(id),
                    page_kind: kind_text(&page.kind),
                    fndef: id_json(f.def),
                    ip: matches!(f.kind, FunctionKind::Ip(_)),
                    symbol: id_json(r.symbol),
                })
            })
            .collect();
        let part_templates: Vec<PartTemplate> = q
            .parts()
            .iter()
            .filter(|(_, p)| !p.item.function_template.is_empty())
            .map(|(id, p)| PartTemplate {
                part: id_json(id),
                mains: p.item.function_template.iter().filter(|t| t.main).count(),
                entries: p
                    .item
                    .function_template
                    .iter()
                    .map(|t| {
                        let copy: ew_ids::Id<ew_schema::FnDef> =
                            ew_ids::v5::lib_copy_id(t.fndef.library.as_uuid(), t.fndef.item.as_uuid());
                        q.fndefs().get(copy).map(|d| {
                            (
                                id_json(copy),
                                d.item.contact_kind == ew_schema::ContactKind::BlackBox,
                            )
                        })
                    })
                    .collect(),
            })
            .collect();
        let symbols: Vec<SymInfo> = q
            .symbols()
            .iter()
            .map(|(id, s)| {
                let copy: ew_ids::Id<ew_schema::FnDef> =
                    ew_ids::v5::lib_copy_id(s.item.fndef.library.as_uuid(), s.item.fndef.item.as_uuid());
                SymInfo {
                    id: id_json(id),
                    rep_type: kind_text(&s.item.rep_type),
                    cps: s.item.cps.as_slice().iter().map(|c| c.idx).collect(),
                    fndef: q.fndefs().contains(copy).then(|| id_json(copy)),
                }
            })
            .collect();

        let project = q.project().id.as_uuid();
        let mut unembedded: BTreeMap<(ew_ids::Uuid, ew_ids::Uuid), BTreeSet<u16>> = BTreeMap::new();
        let refs = q
            .symbols()
            .iter()
            .map(|(_, s)| {
                let cps: BTreeSet<u16> = s.item.cps.as_slice().iter().map(|c| c.fn_cp).collect();
                (s.item.fndef.clone(), cps)
            })
            .chain(q.parts().iter().flat_map(|(_, p)| {
                p.item
                    .function_template
                    .iter()
                    .map(|t| (t.fndef.clone(), BTreeSet::new()))
                    .collect::<Vec<_>>()
            }));
        for (r, cps) in refs {
            let (library, item) = (r.library.as_uuid(), r.item.as_uuid());
            let copy: ew_ids::Id<ew_schema::FnDef> = ew_ids::v5::lib_copy_id(library, item);
            if library != project && !q.fndefs().contains(copy) {
                unembedded.entry((library, item)).or_default().extend(cps);
            }
        }
        let unembedded_fndef_refs = unembedded
            .into_iter()
            .map(|((library, item), fn_cps)| UnembeddedRef {
                library: json!(library.hyphenated().to_string()),
                item: json!(item.hyphenated().to_string()),
                fn_cps,
            })
            .collect();

        let mut functions = Vec::new();
        for (id, f) in q.functions().iter() {
            functions.push(FuncInfo {
                id: id_json(id),
                ip: matches!(f.kind, FunctionKind::Ip(_)),
            });
        }
        let mut ip_syms = Vec::new();
        let mut ip_end_syms = Vec::new();
        let mut bb_syms = Vec::new();
        let mut ip_infos = Vec::new();
        let mut term_fndef = None;
        // Per name: the source points and the flagged star sources among them.
        let mut sources: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for (_, f) in q.functions().iter() {
            if let FunctionKind::Ip(spec) = &f.kind
                && spec.direction == ew_schema::IpDirection::Source
            {
                let e = sources.entry(spec.name.as_str().to_owned()).or_default();
                e.0 += 1;
                e.1 += usize::from(spec.star_source);
            }
        }
        for (id, f) in q.functions().iter() {
            let first_rep = q.idx().reps_of_function(id).next().and_then(|r| q.reps().get(r));
            match (&f.kind, first_rep) {
                (FunctionKind::Ip(spec), Some(r)) => {
                    ip_syms.push((id_json(r.symbol), id_json(f.def)));
                    if let (Some(sym), Some(def)) = (q.symbols().get(r.symbol), q.fndefs().get(f.def))
                        && let [cp] = def.item.cps.as_slice()
                        && sym.item.cps.as_slice().iter().any(|c| c.fn_cp == cp.idx)
                    {
                        ip_end_syms.push((id_json(r.symbol), id_json(f.def)));
                    }
                    if spec.external.is_none() {
                        let grid = q.pages().get(r.page).map(|p| grid_of(p.grid)).unwrap_or((0, 1));
                        ip_infos.push(IpInfo {
                            function: id_json(id),
                            page: id_json(r.page),
                            grid,
                            name: spec.name.as_str().to_owned(),
                            continues_cleanly: spec.direction != ew_schema::IpDirection::Target
                                || matches!(sources.get(spec.name.as_str()), None | Some((_, 1))),
                        });
                    }
                }
                (FunctionKind::BlackBox, Some(r)) => bb_syms.push((id_json(r.symbol), id_json(f.def))),
                _ => {}
            }
            if term_fndef.is_none()
                && let Some(d) = f.device.and_then(|d| q.devices().get(d))
                && d.aspects.terminal.is_some()
            {
                term_fndef = Some(id_json(f.def));
            }
        }
        ip_syms.sort_by_key(|(a, b)| (a.to_string(), b.to_string()));
        ip_syms.dedup();
        bb_syms.sort_by_key(|(a, b)| (a.to_string(), b.to_string()));
        bb_syms.dedup();
        ip_end_syms.sort_by_key(|(a, b)| (a.to_string(), b.to_string()));
        ip_end_syms.dedup();

        let mut box_infos = Vec::new();
        let mut plain_reps = Vec::new();
        for (id, r) in q.reps().iter() {
            let Some(spec) = &r.box_ else {
                plain_reps.push(id_json(id));
                continue;
            };
            let pts: Vec<(i64, i64)> = spec.outline.iter().map(|p| (p.x.0, p.y.0)).collect();
            let rect = pts.len() == 4
                && pts[0].1 == pts[1].1
                && pts[1].0 == pts[2].0
                && pts[2].1 == pts[3].1
                && pts[3].0 == pts[0].0
                && pts[0].0 < pts[1].0
                && pts[0].1 < pts[2].1;
            let grid = q.pages().get(r.page).map(|p| grid_of(p.grid));
            if let (true, Some(grid)) = (rect, grid) {
                box_infos.push(BoxInfo {
                    rep: id_json(id),
                    grid_num: i64::try_from(grid.0).unwrap_or(1),
                    outline: pts,
                    cps: spec
                        .cps
                        .iter()
                        .map(|c| (c.idx, (c.pos.x.0, c.pos.y.0), kind_text(&c.dir)))
                        .collect(),
                });
            }
        }

        let links = q
            .table::<ew_schema::DeviceLink>()
            .iter()
            .map(|(_, l)| (l.from.to_string(), l.to.to_string(), kind_text(&l.kind)))
            .collect();

        // The channels: the CPs they may bind lie on the module's subtree.
        let mut channels = Vec::new();
        let fn_all: Vec<(ew_ids::Id<Function>, std::sync::Arc<Function>)> =
            q.functions().iter().map(|(i, f)| (i, f.clone())).collect();
        for (id, ch) in q.table::<ew_schema::Channel>().iter() {
            let Some(&mi) = index_of.get(&ch.module.to_string()) else {
                continue;
            };
            let inside: BTreeSet<String> = subtree_of(mi).into_iter().map(|j| tree[j].key.clone()).collect();
            let (mut targets, mut outside) = (Vec::new(), None);
            for (fid, f) in &fn_all {
                let Some(def) = q.fndefs().get(f.def) else {
                    continue;
                };
                let Some(cp) = def.item.cps.as_slice().first() else {
                    continue;
                };
                let is_inside = f.device.is_some_and(|d| inside.contains(&d.to_string()));
                if is_inside {
                    for cp in def.item.cps.as_slice() {
                        targets.push((id_json(fid), cp.idx));
                    }
                } else if outside.is_none() {
                    outside = Some((id_json(fid), cp.idx));
                }
            }
            channels.push(ChannelInfo {
                id: id_json(id),
                targets,
                outside,
            });
        }

        // The connections between two CPs that are both drawn on the connection's page.
        let routes = q
            .connections()
            .iter()
            .filter_map(|(id, c)| {
                let page = c.page?;
                let grid = q.pages().get(page)?.grid;
                let (Endpoint::Cp(fa, ia), Endpoint::Cp(fb, ib)) = (&c.a, &c.b) else {
                    return None;
                };
                let a = ew_derive::cp_point(q, *fa, *ia, page)?;
                let b = ew_derive::cp_point(q, *fb, *ib, page)?;
                Some(RouteInfo {
                    connection: id_json(id),
                    a: (a.x.0, a.y.0),
                    b: (b.x.0, b.y.0),
                    grid_num: i64::try_from(grid.num()).unwrap_or(1),
                    page: id_json(page),
                })
            })
            .collect();

        let wire_ends = (q.connections().iter())
            .filter(|(_, c)| c.kind == ew_schema::ConnectionKind::Wire)
            .filter_map(|(id, c)| {
                let end = |e: &ew_schema::Endpoint| match e {
                    ew_schema::Endpoint::Cp(f, idx) => Some(json!({"cp": {"function": f, "idx": idx}})),
                    _ => None,
                };
                Some((id_json(id), [end(&c.a)?, end(&c.b)?]))
            })
            .collect();

        let settings = ["numbering", "colour_profile", "size_profile", "xref_format"]
            .iter()
            .filter_map(|m| {
                q.project()
                    .settings
                    .extra
                    .get(*m)
                    .map(|v| ((*m).to_owned(), v.clone()))
            })
            .collect::<BTreeMap<_, _>>();

        let (joins, join_blocked) = join_infos(q);
        Live {
            fixture: fixture.clone(),
            reps,
            devices,
            plain_devices,
            connections: q.connections().ids().map(id_json).collect(),
            junctions: q.junctions().ids().map(id_json).collect(),
            sections: by_section
                .into_iter()
                .map(|(s, n)| (Value::String(s.trim_matches('"').to_owned()), n))
                .collect(),
            pages,
            strips: strips.into_values().filter(|t| t.len() >= 2).collect(),
            page_functions,
            page_info,
            section_info,
            nodes,
            ext_refs: q.external_refs().ids().map(id_json).collect(),
            symbols,
            ip_syms,
            ip_end_syms,
            bb_syms,
            box_infos,
            plain_reps,
            fndefs,
            rep_infos,
            part_templates,
            unembedded_fndef_refs,
            forms: q.forms().ids().map(id_json).collect(),
            frame_forms: q
                .forms()
                .iter()
                .filter(|(_, c)| is_frame_form(&c.item.kind))
                .map(|(id, _)| id_json(id))
                .collect(),
            other_forms: q
                .forms()
                .iter()
                .filter(|(_, c)| !is_frame_form(&c.item.kind))
                .map(|(id, _)| id_json(id))
                .collect(),
            has_panel_builder: q
                .project()
                .parties
                .iter()
                .any(|p| p.role == ew_schema::PartyRole::PanelBuilder),
            parts: q.parts().ids().map(id_json).collect(),
            functions,
            strip_infos,
            term_fndef,
            cables,
            tree,
            links,
            channels,
            cfg_names: q
                .table::<ew_schema::PlcConfigProject>()
                .iter()
                .map(|(_, c)| c.name.as_str().to_owned())
                .collect(),
            lnet_names: q
                .table::<ew_schema::LogicalNet>()
                .iter()
                .map(|(_, n)| n.name.as_str().to_owned())
                .collect(),
            pnet_names: q
                .table::<ew_schema::PhysicalNet>()
                .iter()
                .map(|(_, n)| n.name.as_str().to_owned())
                .collect(),
            ip_infos,
            routes,
            wire_ends,
            settings,
            has_supply: q.project().supply.is_some(),
            assemblies,
            stations,
            modules,
            cfgs: q
                .table::<ew_schema::PlcConfigProject>()
                .ids()
                .map(id_json)
                .collect(),
            blocks: q.report_blocks().ids().map(id_json).collect(),
            conductors: q.conductors().ids().map(id_json).collect(),
            potential_defs: q.potential_defs().ids().map(id_json).collect(),
            locations,
            revisions: q
                .table::<ew_schema::Revision>()
                .iter()
                .map(|(id, r)| RevInfo {
                    id: id_json(id),
                    label: r.label.as_str().to_owned(),
                    state: kind_text(&r.state),
                    author: r.author.as_ref().map(kind_text),
                    checker: r.checker.as_ref().map(kind_text),
                    withdraws: r.withdraws.map(id_json),
                })
                .collect(),
            any_release: q
                .table::<ew_schema::Revision>()
                .iter()
                .any(|(_, r)| r.release.is_some()),
            page_items: q
                .page_items()
                .iter()
                .filter(|(_, i)| !matches!(i.kind, ew_schema::PageItemKind::Unknown(_)))
                .map(|(id, i)| (id_json(id), id_json(i.page)))
                .collect(),
            structure_boxes: q
                .structure_boxes()
                .iter()
                .map(|(id, b)| (id_json(id), id_json(b.page)))
                .collect(),
            page_connections: q
                .pages()
                .ids()
                .filter_map(|p| {
                    let conns: Vec<Value> = q.idx().connections_by_page(p).map(id_json).collect();
                    (!conns.is_empty()).then(|| (id_json(p), conns))
                })
                .collect(),
            waivers: q
                .table::<ew_schema::Waiver>()
                .iter()
                .map(|(id, w)| {
                    (
                        id_json(id),
                        w.rule.to_string(),
                        w.target.finding.clone().unwrap_or_default(),
                    )
                })
                .collect(),
            joins,
            join_blocked,
            contact_fndefs: q
                .fndefs()
                .iter()
                .filter(|(_, d)| {
                    matches!(
                        d.item.contact_kind,
                        ew_schema::ContactKind::No | ew_schema::ContactKind::Nc | ew_schema::ContactKind::Co
                    )
                })
                .map(|(id, _)| id_json(id))
                .collect(),
            joints: (q.connections().iter())
                .filter(|(_, c)| ew_derive::port_mounted(q, c).is_some())
                .map(|(id, _)| id_json(id))
                .collect(),
            screwable: (q.connections().iter())
                .filter(|(_, c)| {
                    ew_derive::could_be_joint(q, c).is_some() && ew_derive::port_mounted(q, c).is_none()
                })
                .map(|(id, _)| id_json(id))
                .collect(),
            turnable: (q.reps().iter())
                .filter(|(_, r)| ew_derive::turnable(q, r).is_ok())
                .map(|(id, _)| id_json(id))
                .collect(),
            layout: LayoutLive::read(q),
            all_ids: all_ids(q),
        }
    }

    /// The unit `json!` of a page position: `(t1 * num, t2 * num)` on the page grid.
    pub fn grid_pos(page: &PageInfo, t1: i64, t2: i64) -> Value {
        let n = i64::try_from(page.grid.0).unwrap_or(1);
        json!([t1 * n, t2 * n])
    }
}
