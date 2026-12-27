// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The holes of a surface in the window (doc 12 §10.6, doc 13 §9.2): Add hole here… (`layout.feature_add`), the form
//! of a hole by hand on the focused panel page's surface, and Hole tables (`lists.holes`), the project's hole table.

use ew_api::commands::{AddFeature, PlaceGlands};
use ew_api::output::{Id, TypedRefusal, read_mm};
use ew_units::{Nm, Pt2};
use serde_json::{Map, Value, json};

use super::State;
use crate::key;
use crate::shell::forms::given_text;
use crate::shell::tools::rejected_words;
use crate::shell::whole::Area;
use crate::shell::{Mode, Outcome, failed, string_param};
use crate::strings;

/// The fields of Add hole here…, by their parameter names.
const KIND: &str = "kind";
const SIZE: &str = "size";
const X: &str = "x";
const Y: &str = "y";
const PURPOSE: &str = "purpose";

impl Area<State> {
    /// `layout.feature_add {x_mm?, y_mm?, kind?, size?, x?, y?, purpose?}` (Add hole here…, the panel page's context
    /// menu): without a kind in the window, the form "Add a hole to -UC1 door" with Kind, Size, X and Y from the surface's
    /// datum (the menu's sheet point `x_mm`, `y_mm`, on whole millimetres) and For; with a kind and a size, one
    /// `layout.feature.add` on the focused panel page's surface, X and Y taken back from the datum. Headless, the kind
    /// and the size are needed. A text that does not read is refused in the form, in words.
    pub(crate) fn act_layout_feature_add(&mut self, p: &Map<String, Value>) -> Outcome {
        const ACTION: &str = "layout.feature_add";
        let Some(tables) = self.panel_tables() else {
            return Outcome::refused(key!("reason-no-panel-page"));
        };
        let text = |name: &str| {
            p.get(name)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|t| !t.is_empty())
        };
        let Some(session) = self.project.as_ref().map(|x| &x.session) else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let (Some(kind), Some(size)) = (text(KIND), text(SIZE)) else {
            // The form's Add without a size says what it needs.
            if self.in_form_of(ACTION) {
                return self.form_failed(
                    ACTION,
                    strings::text(key!("feature-form-size-missing")).to_owned(),
                );
            }
            if self.mode == Mode::Headless {
                return failed(
                    key!("error-missing-param"),
                    &[if text(KIND).is_none() { KIND } else { SIZE }],
                );
            }
            // The menu's point on the surface, measured from its datum, on whole millimetres.
            let at = match crate::shell::canvas_actions::point_mm(p) {
                Ok(at) => at,
                Err(out) => return out,
            };
            let measured = at
                .and_then(|s| Some(self.canvas()?.page().snapper.sheet_to_page(s)))
                .map(|page| session.surface_measured(tables.surface, tables.to_surface(page)))
                .unwrap_or_default();
            let mm = |n: i128| format!("{} mm", (n + 500_000).div_euclid(1_000_000));
            let kinds = ew_api::HoleKind::ALL
                .iter()
                .map(|k| {
                    let w = k.word();
                    (
                        w.to_owned(),
                        strings::field_choice_text("surface_feature", "derived.kind", w),
                    )
                })
                .collect();
            let form = crate::shell::FormDialog {
                action: ACTION,
                title_key: key!("feature-form-title"),
                ok_key: key!("feature-form-add"),
                fields: vec![
                    field(KIND, key!("feature-form-kind"), kinds, "fixing"),
                    field(SIZE, key!("feature-form-size"), Vec::new(), ""),
                    field(X, key!("field-word-centre-x"), Vec::new(), &mm(measured.0)),
                    field(Y, key!("field-word-centre-y"), Vec::new(), &mm(measured.1)),
                    field(PURPOSE, key!("feature-form-purpose"), Vec::new(), ""),
                ],
                error: None,
                table: None,
            };
            return self.open_dialog(crate::shell::Dialog::Form(form));
        };
        let comma = strings::LengthOf::project(Some(session)).comma();
        let coord = |name: &str| read_mm(text(name).unwrap_or_default(), Some(comma));
        let (x, y) = match (coord(X), coord(Y)) {
            (Ok(x), Ok(y)) => (x, y),
            (Err(TypedRefusal::TwoWays(why)), _) | (_, Err(TypedRefusal::TwoWays(why))) => {
                return self.form_failed(ACTION, rejected_words(&why));
            }
            _ => return self.form_failed(ACTION, strings::text(key!("feature-form-xy")).to_owned()),
        };
        let (u, v) = session.surface_measured(tables.surface, (x, y));
        let (Ok(u), Ok(v)) = (i64::try_from(u), i64::try_from(v)) else {
            return self.form_failed(ACTION, strings::text(key!("feature-form-xy")).to_owned());
        };
        let out = self.host_create(&AddFeature {
            surface: Id::from_uuid(tables.surface),
            at: Pt2::new(Nm(u), Nm(v)),
            kind: kind.to_owned(),
            size: size.to_owned(),
            purpose: text(PURPOSE).map(str::to_owned),
        });
        self.layout_form_done(ACTION, out)
    }

    /// `layout.glands_place {cables?, x?, y?, x_mm?, y_mm?}` (doc 12 §3.9): the glands of `cables` (references
    /// separated by commas, `tag:-101W1`; absent: every gland that waits in the cabinet) as one `layout.glands_place` on
    /// the focused panel page's surface, a row to the right from `x`, `y` mm measured from the surface's datum (absent:
    /// where `Session::gland_start` starts it, clear of the edge and of the glands placed), or from the sheet point
    /// `x_mm`, `y_mm` where Unplaced devices drops them (`gland_place::drop_at`). Refused in words as the command
    /// refuses, and where `x` or `y` is given and does not read.
    pub(crate) fn act_layout_glands_place(&mut self, p: &Map<String, Value>) -> Outcome {
        let text = |name: &str| {
            p.get(name)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|t| !t.is_empty())
        };
        let dropped = match crate::shell::canvas_actions::point_mm(p) {
            Ok(at) => at,
            Err(out) => return out,
        };
        let comma = strings::LengthOf::project(self.project_session()).comma();
        let mm = |name: &str| -> Result<Option<i128>, Outcome> {
            let Some(typed) = given_text(p, name)?.filter(|t| !t.is_empty()) else {
                return Ok(None);
            };
            read_mm(&typed, Some(comma))
                .map(Some)
                .map_err(|e| Outcome::Failed {
                    message: match e {
                        TypedRefusal::TwoWays(why) => rejected_words(&why),
                        _ => strings::text(key!("layout-measure-unread")).to_owned(),
                    },
                })
        };
        let measured = match (mm(X), mm(Y)) {
            (Ok(x), Ok(y)) => (x, y),
            (Err(out), _) | (_, Err(out)) => return out,
        };
        self.glands_place(text("cables"), dropped, measured)
    }

    /// The cables of `list` (references separated by commas; absent: every gland that waits in the cabinet of the
    /// focused panel page's surface), resolved to their IDs; the refusal of a reference that names none, or of no
    /// cable at all.
    fn gland_cables(
        &self,
        surface: ew_api::output::Uuid,
        list: Option<&str>,
    ) -> Result<Vec<ew_api::output::Uuid>, Outcome> {
        let Some(session) = self.project.as_ref().map(|x| &x.session) else {
            return Err(Outcome::refused(key!("reason-no-project")));
        };
        let cables: Vec<ew_api::output::Uuid> = match list {
            Some(list) => {
                let mut out = Vec::new();
                for r in list.split(',').map(str::trim).filter(|r| !r.is_empty()) {
                    match session.resolve_reference(r) {
                        Ok(id) => out.push(id),
                        Err(why) => return Err(Outcome::Refused { reason: why }),
                    }
                }
                out
            }
            None => session.waiting_glands(surface).to_vec(),
        };
        if cables.is_empty() {
            let reason: ew_api::Text = if list.is_none() {
                let diag = session.gland_diagnostics(surface);
                if diag.wrong_surface_kind.is_some() {
                    key!("reason-glands-wrong-surface").into()
                } else if !diag.already_placed.is_empty()
                    && diag.no_diameter.is_empty()
                    && diag.none_seals.is_empty()
                    && !diag.no_cables_in_project
                {
                    key!("reason-glands-already-placed").into()
                } else {
                    let located = session.unlocated_drawn_devices().is_empty();
                    let of = strings::LengthOf::Project(session.decimal_comma());
                    gland_why(&diag, of, located).unwrap_or_else(|| key!("reason-no-glands").into())
                }
            } else {
                key!("reason-no-glands").into()
            };
            return Err(Outcome::Refused { reason });
        }
        Ok(cables)
    }

    /// Why cable glands do not wait on the side, the top or the bottom on show (doc 12 §3.9), where the person looks for
    /// them (its page's HUD, Unplaced devices), with the way to its cure: cables leaving the cabinet whose part gives no
    /// outer diameter (Edit part… at that field) or whose diameter no gland of the workshop stock seals (New part… of a
    /// gland), said also while other glands wait; else no cable that leaves the cabinet (Set location…, while a device
    /// has none). `None` when every cable that
    /// leaves has its gland, and on a plate's or a door's page.
    pub fn gland_note(&self) -> Option<GlandNote> {
        let tables = self.panel_tables()?;
        let session = &self.project.as_ref()?.session;
        let diag = session.gland_diagnostics(tables.surface);
        if diag.wrong_surface_kind.is_some() {
            return None;
        }
        let lacking: Vec<ew_api::output::Uuid> = diag
            .no_diameter
            .iter()
            .copied()
            .chain(diag.none_seals.iter().map(|(c, _)| *c))
            .collect();
        if lacking.is_empty() && !diag.waiting.is_empty() {
            return None;
        }
        let located = session.unlocated_drawn_devices().is_empty();
        let summary = strings::render(&gland_why(
            &diag,
            strings::LengthOf::Project(session.decimal_comma()),
            located,
        )?);
        // Each cable without its gland in the words of its Gland row in Properties.
        let each = lacking
            .iter()
            .filter_map(|c| session.cable_no_gland_why(*c))
            .map(|t| strings::render(&t))
            .collect();
        let button = |label: &str, action: &'static str, params: Value| crate::command_bar::HudButton {
            enabled: true,
            label: label.to_owned(),
            action,
            params,
        };
        let cure = if let Some(cable) = diag.no_diameter.first() {
            session.cable_gland_lack(*cable).map(|(copy, field)| {
                button(
                    strings::text(key!("action-part-edit-card")),
                    "parts.open",
                    json!({ "part": format!("id:{copy}"), "field": field }),
                )
            })
        } else if !diag.none_seals.is_empty() {
            Some(button(
                strings::text(key!("gland-note-new-gland")),
                "parts.new",
                json!({ "start": "gland" }),
            ))
        } else if !diag.location_mismatch.is_empty()
            && diag.already_placed.is_empty()
            && diag.pre_assembled.is_empty()
            && !located
        {
            Some(button(
                strings::text(key!("action-layout-locate-devices")),
                "layout.locate_devices",
                Value::Null,
            ))
        } else {
            None
        };
        Some(GlandNote { summary, each, cure })
    }

    /// `tool.place_glands {cables}` (a gland's row of Unplaced devices dragged over a panel page, as a device's row
    /// arms the layout place tool): arms the tool that floats the outline of their glands, in the row
    /// `layout.glands_place` lays (`Session::gland_row`), under the pointer and places them on release.
    pub(crate) fn act_place_glands(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(tables) = self.panel_tables() else {
            return Outcome::refused(key!("reason-no-panel-page"));
        };
        let list = match string_param(p, "cables") {
            Ok(Some(list)) => list.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["cables"]),
            Err(e) => return e,
        };
        let cables = match self.gland_cables(tables.surface, Some(&list)) {
            Ok(c) => c,
            Err(out) => return out,
        };
        let ids = cables;
        let session = self.project.as_ref().map(|x| &x.session);
        let row = session
            .map(|s| s.gland_row(tables.surface, &ids))
            .unwrap_or_default();
        // A single gland snaps to a row placed already, as its drop does (`glands_place`).
        let snap = match (session, ids.as_slice()) {
            (Some(s), [one]) => s.gland_snap_of(tables.surface, *one),
            _ => None,
        };
        // The card names the glands by their cables' tags.
        let label = ids
            .iter()
            .filter_map(|c| session?.device_tag(*c))
            .collect::<Vec<_>>()
            .join(", ");
        self.activate_tool(Box::new(crate::tools::GlandPlaceTool::new(
            list, row, snap, label,
        )));
        Outcome::Done
    }

    /// The glands of the cables of `list` ([`Self::gland_cables`]) as one `layout.glands_place` on the focused
    /// panel page's surface: from the sheet point `dropped` (`gland_place::drop_at`), else from `measured`, millimetres
    /// from the surface's datum (absent: as `Session::gland_start` starts them).
    pub(in crate::shell) fn glands_place(
        &mut self,
        list: Option<&str>,
        dropped: Option<(i64, i64)>,
        measured: (Option<i128>, Option<i128>),
    ) -> Outcome {
        let Some(tables) = self.panel_tables() else {
            return Outcome::refused(key!("reason-no-panel-page"));
        };
        let cables = match self.gland_cables(tables.surface, list) {
            Ok(c) => c,
            Err(out) => return out,
        };
        let Some(session) = self.project.as_ref().map(|x| &x.session) else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let dropped =
            dropped.and_then(|s| Some(tables.to_surface(self.canvas()?.page().snapper.sheet_to_page(s))));
        let mut over_margin = false;
        let (u, v) = match dropped {
            Some(at) => {
                let snap = match cables.as_slice() {
                    [one] => session.gland_snap_of(tables.surface, *one),
                    _ => None,
                };
                let grid = self.tools.layout_options.grid();
                crate::tools::gland_place::drop_at(&tables, snap.as_ref(), grid, at)
            }
            None => {
                let start = match (measured, session.gland_start(tables.surface, &cables)) {
                    ((Some(_), Some(_)), _) => (0, 0),
                    (_, None) => {
                        let empty = tables.features.is_empty();
                        return Outcome::refused(if empty {
                            key!("reason-gland-face-too-small")
                        } else {
                            key!("reason-gland-face-full")
                        });
                    }
                    ((x, y), Some(start)) => {
                        over_margin = start.over_margin && x.is_none() && y.is_none();
                        session.surface_measured(tables.surface, start.at)
                    }
                };
                let at = (measured.0.unwrap_or(start.0), measured.1.unwrap_or(start.1));
                session.surface_measured(tables.surface, at)
            }
        };
        let (Ok(u), Ok(v)) = (i64::try_from(u), i64::try_from(v)) else {
            return failed(key!("error-bad-param"), &["x"]);
        };
        let out = self.host_create(&PlaceGlands {
            surface: Id::from_uuid(tables.surface),
            at: Pt2::new(Nm(u), Nm(v)),
            cables: cables.into_iter().map(Id::from_uuid).collect(),
        });
        if out == Outcome::Done && over_margin {
            self.notify(strings::text(key!("toast-gland-face-full")).to_owned(), true);
        }
        out
    }

    /// How many cables' glands wait to be placed in the cabinet of `surface`, and whether `surface` takes them (a side,
    /// the top or the bottom): the panel page's HUD.
    pub(crate) fn glands_waiting(&self, surface: ew_api::output::Uuid) -> (usize, bool) {
        self.project.as_ref().map_or((0, false), |p| {
            let wall = p
                .session
                .surface_kind_word(surface)
                .is_some_and(|w| matches!(w, "left" | "right" | "top" | "bottom"));
            (p.session.waiting_glands(surface).len(), wall)
        })
    }

    /// The gland hole selected alone on the panel page shown (a hole made for a cable): what its context menu offers
    /// Keep it as a hole for.
    pub(crate) fn selected_gland_hole(&self) -> Option<ew_api::output::Uuid> {
        let page = self.canvas()?.page();
        let panel = page.panel.as_ref()?;
        let [one] = self.tools.selection.items.as_slice() else {
            return None;
        };
        let session = &self.project.as_ref()?.session;
        (panel.feature(one.0).is_some() && session.feature_for_cable(one.0)).then_some(one.0)
    }

    /// The title of Add hole here…: "Add a hole to -UC1 door".
    pub(crate) fn feature_form_title(&self) -> String {
        let words = self
            .panel_tables()
            .and_then(|t| self.project.as_ref()?.session.surface_in_words(t.surface));
        match words {
            Some(w) => strings::format(key!("feature-form-title-of"), &[&strings::render(&w)]),
            None => strings::text(key!("feature-form-title")).to_owned(),
        }
    }

    /// `lists.holes` (Output ▸ Workshop ▸ Hole tables, doc 13 §9): the project's hole table, as every Workshop list
    /// opens ([`Whole::act_open_list`]).
    pub(crate) fn act_lists_holes(&mut self) -> Outcome {
        self.act_open_list("hole_table")
    }
}

/// Why cable glands do not wait on a side, the top or the bottom (`Whole::gland_note`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GlandNote {
    /// The reason counted, as the HUD says it ("2 cables leaving this cabinet have no outer diameter on their part.").
    pub summary: String,
    /// Each cable leaving the cabinet without its gland, with its reason, as Unplaced devices lists them.
    pub each: Vec<String>,
    /// The way to the cure of the first: Edit part… at the diameter, or New cable gland….
    pub cure: Option<crate::command_bar::HudButton>,
}

/// A field of Add hole here….
fn field(
    name: &'static str,
    label: strings::Key<'static>,
    options: Vec<(String, String)>,
    value: &str,
) -> crate::shell::FormField {
    crate::shell::FormField {
        name: name.into(),
        label: None,
        label_key: label,
        choices: &crate::shell::choices::NONE,
        options,
        value: value.to_owned(),
    }
}

/// Why no gland of a cabinet waits to be placed, from its diagnostics on one surface: no cable in the project, a cable
/// without an outer diameter, one that no gland of the stock seals, pre-assembled cables alone, or no cable that leaves
/// the cabinet; `None` where a
/// gland waits or every one is placed (the refusal and the note say their own words for those). With no cable that
/// leaves, `located` says that no device drawn waits for its location: one left over gets it by Set location….
/// A cable's diameter is a length of the project, in its mark `of`.
fn gland_why(
    diag: &ew_api::output::GlandDiagnostics,
    of: strings::LengthOf,
    located: bool,
) -> Option<ew_api::Text> {
    if diag.no_cables_in_project {
        Some(key!("reason-glands-no-cables").into())
    } else if !diag.no_diameter.is_empty() {
        Some(strings::counted(
            crate::count_key!("reason-glands-no-diameter"),
            diag.no_diameter.len(),
            Vec::new(),
        ))
    } else if !diag.none_seals.is_empty() {
        let tenths = (diag.none_seals[0].1.max(0) + 50_000) / 100_000;
        let od_mm = strings::mm_number(&format!("{}.{}", tenths / 10, tenths % 10), of);
        Some(strings::counted(
            crate::count_key!("reason-glands-none-seals"),
            diag.none_seals.len(),
            vec![od_mm.into()],
        ))
    } else if !diag.waiting.is_empty() || !diag.already_placed.is_empty() {
        None
    } else if !diag.pre_assembled.is_empty() {
        Some(strings::keyed(
            key!("reason-glands-pre-assembled"),
            vec![diag.cabinet.clone().into()],
        ))
    } else if !diag.location_mismatch.is_empty() {
        Some(if located {
            key!("reason-glands-all-located").into()
        } else {
            key!("reason-glands-location-mismatch").into()
        })
    } else {
        None
    }
}
