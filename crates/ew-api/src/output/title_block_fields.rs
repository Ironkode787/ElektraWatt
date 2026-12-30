// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the window's Title block fields form reads of a page: the placeholder paths the page's frame and
//! title-block forms print, in the order of their cells, each with its text now; and where those values live (the
//! project's ID, whether the page overrides the project's description, the open revision, the parties).

use ew_derive::{PageRef, TbValue, TitleBlockValues, current_revision, open_revision};
use ew_ids::{Id, Uuid};
use ew_mltext::MlText;
use ew_schema::{Page, Revision, UserPropScope, UserPropValue};
use serde_json::Value;

use super::view::{PageFrameOf, neutral};
use crate::Session;
use crate::commands::{KindName, SetFields};

/// The facts of a page's title block for its fields form.
#[derive(Clone, PartialEq, Debug)]
pub struct TitleBlockFacts {
    /// The placeholder paths the page's frame and title block print (`project.drawing_id`), in the order of their cells,
    /// each once, with the text the page prints for it now (empty when it has no value; a date in the project's date
    /// format).
    pub fields: Vec<(String, String)>,
    /// The label of the first labelled cell that prints each path (`project.reference` → `Project:`), in the project's
    /// neutral text: where a person finds a field's value on the sheet.
    pub cells: Vec<(String, String)>,
    /// The project record's ID.
    pub project: Uuid,
    /// Whether the page overrides the project's description with its own.
    pub description_overridden: bool,
    /// The open revision, if the current revision is open.
    pub open_revision: Option<Uuid>,
    /// Whether the project has any revision.
    pub has_revisions: bool,
    /// The project's parties, in their JSON form.
    pub parties: Value,
    /// The party roles the current revision names as its author and its checker (their JSON words).
    pub revision_author: Option<String>,
    /// See [`TitleBlockFacts::revision_author`].
    pub revision_checker: Option<String>,
    /// Whether the page's frame or title block writes texts of its own (a cell without a placeholder, as an
    /// imported QElectroTech template does): they are not fields.
    pub fixed_texts: bool,
    /// The next proposed revision label in the project's label format: after the last label that follows the
    /// format (free labels and withdrawal records passed over), else the format's first; `None` for a format of a
    /// newer build.
    pub revision_next: Option<String>,
    /// The fields of the project's own the page's frame and title block print (doc 09 §2.10), the page's first, then
    /// the project's, each in the order of their cells.
    pub own_fields: Vec<OwnField>,
    /// The page's values of the fields of the project's own (`fields.set` writes the list whole).
    pub page_props: Vec<UserPropValue>,
    /// The project's values of its fields of its own.
    pub project_props: Vec<UserPropValue>,
    /// When the shown page is a section divider (`PageRef::Divider`), its section's ID and title; `None` for a drawn
    /// page.
    pub section: Option<(Uuid, String)>,
    /// Whether the shown page is a generated report page (or a report block's place): it has no field of its own,
    /// only the project's and the revision's.
    pub generated: bool,
}

/// A field of the project's own that a title block prints (doc 09 §2.10).
#[derive(Clone, PartialEq, Debug)]
pub struct OwnField {
    /// The placeholder path that prints it (`page.prop.customer_sheet`), one of [`TitleBlockFacts::fields`].
    pub path: String,
    /// Its key.
    pub key: ew_mltext::Ident,
    /// Its name as the person typed it.
    pub label: ew_mltext::MlText,
    /// Whether it has one value for each page (else one for the project).
    pub page: bool,
}

impl Session {
    /// The frame form the drawn page `page` draws with while it names none of its own (FR-PAG-018: its page type's
    /// default, else the project's); `None` for a page that is not in the project or a project without a default
    /// frame. Its Form row names it.
    pub fn page_default_frame(&self, page: Uuid) -> Option<Uuid> {
        let q = self.query();
        let record = q.pages().get(Id::from_uuid(page))?;
        ew_derive::frame_form_of(&q, None, &record.kind, true).map(|form| form.as_uuid())
    }

    /// The open revision's ID and label, if the project has an open revision.
    pub fn open_revision_info(&self) -> Option<(Uuid, String)> {
        let q = self.query();
        open_revision(&q).map(|r| (r.id.as_uuid(), r.label.to_string()))
    }

    /// The title block's facts of the drawn page, section divider or generated page `page` (see [`TitleBlockFacts`]);
    /// `None` for a page that is not in the project.
    pub fn title_block_facts(&self, page: Uuid) -> Option<TitleBlockFacts> {
        let q = self.query();
        let id: Id<Page> = Id::from_uuid(page);
        let record = q.pages().get(id);
        let sec_id: Id<ew_schema::Section> = Id::from_uuid(page);
        let (key, section) = if record.is_some() {
            (PageRef::Drawn(id), None)
        } else if let Some(sec) = q.sections().get(sec_id).filter(|s| s.divider) {
            (PageRef::Divider(sec_id), Some((page, neutral(&sec.title))))
        } else {
            // A generated page, a block's place included, by its v5 ID.
            let order = q.get::<ew_derive::PageOrder>(());
            let found = order.shown_entries().into_iter().find(|(e, _)| {
                matches!(e.page, PageRef::Generated { .. }) && super::page_uuid(e.page) == page
            });
            (found?.0.page, None)
        };
        let generated = matches!(key, PageRef::Generated { .. });
        let mut paths = Vec::new();
        let mut fixed_texts = false;
        let mut cells: Vec<(String, String)> = Vec::new();
        if let Some(frame) = q.get::<PageFrameOf>(key).as_ref() {
            let forms = std::iter::once(&frame.form).chain(frame.title_block.as_ref());
            for cell in forms.flat_map(|f| f.cells.iter()) {
                if let Some(template) = &cell.value {
                    let own = ew_derive::placeholder_paths(template);
                    let label = cell.label.as_ref().map(neutral).unwrap_or_default();
                    let label = label.trim().trim_end_matches(':').trim();
                    for path in own {
                        if !label.is_empty() && !cells.iter().any(|(p, _)| *p == path) {
                            cells.push((path.clone(), label.to_owned()));
                        }
                        if !paths.contains(&path) {
                            paths.push(path);
                        }
                    }
                    fixed_texts |= !template.contains('{') && !template.trim().is_empty();
                }
            }
        }
        let current = current_revision(&q);
        let role = |r: Option<&ew_schema::PartyRole>| {
            r.and_then(|r| serde_json::to_value(r).ok())
                .and_then(|v| v.as_str().map(str::to_owned))
        };
        let values = q.get::<TitleBlockValues>(key);
        let fields: Vec<(String, String)> = paths
            .into_iter()
            .map(|path| {
                let text = match values.get(&path) {
                    Some(TbValue::Text(t)) => t.clone(),
                    Some(TbValue::Ml(m)) => neutral(m),
                    // A date as the project shows it, as the form takes it back.
                    Some(TbValue::Date(d)) => q.project().settings.formatting.date_format().format(*d),
                    Some(TbValue::Tag { displayed, .. }) => displayed.clone(),
                    Some(TbValue::Asset(_)) | None => String::new(),
                };
                (path, text)
            })
            .collect();
        let project = q.project();
        let mut own_fields: Vec<OwnField> = Vec::new();
        for page_scope in [true, false] {
            for (path, _) in &fields {
                let key = if page_scope {
                    path.strip_prefix("page.prop.")
                } else {
                    path.strip_prefix("project.prop.")
                };
                let scope = if page_scope {
                    ew_schema::UserPropScope::Page
                } else {
                    ew_schema::UserPropScope::Project
                };
                let def = key.and_then(|k| {
                    project
                        .user_prop_defs
                        .iter()
                        .find(|d| d.key.as_str() == k && d.scope.contains(&scope))
                });
                if let Some(def) = def {
                    own_fields.push(OwnField {
                        path: path.clone(),
                        key: def.key.clone(),
                        label: def.label.clone(),
                        page: page_scope,
                    });
                }
            }
        }
        Some(TitleBlockFacts {
            own_fields,
            page_props: record.as_ref().map(|r| r.user_props.clone()).unwrap_or_default(),
            project_props: project.user_props.clone(),
            section,
            generated,
            fields,
            cells,
            project: project.id.as_uuid(),
            description_overridden: record
                .as_ref()
                .and_then(|r| r.description_override.as_ref())
                .is_some_and(|d| !d.is_empty()),
            open_revision: open_revision(&q).map(|r| r.id.as_uuid()),
            has_revisions: q.table::<Revision>().iter().next().is_some(),
            parties: serde_json::to_value(&project.parties).unwrap_or(Value::Null),
            revision_author: role(current.as_ref().and_then(|r| r.author.as_ref())),
            revision_checker: role(current.as_ref().and_then(|r| r.checker.as_ref())),
            fixed_texts,
            revision_next: project
                .settings
                .revision_label_format()
                .next_after(
                    q.table::<Revision>()
                        .iter()
                        .map(|(_, r)| r)
                        .filter(|r| !r.is_withdrawal())
                        .map(|r| r.label.as_str()),
                )
                .map(|l| l.to_string()),
        })
    }
}

/// A field of the project's own with its value on each record of a Properties section (doc 09 §2.10).
#[derive(Clone, PartialEq, Debug)]
pub struct OwnFieldValues {
    /// Its key.
    pub key: String,
    /// Its name as the person typed it.
    pub label: ew_mltext::MlText,
    /// Its value on each record, in their order; an empty text where it has none.
    pub values: Vec<ew_mltext::MlText>,
}

impl Session {
    /// The fields of the project's own of one scope with their values: with `page`, each field of each page on the pages
    /// `targets`; else each field of the whole project, the project's value (doc 09 §2.10). A target that is no page is
    /// passed over.
    pub fn own_field_values(&self, page: bool, targets: &[Uuid]) -> Vec<OwnFieldValues> {
        let q = self.query();
        let project = q.project();
        let scope = if page {
            UserPropScope::Page
        } else {
            UserPropScope::Project
        };
        let lists: Vec<Vec<UserPropValue>> = if page {
            targets
                .iter()
                .filter_map(|t| q.pages().get(Id::<Page>::from_uuid(*t)))
                .map(|p| p.user_props.clone())
                .collect()
        } else {
            vec![project.user_props.clone()]
        };
        project
            .user_prop_defs
            .iter()
            .filter(|d| d.scope.contains(&scope))
            .map(|d| OwnFieldValues {
                key: d.key.as_str().to_owned(),
                label: d.label.clone(),
                values: lists
                    .iter()
                    .map(|l| {
                        l.iter()
                            .find(|v| v.key == d.key)
                            .map(|v| v.value.clone())
                            .unwrap_or_default()
                    })
                    .collect(),
            })
            .collect()
    }

    /// The edits of `fields.set_many` that give the field `key` the value `text` typed in `language` (the window's,
    /// `nl-NL`; empty: none) on each of `targets` (with `page`, pages; else the project's one ID), each record's value
    /// list written whole by [`typed_own_values`].
    pub fn own_field_edits(
        &self,
        page: bool,
        targets: &[Uuid],
        key: &str,
        text: &str,
        language: Option<&str>,
    ) -> Vec<SetFields> {
        let q = self.query();
        let project = q.project();
        let lists: Vec<(Uuid, Vec<UserPropValue>)> = if page {
            targets
                .iter()
                .filter_map(|t| q.pages().get(Id::<Page>::from_uuid(*t)))
                .map(|p| (p.id.as_uuid(), p.user_props.clone()))
                .collect()
        } else {
            vec![(project.id.as_uuid(), project.user_props.clone())]
        };
        // The key of a field the project defines, as its definition spells it; a key no field has makes no edit, which the
        // command then refuses empty.
        let Some(key) = project
            .user_prop_defs
            .iter()
            .map(|d| &d.key)
            .find(|k| k.as_str() == key)
        else {
            return Vec::new();
        };
        let kind = if page { KindName::Page } else { KindName::Project };
        lists
            .into_iter()
            .map(|(target, values)| SetFields {
                kind,
                targets: vec![Id::from_uuid(target)],
                path: "user_props".to_owned(),
                value: serde_json::json!(typed_own_values(&values, key, text, language)),
                copies: Vec::new(),
            })
            .collect()
    }
}

/// A record's values of the fields of the project's own (`user_props`) with the field `key` given
/// the text `text` typed in `language` (the window's, `nl-NL`) (doc 09 §2.10): a value of several languages keeps the
/// others and takes `text` as that language's, an empty text removing that language; any other value becomes the
/// neutral text `text`; a value left empty goes. The one rule of a field's row in Properties and of Title block
/// fields….
pub fn typed_own_values(
    values: &[UserPropValue],
    key: &ew_mltext::Ident,
    text: &str,
    language: Option<&str>,
) -> Vec<UserPropValue> {
    let text = text.trim();
    let at = values.iter().position(|v| v.key == *key);
    let old: Option<MlText> = at.map(|i| values[i].value.clone());
    let tag = language.and_then(|l| l.parse::<ew_mltext::LangTag>().ok());
    let new = match (old, tag) {
        (Some(mut m), Some(tag)) if !m.is_neutral() => {
            m.set_lang(tag, text);
            m
        }
        _ => MlText::neutral(text),
    };
    let mut out = values.to_vec();
    match (at, new.is_empty()) {
        (Some(i), true) => {
            out.remove(i);
        }
        (Some(i), false) => {
            // The record's other members of the value (a newer format's) stay.
            out[i].value = new;
        }
        (None, true) => {}
        (None, false) => out.push(UserPropValue {
            key: key.clone(),
            value: new,
            extra: Default::default(),
        }),
    }
    out
}

/// The notice sentence when the project's notice does not fit its cell in the title block (FT-3094).
pub fn notice_cut_text() -> crate::Text {
    text!("notice-titleblock-notice-cut")
}

/// How a project's notice text fits its `{project.notice}` cell in a form pair.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoticeFit {
    /// Fits at the requested `titleblock.notice` text height.
    Fits,
    /// Fits without being cut, but the title-block cell shrank it below the requested text height.
    Shrunk,
    /// Cut with an ellipsis or otherwise overflows the cell.
    Cut,
}

/// Whether any glyph run in `items` was shaped smaller than `limit`.
fn any_run_smaller(items: &[ew_dl::Item], limit: ew_units::Nm) -> bool {
    items.iter().any(|item| match &item.kind {
        ew_dl::ItemKind::Glyphs(run) => run.size < limit,
        ew_dl::ItemKind::Group(group) => any_run_smaller(&group.items, limit),
        _ => false,
    })
}

/// A copy of `form` keeping only `{project.notice}` cells styled with `titleblock.notice` (while keeping sibling
/// cells' `overflow` policies intact so the shrink floor matches the real form).
fn notice_style_only(form: &ew_schema::FormDef, hide_grid: bool) -> ew_schema::FormDef {
    let mut copy = form.clone();
    copy.graphics.clear();
    if hide_grid {
        copy.extra
            .insert("ew.frame.show_grid".to_owned(), Value::Bool(false));
    }
    for cell in &mut copy.cells {
        cell.label = None;
        let is_styled_notice = cell.style.as_str() == ew_schema::NOTICE_STYLE
            && cell
                .value
                .as_deref()
                .is_some_and(|v| v.contains("{project.notice}"));
        if !is_styled_notice {
            cell.value = None;
        }
    }
    copy
}

/// How `notice` fits `{project.notice}` cells in `(frame, title_block)` when laid out with `fonts` and `styles`.
fn notice_fit_in(
    notice: &str,
    frame: &ew_schema::FormDef,
    title_block: Option<&ew_schema::FormDef>,
    fonts: &ew_text::FontSet,
    styles: &ew_text::TextStyleTable,
) -> NoticeFit {
    if notice.trim().is_empty() {
        return NoticeFit::Fits;
    }
    let mut bindings = ew_scene::forms::PageBindings::new();
    let _ = bindings.text("project.notice", notice);
    let out = ew_scene::forms::lower_form(frame, title_block, &bindings, fonts, styles);
    let cut = out.findings.iter().any(|f| {
        let ew_scene::forms::FormFinding::Overflow { cell, .. } = f else {
            return false;
        };
        let form = match cell.owner {
            ew_scene::forms::CellOwner::Form => Some(frame),
            ew_scene::forms::CellOwner::TitleBlock => title_block,
        };
        form.and_then(|f| f.cells.get(cell.index))
            .and_then(|c| c.value.as_deref())
            .is_some_and(|v| v.contains("{project.notice}"))
    });
    if cut {
        return NoticeFit::Cut;
    }
    if let Some(requested) = styles.resolve(ew_schema::NOTICE_STYLE).map(|s| s.size) {
        let frame_only = notice_style_only(frame, true);
        let tb_only = title_block.map(|tb| notice_style_only(tb, false));
        let only = ew_scene::forms::lower_form(&frame_only, tb_only.as_ref(), &bindings, fonts, styles);
        if any_run_smaller(&only.display_list.items, requested) {
            return NoticeFit::Shrunk;
        }
    }
    NoticeFit::Fits
}

/// Whether `notice` overflows any `{project.notice}` cell in `(frame, title_block)` when laid out with `fonts` and
/// `styles`.
fn notice_overflows_in(
    notice: &str,
    frame: &ew_schema::FormDef,
    title_block: Option<&ew_schema::FormDef>,
    fonts: &ew_text::FontSet,
    styles: &ew_text::TextStyleTable,
) -> bool {
    notice_fit_in(notice, frame, title_block, fonts, styles) == NoticeFit::Cut
}

/// How `notice` fits `{project.notice}` cells in the given shipped/JSON `(frame, title_block)` form pairs at
/// `notice_em` (or the default `titleblock.notice` height when `None`). `Cut` takes precedence over `Shrunk`.
pub fn notice_fit_json(
    notice: &str,
    notice_em: Option<ew_units::Nm>,
    forms: &[(&str, Option<&str>)],
) -> NoticeFit {
    if notice.trim().is_empty() {
        return NoticeFit::Fits;
    }
    let mut settings = ew_schema::ProjectSettings {
        text_styles: ew_schema::new_project_text_styles(),
        ..ew_schema::ProjectSettings::default()
    };
    if let Some(em) = notice_em
        && let Ok(key) = ew_schema::NOTICE_STYLE.parse()
    {
        settings.text_styles.insert(
            key,
            ew_schema::TextStyleSpec {
                size: em,
                face: None,
                weight: None,
                extra: Default::default(),
            },
        );
    }
    let effective = ew_schema::effective_text_styles(&settings);
    let table = ew_text::TextStyleTable::from_rows(effective.iter().map(|s| {
        let weight = if s.is_bold() {
            ew_text::Weight::Bold
        } else {
            ew_text::Weight::Regular
        };
        let family = match s.face {
            ew_schema::Typeface::Narrow => ew_text::Family::Narrow,
            ew_schema::Typeface::Mono => ew_text::Family::Mono,
            ew_schema::Typeface::TechnicalDrawing => ew_text::Family::Technical,
            ew_schema::Typeface::Standard | ew_schema::Typeface::Unknown(_) => ew_text::Family::Default,
        };
        (s.key.as_str(), s.em, weight, family)
    }));
    let fonts = ew_text::bundled();
    let mut fit = NoticeFit::Fits;
    for (frame_json, tb_json) in forms {
        let Ok(frame) = serde_json::from_str::<ew_schema::FormDef>(frame_json) else {
            continue;
        };
        let tb = tb_json.and_then(|j| serde_json::from_str::<ew_schema::FormDef>(j).ok());
        match notice_fit_in(notice, &frame, tb.as_ref(), fonts, &table) {
            NoticeFit::Cut => return NoticeFit::Cut,
            NoticeFit::Shrunk => fit = NoticeFit::Shrunk,
            NoticeFit::Fits => {}
        }
    }
    fit
}

/// Whether `notice` overflows any `{project.notice}` cell in the given shipped/JSON `(frame, title_block)` form
/// pairs at `notice_em` (or the default `titleblock.notice` height when `None`). Used by the company-standard
/// wizard so the preview warning follows the exact same layout engine as a project's title block.
pub fn notice_overflows_json(
    notice: &str,
    notice_em: Option<ew_units::Nm>,
    forms: &[(&str, Option<&str>)],
) -> bool {
    notice_fit_json(notice, notice_em, forms) == NoticeFit::Cut
}

impl Session {
    /// Whether the project's notice text is cut in any `{project.notice}` cell of its pages' title blocks or
    /// frames (or its default frame + title block when the project has no drawn pages yet).
    pub fn notice_overflows(&self) -> bool {
        let q = self.query();
        let project = q.project();
        let notice = project
            .extra
            .get(ew_schema::COMPANY_MEMBER)
            .and_then(|c| c.get("notice"))
            .and_then(|v| serde_json::from_value::<MlText>(v.clone()).ok())
            .map(|ml| ew_derive::printed_text(&q, &ml).to_owned())
            .unwrap_or_default();
        if notice.trim().is_empty() {
            return false;
        }
        let styles = super::layers::text_style_table(&q);
        let fonts = super::fonts(&q);
        let mut seen: Vec<ew_ids::Id<ew_schema::FormDef>> = Vec::new();
        let mut checked_any = false;
        for (page_id, _) in q.pages().iter() {
            let page_ref = PageRef::Drawn(page_id);
            let Some(frame_id) = ew_derive::page_frame_form(&q, &page_ref) else {
                continue;
            };
            checked_any = true;
            if seen.contains(&frame_id) {
                continue;
            }
            seen.push(frame_id);
            let Some(forms) = q.get::<PageFrameOf>(page_ref).as_ref().clone() else {
                continue;
            };
            if notice_overflows_in(&notice, &forms.form, forms.title_block.as_deref(), fonts, &styles) {
                return true;
            }
        }
        if !checked_any {
            // A project with no pages yet: check its default schematic frame and title block, if held.
            if let Some(frame_id) = ew_derive::frame_form_of(&q, None, &ew_schema::PageType::MultiLine, true)
                && let Some(frame) = q.forms().get(frame_id)
            {
                let tb = frame.item.title_block.and_then(|id| q.forms().get(id));
                if notice_overflows_in(&notice, &frame.item, tb.map(|c| &c.item), fonts, &styles) {
                    return true;
                }
            }
        }
        false
    }
}
