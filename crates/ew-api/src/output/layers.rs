// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `page_display_list(page, layer, lang)` (ARCH §6.4, doc 09 §4.1; ADR-0015 decision 1 and amendment 7): one
//! memoised query family per layer, each building the view of its own layer from the parts it reads (`view.rs`),
//! so a wire edit never rebuilds the title block and a renumber rebuilds only the frames whose Prev/Next changed.
//!
//! | Family | Layer | Reads |
//! |---|---|---|
//! | [`FrameLayer`] | [`Layer::Frame`] | `page_frame`, `page_bindings` (`title_block(page)`, the date format) |
//! | [`SymbolsLayer`] | [`Layer::Symbols`] | `page_reps`, `page_cp_targets`, `assembly_break_marks`, `page_grid` (the pen of the break marks and graphics), the page items and structure boxes without texts |
//! | [`WiresLayer`] | [`Layer::Wires`] | `page_reps`, `page_connections`, `page_junctions`, `page_grid`, `page_frame` (the page rectangle), `page_knockouts` (the texts its lines are cut round, [`PageKnockoutsOf`]), the bridges of the strips its terminals belong to (`page_bridges`) |
//! | [`LabelsLayer`] | [`Layer::Labels`] | `page_reps`, `page_slots`, `page_connections`, `page_junctions`, `page_grid` (the step of a black box's caption), `page_frame`, the page items with texts, the structure boxes with captions the strip tags of terminals drawn alone (`page_strip_tags`), the valve cells, the plug notes and the strips' bridges (for the layout's page, `ew_scene::page::LayerList::draft`); on a panel-layout page also the placement labels, the glands' tags and the ducts' sizes, each on its ground (`panel.rs`) |
//! | [`TablesLayer`] | [`Layer::Tables`] | `page_frame` (the sheet map), `page_table`, `generated_cover` or `page_embedded` |
//! | [`SurfaceLayer`] | [`Layer::Surface`] | the surface outlines of the page's surface view (`panel.rs`) |
//! | [`CarriersLayer`] | [`Layer::Carriers`] | the carriers of the page's surface view (`panel.rs`) |
//! | [`PlacementsLayer`] | [`Layer::Placements`] | the placements of the page's surface view (`panel.rs`) |
//! | [`HighlightsLayer`] | [`Layer::Highlights`] | the draft mark of a revision open after a release (`page_frame`, the revisions), on a door's page the placements of its enclosure's plate (`panel.rs`); screen only |
//! | [`FeaturesLayer`] | [`Layer::Features`] | the holes of a panel page's surface (`panel.rs`, `ew_derive::layout::SurfaceFeatures`) |
//!
//! The other layers (revision marks, features, dimensions) are drawn by no rule of `ew-scene` yet and are empty. Each family is `ew_scene::page::page_display_list` over a partial view; a test holds every layer equal
//! to the same function over the full view ([`page_view`]) on every page of the sample project. The display
//! language is the neutral one (no `lang` key yet: the views print neutral texts until multi-language output,
//! FR-I18N-005).
//!
//! The families are pure functions of `Q` (the project's font set among it, [`super::ProjectFontsQ`]) and the built-in
//! generic symbols (`view::generic_symbols`), a process constant.

use std::collections::BTreeMap;
use std::sync::Arc;

use ew_derive::{DrawingSettingsQ, PageEntry, PageRef, Policy, Q, Query};
use ew_dl::{DisplayList, Layer, SymbolGeomId};
use ew_ids::{Id, Uuid};
use ew_scene::forms::PageBindings;
use ew_scene::hops::Crossings;
use ew_scene::page::{PageFinding, PageKind, PageScene, PageView, RepView, page_display_list};
use ew_schema::PageType;
use ew_units::Pt2;

use super::panel::{Parts, panel_view};
use super::view::{
    GeneratedCoverOf, PageBindingsOf, PageConnectionsOf, PageCpTargetsOf, PageEmbeddedOf, PageFrameOf,
    PageJunctionsOf, PageRepsOf, PageSlotsOf, PageTableOf, page_boxes, page_break_marks, page_bridges,
    page_closed_ports, page_grid, page_items, page_plug_notes, page_strip_tags, page_uuid, page_valve_cells,
    page_valve_glyphs,
};

/// One layer of one page: the display list in page coordinates, the symbol geometry its instances name and the
/// findings (`ew_scene::page::LayerList` with the list behind an `Arc`, so a page scene shares it).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PageLayer {
    /// The items in paint order, in page coordinates.
    pub list: Arc<DisplayList>,
    /// `symbol_geometry(symbol, variant)` of every instance in `list`.
    pub geometry: BTreeMap<SymbolGeomId, Arc<DisplayList>>,
    /// What to report, in paint order.
    pub findings: Vec<PageFinding>,
    /// The labels layer's anchor of each representation's device tag after the tag rule, by representation
    /// ID (`ew_scene::page::LayerList::tags`).
    pub tags: BTreeMap<Uuid, Pt2>,
    /// The labels layer's box of each placement's label on a panel-layout page, by placement ID
    /// (`ew_scene::page::LayerList::panel_labels`).
    pub panel_labels: BTreeMap<Uuid, ew_units::Rect>,
    /// The labels layer's slot texts where they print (`ew_scene::page::LayerList::slot_texts`).
    pub slot_texts: Vec<ew_scene::page::SlotTextBox>,
    /// The labels layer's texts of representations by their items and what printed them
    /// (`ew_scene::page::LayerList::printed`).
    pub printed: Vec<ew_scene::page::PrintedText>,
    /// The labels layer's page as the layout sees it (`ew_scene::page::LayerList::draft`).
    pub draft: Option<Arc<ew_drafting::DraftPage>>,
    /// The labels layer's boxes of the texts a line of the page runs through (`ew_scene::page::LayerList::knockouts`).
    pub knockouts: Vec<ew_units::Rect>,
}

/// An empty view of `page`: the parts a layer reads are filled by its family.
fn base_view(page: PageRef) -> PageView {
    PageView {
        page: Id::from_uuid(page_uuid(page)),
        kind: PageKind::Schematic,
        grid: ew_units::Grid::MM4,
        language: None,
        frame: None,
        reps: Vec::new(),
        connections: Vec::new(),
        junctions: Vec::new(),
        table: None,
        embedded: Vec::new(),
        break_marks: Vec::new(),
        valve_glyphs: Vec::new(),
        valve_cells: Vec::new(),
        plug_notes: Vec::new(),
        closed_ports: Vec::new(),
        cp_targets: Vec::new(),
        crossings: Crossings::Plain,
        items: Vec::new(),
        structure_boxes: Vec::new(),
        panel: None,
        strip_tags: Vec::new(),
        knockouts: Vec::new(),
        bridges: Vec::new(),
        draft: ew_scene::page::DraftFacts::default(),
        draft_mark: None,
    }
}

/// How the project draws crossing wires (`drawing_settings`).
fn crossings(q: &Q) -> Crossings {
    if q.get::<DrawingSettingsQ>(()).hops {
        Crossings::Hops
    } else {
        Crossings::Plain
    }
}

/// The frame view of `page` without bindings: what the layers that need only the form's geometry read.
fn bare_frame(q: &Q, page: PageRef) -> Option<ew_scene::page::FrameView> {
    q.get::<PageFrameOf>(page)
        .as_ref()
        .as_ref()
        .map(|f| f.view(PageBindings::new()))
}

/// The representations of a drawn page with their slot texts.
fn reps_with_slots(q: &Q, page: Id<ew_schema::Page>) -> Vec<RepView> {
    let slots = q.get::<PageSlotsOf>(page);
    let mut reps = (*q.get::<PageRepsOf>(page)).clone();
    for r in &mut reps {
        if let Ok(i) = slots.binary_search_by_key(&r.rep.id, |(id, _, _)| *id) {
            r.slots.clone_from(&slots[i].1);
            r.pins.clone_from(&slots[i].2);
        }
    }
    reps
}

/// How a view holds a part that comes in two forms: not at all, in its plain form, or in its full one (the frame with
/// the title block's bindings, the representations with their slot texts, the page items and structure boxes with
/// their texts).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Form {
    No,
    Plain,
    Full,
}

/// The parts of `view.rs` a view is filled with: what one layer reads ([`ViewParts::of`]), or, for [`page_view`], the
/// union of what every layer reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct ViewParts {
    /// Whether the parts exist only on a drawn page: the layer draws nothing on another.
    drawn_only: bool,
    frame: Form,
    grid: bool,
    reps: Form,
    cp_targets: bool,
    break_marks: bool,
    valve_glyphs: bool,
    valve_cells: bool,
    plug_notes: bool,
    closed_ports: bool,
    connections: bool,
    junctions: bool,
    crossings: bool,
    knockouts: bool,
    bridges: bool,
    /// The page items and the structure boxes.
    items: Form,
    strip_tags: bool,
    /// What the layout reads of the page's records beside their geometry (`PageView::draft`).
    draft: bool,
    /// The report table of a generated page, or the embedded blocks of a drawn one.
    tables: bool,
    /// The draft mark of a revision open after a release (`PageView::draft_mark`).
    draft_mark: bool,
    panel: Parts,
    /// Whether the layer draws nothing without a surface view.
    needs_panel: bool,
}

impl ViewParts {
    const NONE: ViewParts = ViewParts {
        drawn_only: false,
        frame: Form::No,
        grid: false,
        reps: Form::No,
        cp_targets: false,
        break_marks: false,
        valve_glyphs: false,
        valve_cells: false,
        plug_notes: false,
        closed_ports: false,
        connections: false,
        junctions: false,
        crossings: false,
        knockouts: false,
        bridges: false,
        items: Form::No,
        strip_tags: false,
        draft: false,
        tables: false,
        draft_mark: false,
        panel: Parts::NONE,
        needs_panel: false,
    };

    /// What `layer` reads (see the module documentation); `None` for a layer that draws nothing.
    fn of(layer: Layer) -> Option<ViewParts> {
        let none = ViewParts::NONE;
        let drawn = ViewParts {
            drawn_only: true,
            ..none
        };
        Some(match layer {
            Layer::Frame => ViewParts {
                frame: Form::Full,
                ..none
            },
            // The break marks and the graphics are stroked with the page's wire pen.
            Layer::Symbols => ViewParts {
                reps: Form::Plain,
                cp_targets: true,
                break_marks: true,
                valve_glyphs: true,
                valve_cells: true,
                plug_notes: true,
                closed_ports: true,
                grid: true,
                items: Form::Plain,
                ..drawn
            },
            Layer::Wires => ViewParts {
                frame: Form::Plain,
                grid: true,
                reps: Form::Plain,
                connections: true,
                junctions: true,
                crossings: true,
                knockouts: true,
                bridges: true,
                ..drawn
            },
            // The layout's page: a valve terminal drawn as its cells is an outline round its valves, the texts beside a
            // plug's pins are fixed texts the others keep clear of, and a strip's drawn bridge and a closed port's mark
            // are lines the texts keep clear of.
            Layer::Labels => ViewParts {
                frame: Form::Plain,
                grid: true,
                reps: Form::Full,
                connections: true,
                junctions: true,
                items: Form::Full,
                strip_tags: true,
                draft: true,
                valve_cells: true,
                plug_notes: true,
                closed_ports: true,
                bridges: true,
                // The glands' tags are labels too (the holes of the surface), and so are the ducts' sizes (the carriers).
                panel: Parts {
                    labels: true,
                    features: true,
                    carriers: true,
                    ..Parts::NONE
                },
                ..drawn
            },
            Layer::Tables => ViewParts {
                frame: Form::Plain,
                tables: true,
                ..none
            },
            // Every page's draft mark above its frame, and on a door's page the plate behind it.
            Layer::Highlights => ViewParts {
                frame: Form::Plain,
                draft_mark: true,
                panel: Parts {
                    behind: true,
                    ..Parts::NONE
                },
                ..none
            },
            Layer::Surface | Layer::Carriers | Layer::Placements | Layer::Features => ViewParts {
                panel: Parts {
                    surface: layer == Layer::Surface,
                    carriers: layer == Layer::Carriers,
                    placements: layer == Layer::Placements,
                    labels: false,
                    behind: false,
                    features: layer == Layer::Features,
                },
                needs_panel: true,
                ..drawn
            },
            _ => return None,
        })
    }

    /// What either reads.
    fn union(self, o: ViewParts) -> ViewParts {
        ViewParts {
            drawn_only: self.drawn_only && o.drawn_only,
            frame: self.frame.max(o.frame),
            grid: self.grid || o.grid,
            reps: self.reps.max(o.reps),
            cp_targets: self.cp_targets || o.cp_targets,
            break_marks: self.break_marks || o.break_marks,
            valve_glyphs: self.valve_glyphs || o.valve_glyphs,
            valve_cells: self.valve_cells || o.valve_cells,
            plug_notes: self.plug_notes || o.plug_notes,
            closed_ports: self.closed_ports || o.closed_ports,
            connections: self.connections || o.connections,
            junctions: self.junctions || o.junctions,
            crossings: self.crossings || o.crossings,
            knockouts: self.knockouts || o.knockouts,
            bridges: self.bridges || o.bridges,
            items: self.items.max(o.items),
            strip_tags: self.strip_tags || o.strip_tags,
            draft: self.draft || o.draft,
            tables: self.tables || o.tables,
            draft_mark: self.draft_mark || o.draft_mark,
            panel: Parts {
                surface: self.panel.surface || o.panel.surface,
                carriers: self.panel.carriers || o.panel.carriers,
                placements: self.panel.placements || o.panel.placements,
                labels: self.panel.labels || o.panel.labels,
                behind: self.panel.behind || o.panel.behind,
                features: self.panel.features || o.panel.features,
            },
            needs_panel: self.needs_panel && o.needs_panel,
        }
    }
}

/// The view of `page` filled with `parts`; `None` where the parts draw nothing on this page (a drawn page's parts on
/// another page, a surface view's layer without one).
fn view_of(q: &Q, page: PageRef, parts: ViewParts) -> Option<PageView> {
    let mut v = base_view(page);
    v.language = ew_derive::print_language(q);
    let drawn = match page {
        PageRef::Drawn(p) => Some(p),
        _ => None,
    };
    if parts.drawn_only && drawn.is_none() {
        return None;
    }
    match parts.frame {
        Form::No => {}
        Form::Plain => v.frame = bare_frame(q, page),
        Form::Full => {
            let bindings = q.get::<PageBindingsOf>(page);
            v.frame = q
                .get::<PageFrameOf>(page)
                .as_ref()
                .as_ref()
                .map(|f| f.view((*bindings).clone()));
        }
    }
    if parts.grid {
        v.grid = page_grid(q, page);
    }
    if parts.draft_mark {
        v.draft_mark = draft_mark(q);
    }
    if parts.tables {
        match drawn {
            Some(p) => v.embedded = (*q.get::<PageEmbeddedOf>(p)).clone(),
            None => {
                v.table = (*q.get::<PageTableOf>(page)).clone();
                if let Some(cover) = (*q.get::<GeneratedCoverOf>(page)).clone() {
                    v.embedded = vec![cover];
                }
            }
        }
    }
    let Some(p) = drawn else {
        return Some(v);
    };
    match parts.reps {
        Form::No => {}
        Form::Plain => v.reps = (*q.get::<PageRepsOf>(p)).clone(),
        Form::Full => v.reps = reps_with_slots(q, p),
    }
    if parts.connections {
        v.connections = (*q.get::<PageConnectionsOf>(p)).clone();
    }
    if parts.junctions {
        v.junctions = (*q.get::<PageJunctionsOf>(p)).clone();
    }
    if parts.cp_targets {
        v.cp_targets = (*q.get::<PageCpTargetsOf>(p)).clone();
    }
    if parts.break_marks {
        v.break_marks = page_break_marks(q, p);
    }
    if parts.valve_glyphs {
        v.valve_glyphs = page_valve_glyphs(q, p);
    }
    if parts.valve_cells {
        v.valve_cells = page_valve_cells(q, p);
    }
    if parts.plug_notes {
        v.plug_notes = page_plug_notes(q, p);
    }
    if parts.closed_ports {
        v.closed_ports = page_closed_ports(q, p);
    }
    if parts.crossings {
        v.crossings = crossings(q);
    }
    if parts.items != Form::No {
        let texts = parts.items == Form::Full;
        v.items = page_items(q, p, texts);
        v.structure_boxes = page_boxes(q, p, texts);
    }
    if parts.strip_tags {
        v.strip_tags = page_strip_tags(q, p);
    }
    if parts.draft {
        v.draft = super::route_measures::draft_facts(q, page, p);
    }
    if parts.knockouts {
        v.knockouts = (*q.get::<PageKnockoutsOf>(page)).clone();
    }
    if parts.bridges {
        v.bridges = page_bridges(q, p);
    }
    if parts.panel != Parts::NONE {
        v.panel = panel_view(q, p, parts.panel);
        if parts.needs_panel && v.panel.is_none() {
            return None;
        }
    }
    Some(v)
}

/// The draft mark the screen shows above every page's frame while a revision is open after a release, the words of the
/// package's drawings ("Draft V2.0: not released", doc 13-package §8.4); `None` without one, and before the first
/// release, when no page could pass for a released one.
fn draft_mark(q: &Q) -> Option<String> {
    ew_derive::last_released_revision(q)?;
    let open = ew_derive::open_revision(q)?;
    let lang = ew_derive::print_language(q);
    Some(super::print::in_print_language(
        &text!("package-draft-mark", open.label.as_str().to_owned()),
        lang.as_ref(),
    ))
}

/// The partial view `layer` of `page` reads (see the module documentation); `None` for a layer that draws
/// nothing.
fn layer_view(q: &Q, page: PageRef, layer: Layer) -> Option<PageView> {
    view_of(q, page, ViewParts::of(layer)?)
}

/// The project's effective text-style table (ADR-0032) as the scene's table: the rows of `ew_derive::text_styles`
/// in their order. Every page layer, the editing outputs and the exports resolve text styles through it.
pub use ew_reports::{new_project_text_style_table, text_style_table};

fn build(q: &Q, page: PageRef, layer: Layer) -> Arc<PageLayer> {
    let Some(view) = layer_view(q, page, layer) else {
        return Arc::new(PageLayer::default());
    };
    let l = page_display_list(&view, layer, super::fonts(q), &text_style_table(q));
    Arc::new(PageLayer {
        list: Arc::new(l.list),
        geometry: l.geometry,
        findings: l.findings,
        tags: l.tags,
        panel_labels: l.panel_labels,
        slot_texts: l.slot_texts,
        printed: l.printed,
        draft: l.draft,
        knockouts: l.knockouts,
    })
}

/// `page_knockouts(page)`: the labels layer's boxes of the texts a line of the page runs through, which the wires layer
/// cuts its lines round (`ew_scene::knockout`). A family of its own, so that a change of the labels that leaves those
/// boxes as they were (a renumber's cross-references) runs no wires layer again.
#[derive(Debug)]
pub struct PageKnockoutsOf;

impl Query for PageKnockoutsOf {
    type Key = PageRef;
    type Value = Vec<ew_units::Rect>;
    const FAMILY: &'static str = "page_knockouts";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &PageRef) -> Arc<Vec<ew_units::Rect>> {
        Arc::new(page_layer(q, *key, Layer::Labels).knockouts.clone())
    }
}

macro_rules! layer_family {
    ($(#[$doc:meta])* $name:ident, $family:literal, $layer:expr) => {
        $(#[$doc])*
        #[derive(Debug)]
        pub struct $name;

        impl Query for $name {
            type Key = PageRef;
            type Value = PageLayer;
            const FAMILY: &'static str = $family;
            const POLICY: Policy = Policy::Memo;

            fn run(q: &Q, key: &PageRef) -> Arc<PageLayer> {
                build(q, *key, $layer)
            }
        }
    };
}

layer_family!(
    /// `page_display_list(page, frame)`: the frame form, the grid labels and the title block.
    FrameLayer,
    "page_display_list_frame",
    Layer::Frame
);
layer_family!(
    /// `page_display_list(page, symbols)`: the symbol instances, their static texts and the CP destinations.
    SymbolsLayer,
    "page_display_list_symbols",
    Layer::Symbols
);
layer_family!(
    /// `page_display_list(page, wires)`: the connections and the junctions.
    WiresLayer,
    "page_display_list_wires",
    Layer::Wires
);
layer_family!(
    /// `page_display_list(page, labels)`: the slot texts and the wire markers.
    LabelsLayer,
    "page_display_list_labels",
    Layer::Labels
);
layer_family!(
    /// `page_display_list(page, tables)`: the report table of a generated page and the embedded blocks.
    TablesLayer,
    "page_display_list_tables",
    Layer::Tables
);
layer_family!(
    /// `page_display_list(page, surface)`: the enclosure, plate and usable outlines of a panel page's surface view.
    SurfaceLayer,
    "page_display_list_surface",
    Layer::Surface
);
layer_family!(
    /// `page_display_list(page, carriers)`: the rails and ducts of a panel page's surface view.
    CarriersLayer,
    "page_display_list_carriers",
    Layer::Carriers
);
layer_family!(
    /// `page_display_list(page, placements)`: the footprints of a panel page's surface view.
    PlacementsLayer,
    "page_display_list_placements",
    Layer::Placements
);
layer_family!(
    /// `page_display_list(page, highlights)`: on a door's page, the plate's footprints behind the door (screen only).
    HighlightsLayer,
    "page_display_list_highlights",
    Layer::Highlights
);
layer_family!(
    /// `page_display_list(page, features)`: the holes of a panel page's surface (doc 12 §5.2).
    FeaturesLayer,
    "page_display_list_features",
    Layer::Features
);

/// `page_display_list(page, layer)` through the layer's memoised family; an empty layer for the layers no rule
/// draws yet.
pub fn page_layer(q: &Q, page: PageRef, layer: Layer) -> Arc<PageLayer> {
    match layer {
        Layer::Frame => q.get::<FrameLayer>(page),
        Layer::Symbols => q.get::<SymbolsLayer>(page),
        Layer::Wires => q.get::<WiresLayer>(page),
        Layer::Labels => q.get::<LabelsLayer>(page),
        Layer::Tables => q.get::<TablesLayer>(page),
        Layer::Surface => q.get::<SurfaceLayer>(page),
        Layer::Carriers => q.get::<CarriersLayer>(page),
        Layer::Placements => q.get::<PlacementsLayer>(page),
        Layer::Highlights => q.get::<HighlightsLayer>(page),
        Layer::Features => q.get::<FeaturesLayer>(page),
        _ => Arc::new(PageLayer::default()),
    }
}

/// The page kind of a page-order entry.
pub fn page_kind(entry: &PageEntry) -> PageKind {
    if entry.kind == PageType::PanelLayout {
        PageKind::Panel
    } else {
        PageKind::Schematic
    }
}

/// The full view of a page of the page order: every part of `view.rs`, the union of what the layers read
/// ([`ViewParts::of`]). For callers that need the whole view (hit-testing, the CP positions, tests); the export reads
/// the layers.
pub fn page_view(q: &Q, entry: &PageEntry) -> PageView {
    let all = Layer::ALL
        .iter()
        .filter_map(|l| ViewParts::of(*l))
        .fold(ViewParts::NONE, ViewParts::union);
    let mut v = view_of(q, entry.page, all).unwrap_or_else(|| base_view(entry.page));
    v.kind = page_kind(entry);
    v
}

/// The page scene of a page of the page order from its memoised layers: the layers of its kind in paint order,
/// the symbol geometry, the findings and the sheet of its frame form. It equals `ew_scene::page::page_scene` over
/// [`page_view`].
pub fn page_scene(q: &Q, entry: &PageEntry) -> PageScene {
    let page = entry.page;
    let mut layers = Vec::new();
    let mut geometry = BTreeMap::new();
    let mut findings = Vec::new();
    for &layer in page_kind(entry).layers() {
        let l = page_layer(q, page, layer);
        geometry.extend(l.geometry.iter().map(|(k, v)| (*k, Arc::clone(v))));
        findings.extend(l.findings.iter().cloned());
        layers.push((layer, Arc::clone(&l.list)));
    }
    let frame = q.get::<PageFrameOf>(page);
    let (sheet_width, sheet_height, map) =
        ew_scene::page::sheet_of(frame.as_ref().as_ref().map(|f| &*f.form));
    PageScene {
        page: Id::from_uuid(page_uuid(page)),
        sheet_width,
        sheet_height,
        map,
        layers,
        geometry,
        findings,
    }
}
