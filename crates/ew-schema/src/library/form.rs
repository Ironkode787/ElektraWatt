// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The library item kind `form` (doc 09 §2.5): a frame, a title block, a cover, a divider, a report form or a label,
//! its sheet, its grid, its cells and the data area of a report form.

use super::*;

/// A frame, title block, cover, divider, report form or label (doc 09 §2.5), library item kind `form`.
/// Members follow doc 09 §2.5, with `meta` last.
///
/// Not in v0: `form_type` (its variants and placeholder rules, FR-REP-034, are open).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct FormDef {
    /// Form kind.
    pub kind: FormKind,
    /// The sheet.
    pub sheet: SheetSpec,
    /// Uniform integer scale and offset, QET-compatible frames only; absent means scale 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_to_sheet: Option<SheetTransform>,
    /// Columns, rows and header bands (FR-PAG-014).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<FrameGrid>,
    /// The title-block form.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub title_block: Option<Id<FormDef>>,
    /// Rules, boxes, drop shadows, logos.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub graphics: Vec<Primitive>,
    /// Static cells: labels and placeholders.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cells: Vec<FormCell>,
    /// The data area of report forms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<DataArea>,
    /// The next form of report pages (FR-REP-032).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub continuation: Option<Id<FormDef>>,
    /// Provenance.
    #[serde(default, skip_serializing_if = "ItemMeta::is_empty")]
    pub meta: ItemMeta,
    /// Unknown members and plugin keys.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

impl FormDef {
    /// The assets the form names, each with the index of its graphic: the image of every picture among its graphics (an
    /// imported logo, a picture put into a cell). The one answer of what a form needs of the asset store: the save, the
    /// journal and the purge keep them, a change of a form refuses one the project lacks, and a form taken from a
    /// template brings them.
    pub fn assets(&self) -> impl Iterator<Item = (usize, &crate::Sha256)> + '_ {
        self.graphics.iter().enumerate().filter_map(|(i, g)| match g {
            Primitive::Image(img) => Some((i, &img.asset)),
            _ => None,
        })
    }

    /// The lines of a table of cells (doc 09 §2.5, "a title block is a table"): the cells' edges where two cells meet,
    /// each drawn once, as maximal straight runs; an edge on the outline of the cells is the frame's and not one of
    /// them. Vertical lines first (by x, then y), then horizontal ones (by y, then x), each from its smaller end.
    pub fn cell_edges(&self) -> Vec<(Pt2, Pt2)> {
        let rects: Vec<Rect> = self.cells.iter().map(|c| c.rect.0).collect();
        let Some(outline) = rects.iter().copied().reduce(Rect::union) else {
            return Vec::new();
        };
        // (position, from, to) of each interior edge, per direction.
        let mut vertical: Vec<(Nm, Nm, Nm)> = Vec::new();
        let mut horizontal: Vec<(Nm, Nm, Nm)> = Vec::new();
        for r in &rects {
            let (min, max) = (r.min(), r.max());
            for x in [min.x, max.x] {
                if x != outline.min().x && x != outline.max().x {
                    vertical.push((x, min.y, max.y));
                }
            }
            for y in [min.y, max.y] {
                if y != outline.min().y && y != outline.max().y {
                    horizontal.push((y, min.x, max.x));
                }
            }
        }
        let runs = |mut edges: Vec<(Nm, Nm, Nm)>| {
            edges.sort();
            let mut out: Vec<(Nm, Nm, Nm)> = Vec::new();
            for (at, from, to) in edges {
                match out.last_mut() {
                    Some(last) if last.0 == at && from <= last.2 => last.2 = last.2.max(to),
                    _ => out.push((at, from, to)),
                }
            }
            out
        };
        let mut out: Vec<(Pt2, Pt2)> = runs(vertical)
            .into_iter()
            .map(|(x, a, b)| (Pt2::new(x, a), Pt2::new(x, b)))
            .collect();
        out.extend(
            runs(horizontal)
                .into_iter()
                .map(|(y, a, b)| (Pt2::new(a, y), Pt2::new(b, y))),
        );
        out
    }
}

/// Form kinds.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "FormKind")]
pub enum FormKind {
    /// Page frame.
    Frame,
    /// Title block.
    TitleBlock,
    /// Cover.
    Cover,
    /// Section divider.
    Divider,
    /// Report page.
    Report,
    /// Label.
    Label,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// Sheet size.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct SheetSpec {
    /// Width.
    #[schemars(with = "NmS")]
    pub width: Nm,
    /// Height.
    #[schemars(with = "NmS")]
    pub height: Nm,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// Page-to-sheet transform: an integer scale in parts per 10⁹ and an offset (doc 09 §2.5).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct SheetTransform {
    /// Scale in parts per 10⁹ (QET frame: 986 282 578).
    pub scale_ppb: u32,
    /// Offset.
    #[schemars(with = "Pt2S")]
    pub offset: Pt2,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

impl SheetTransform {
    /// The page point `p` on the sheet: `offset + round(p × scale_ppb / 10⁹)` per coordinate, ties toward zero.
    pub fn on_sheet(&self, p: Pt2) -> Pt2 {
        let along = |v: Nm, offset: Nm| {
            let scaled = i128::from(v.0) * i128::from(self.scale_ppb);
            let v = ew_units::arith::div_round_ties_toward_zero(scaled, 1_000_000_000);
            Nm(offset
                .0
                .saturating_add(i64::try_from(v).unwrap_or(if v < 0 { i64::MIN } else { i64::MAX })))
        };
        Pt2::new(along(p.x, self.offset.x), along(p.y, self.offset.y))
    }
}

/// The column and row grid of a frame (doc 03 §6).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct FrameGrid {
    /// Thickness of the header bands along the top and left edges, where the labels print.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<GridS>")]
    pub header_band: Option<Grid>,
    /// Columns.
    pub columns: FrameColumns,
    /// Rows.
    pub rows: FrameRows,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// `FrameGrid.extra` member: `false` hides the header bands, ticks and labels while keeping the grid's geometry (the
/// no-grid variant of FR-PAG-017). Default `true`.
pub const EXTRA_SHOW_GRID: &str = "ew.frame.show_grid";

impl FrameGrid {
    /// Whether the frame draws its header bands, ticks and labels ([`EXTRA_SHOW_GRID`], `true` unless it says
    /// `false`).
    pub fn shows_grid(&self) -> bool {
        self.extra
            .get(EXTRA_SHOW_GRID)
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true)
    }
}

/// The columns of a frame grid.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct FrameColumns {
    /// Number of columns.
    pub count: u16,
    /// Index of the first column's label (0 on the QET-compatible frame): the number itself, or the letter at it.
    #[serde(default, skip_serializing_if = "is_default")]
    pub start_index: u16,
    /// Column width as a rational step.
    #[schemars(with = "GridS")]
    pub width: Grid,
    /// Explicit labels; empty means labels counted from `start_index`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(with = "Vec<IdentS>")]
    pub labels: Vec<Ident>,
    /// How the columns are counted; default numbers.
    #[serde(default = "Counting::numbers", skip_serializing_if = "Counting::is_numbers")]
    pub counting: Counting,
    /// Letters skip I and O.
    #[serde(default, skip_serializing_if = "is_false")]
    pub skip_io: bool,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The rows of a frame grid.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct FrameRows {
    /// Number of rows.
    pub count: u16,
    /// Explicit labels; empty means labels counted from `start_index`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(with = "Vec<IdentS>")]
    pub labels: Vec<Ident>,
    /// How the rows are counted; default letters.
    #[serde(default = "Counting::letters", skip_serializing_if = "Counting::is_letters")]
    pub counting: Counting,
    /// Index of the first row's label: 0 is the letter A, or the number 0.
    #[serde(default, skip_serializing_if = "is_default")]
    pub start_index: u16,
    /// Letters skip I and O.
    #[serde(default, skip_serializing_if = "is_false")]
    pub skip_io: bool,
    /// Row height as a rational step.
    #[schemars(with = "GridS")]
    pub height: Grid,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// How an axis of a frame grid is counted (doc 09 §2.5).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "Counting")]
pub enum Counting {
    /// `0, 1, 2 …` from the first number.
    Numbers,
    /// `A … Z`, then `AA, AB …`, from the first letter.
    Letters,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

impl Counting {
    /// The columns' default.
    pub fn numbers() -> Counting {
        Counting::Numbers
    }

    /// The rows' default.
    pub fn letters() -> Counting {
        Counting::Letters
    }

    fn is_numbers(&self) -> bool {
        *self == Counting::Numbers
    }

    fn is_letters(&self) -> bool {
        *self == Counting::Letters
    }
}

/// One form cell: a label and a placeholder bound to project, page, party or derived values.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct FormCell {
    /// The cell area.
    pub rect: Bounds,
    /// Static label text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<MlTextS>")]
    pub label: Option<MlText>,
    /// The placeholder, such as `"{page.title}"` (doc 09 §2.6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// Text style key.
    #[schemars(with = "IdentS")]
    pub style: Ident,
    /// Alignment.
    pub align: Align,
    /// What happens when the text does not fit; never silent clipping (FR-REP-039).
    pub overflow: Overflow,
    /// Visibility condition, a pure expression.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible_if: Option<String>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// Overflow policy of a form cell.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "Overflow")]
pub enum Overflow {
    /// Shrink down to a minimum cap height: `{"shrink_to_fit": {"min_cap_height": nm}}`.
    ShrinkToFit(ShrinkSpec),
    /// Cut with an ellipsis.
    Ellipsis,
    /// Report an error.
    Error,
    /// QElectroTech's `hadjust`: a text wider than the cell is scaled down whole until its widest line fits,
    /// without a floor; its lines are never wrapped. Where the face's line pitch, not the text, makes the lines the
    /// cell was made for taller than the cell, they close up to no less than 1 em apart, and only then is the text
    /// scaled down whole (doc 09 §2.5).
    FitWidth,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// The payload of [`Overflow::ShrinkToFit`].
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ShrinkSpec {
    /// The minimum printed cap height.
    #[schemars(with = "NmS")]
    pub min_cap_height: Nm,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The row height of the house report form (doc 09 §2.5): 6.52 mm. The pagination of `ew-reports` and
/// the table that `ew-scene` draws both read it.
pub const HOUSE_ROW_HEIGHT: Nm = Nm(6_520_000);

/// The data rows per page of the house report form.
pub const HOUSE_ROWS_PER_PAGE: i64 = 23;

/// The data area of a report form.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct DataArea {
    /// The area.
    pub rect: Bounds,
    /// The header row.
    pub header: RowTemplate,
    /// Row templates per row kind.
    #[serde(default, skip_serializing_if = "RowTemplates::is_empty")]
    pub rows: RowTemplates,
    /// Table lines and fills.
    #[serde(default, skip_serializing_if = "TableStyle::is_empty")]
    pub grid: TableStyle,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The row templates of a data area, one per row kind.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct RowTemplates {
    /// Data rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<RowTemplate>,
    /// Group header rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_header: Option<RowTemplate>,
    /// Group footer rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_footer: Option<RowTemplate>,
    /// Heading rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<RowTemplate>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

impl RowTemplates {
    /// Whether no template is set.
    pub fn is_empty(&self) -> bool {
        *self == RowTemplates::default()
    }
}

/// One row template.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct RowTemplate {
    /// Row height.
    #[schemars(with = "NmS")]
    pub height: Nm,
    /// Cells.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cells: Vec<FormCell>,
    /// Wrapping; default none.
    #[serde(default, skip_serializing_if = "is_default")]
    pub wrap: WrapPolicy,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// Text wrapping in a row.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "WrapPolicy")]
pub enum WrapPolicy {
    /// No wrapping (the default).
    #[default]
    None,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// Lines and fills of a report table.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct TableStyle {
    /// Grid lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<Stroke>,
    /// Header fill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_fill: Option<Colour>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

impl TableStyle {
    /// Whether nothing is set.
    pub fn is_empty(&self) -> bool {
        *self == TableStyle::default()
    }
}
