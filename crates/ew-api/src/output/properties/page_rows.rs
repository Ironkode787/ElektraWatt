// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The derived rows of a page (its description, inherited or overridden) and of a representation (its
//! cross-reference text).
//!
//! Not here: a device's rows (`device_rows.rs`); a connection's rows (`connection_rows.rs`).

use ew_derive::{
    PAGE_ASPECTS, PageRef, PageStructure, Q, ResolvedStructure, SlotSource, TbValue, TitleBlockValues,
    XrefTextOf,
};
use ew_ids::{Id, Uuid};
use ew_rds::{Aspect, RdsSyntax};
use ew_schema::{Kind, Slot};
use serde_json::Value;

use super::DerivedRow;
use super::context::{SheetCx, aspect_label, member_of_aspect};
use super::sections::{Built, derived, merge};
use super::{Provenance, RowAction, RowValue, SourceLink, device_tag_text, ml_text};
use crate::Session;
use crate::output::fields::{Category, FieldType};

/// The Number row of a page shows the number the page prints: its label where it has one ("105.1", not 105), which has
/// no row of its own then.
pub(super) fn page_number_as_printed(built: &mut Vec<Built>) {
    let label = built.iter().find_map(|b| match &b.row.value {
        RowValue::One { json, .. } if b.row.path == "folio.label" => json.as_str().map(str::to_owned),
        _ => None,
    });
    let Some(label) = label else { return };
    if let Some(RowValue::One { text, .. }) = built
        .iter_mut()
        .find(|b| b.row.path == "folio.number")
        .map(|b| &mut b.row.value)
    {
        *text = label;
        built.retain(|b| b.row.path != "folio.label");
    }
}

impl Session {
    /// A page's derived row: the description, inherited from the project's or overridden.
    pub(super) fn derived_rows_of_page(
        q: &Q,
        cx: &SheetCx<'_>,
        targets: &[Uuid],
        jsons: &[Value],
    ) -> Vec<Built> {
        let source = cx.source.as_deref();
        let editable = |path: &str| Self::editable(Kind::Page, path);
        let mut out = Vec::new();
        let project_description = ml_text(
            &serde_json::to_value(&q.project().master.description).unwrap_or(Value::Null),
            source,
        );
        let mut per = Vec::new();
        let mut any_override = false;
        for (t, j) in targets.iter().zip(jsons) {
            let tb = q.get::<TitleBlockValues>(PageRef::Drawn(Id::from_uuid(*t)));
            let text = match tb.get("page.description") {
                Some(TbValue::Ml(m)) => ml_text(&serde_json::to_value(m).unwrap_or(Value::Null), source),
                Some(TbValue::Text(s)) => s.clone(),
                _ => String::new(),
            };
            let overridden = j
                .get("description_override")
                .is_some_and(|o| !o.is_null() && !ml_text(o, source).is_empty());
            let provenance = if overridden {
                any_override = true;
                Provenance::Overridden {
                    note: text!(
                        "via-joined",
                        text!("via-override"),
                        text!("via-project-description-is", project_description.clone())
                    ),
                }
            } else {
                Provenance::Inherited {
                    from: text!("via-project-description"),
                }
            };
            per.push((Some(Value::String(text)), provenance));
        }
        let (value, provenance) = merge(cx, &FieldType::MlText, per);
        let mut actions = vec![RowAction::Override];
        if any_override {
            actions.push(RowAction::Reset);
        }
        let inherited = matches!(provenance, Provenance::Inherited { .. });
        let mut built = derived(DerivedRow {
            kind: "page",
            name: "description",
            label: text!("field-word-description").into(),
            partner: Some(("description_override", editable("description_override"), false)),
            category: Category::Texts,
            ty: FieldType::MlText,
            value,
            provenance,
            actions,
        });
        if inherited {
            built.row.source = Some(SourceLink::Project {
                row: "project/master.description".into(),
            });
        }
        out.push(built);

        // The page's structure slots: explicit node, explicit "none" blocking section inheritance, or
        // inherited from its section (`SlotSource::Section`).
        let structures: Vec<std::sync::Arc<ResolvedStructure>> = targets
            .iter()
            .map(|t| q.get::<PageStructure>(Id::from_uuid(*t)))
            .collect();
        let mut aspects: std::collections::BTreeSet<Aspect> =
            structures.iter().flat_map(|s| s.slots.keys().copied()).collect();
        aspects.insert(Aspect::Function);
        aspects.insert(Aspect::Location);
        for t in targets {
            if let Some(p) = q.pages().get(Id::from_uuid(*t)) {
                for a in PAGE_ASPECTS {
                    if p.structure.slot(a).is_some() {
                        aspects.insert(a);
                    }
                }
            }
        }
        for aspect in aspects {
            let member = member_of_aspect(aspect);
            let mut per = Vec::new();
            let mut explicit = false;
            let mut inherited = false;
            let mut source_section: Option<Uuid> = None;
            for ((t, j), s) in targets.iter().zip(jsons).zip(&structures) {
                let page = q.pages().get(Id::from_uuid(*t));
                let section = page
                    .as_ref()
                    .and_then(|p| p.folio.section)
                    .and_then(|sid| q.sections().get(sid));
                let raw = page.as_ref().and_then(|p| p.structure.slot(aspect));
                let sec_has_slot = section
                    .as_ref()
                    .and_then(|sec| sec.structure.slot(aspect))
                    .is_some_and(|sl| matches!(sl, Slot::Node(_)));
                let sec_label = section
                    .as_ref()
                    .map(|sec| {
                        let title = crate::output::view::neutral(&sec.title);
                        if title.trim().is_empty() {
                            sec.number.to_string()
                        } else {
                            format!("{} - {title}", sec.number)
                        }
                    })
                    .unwrap_or_default();
                if matches!(raw, Some(Slot::None)) {
                    explicit = true;
                    let provenance = if sec_has_slot {
                        Provenance::Overridden {
                            note: text!("via-section-structure", sec_label),
                        }
                    } else {
                        Provenance::Authored
                    };
                    per.push((Some(Value::String("none".to_owned())), provenance));
                    continue;
                }
                let Some(slot) = s.slots.get(&aspect) else {
                    per.push((None, Provenance::Authored));
                    continue;
                };
                match slot.source {
                    SlotSource::Section => {
                        inherited = true;
                        source_section = section.as_ref().map(|sec| sec.id.as_uuid());
                        let text = s.render_aspect(aspect, &RdsSyntax::default());
                        per.push((
                            Some(Value::String(text)),
                            Provenance::Inherited {
                                from: text!("via-section-structure", sec_label),
                            },
                        ));
                    }
                    _ => {
                        explicit = true;
                        let json = j
                            .get("structure")
                            .and_then(|st| st.get(member))
                            .cloned()
                            .unwrap_or_else(|| Value::String(slot.node.as_uuid().to_string()));
                        let provenance = if sec_has_slot {
                            Provenance::Overridden {
                                note: text!("via-section-structure", sec_label),
                            }
                        } else {
                            Provenance::Authored
                        };
                        per.push((Some(json), provenance));
                    }
                }
            }
            let (value, provenance) = merge(cx, &FieldType::Slot, per);
            let mut actions = vec![RowAction::Edit];
            if inherited {
                actions.push(RowAction::Override);
            }
            if explicit {
                actions.push(RowAction::Reset);
            }
            let path = format!("structure.{member}");
            let mut row = derived(DerivedRow {
                kind: "page",
                name: &path,
                label: aspect_label(aspect, false).into(),
                partner: Some((&path, editable(&path), false)),
                category: Category::Structure,
                ty: FieldType::Slot,
                value,
                provenance,
                actions,
            });
            // Keep the stored row key (`page/structure.<aspect>`) so existing callers and `props.set` align.
            row.row.key = format!("page/{path}");
            if matches!(row.row.provenance, Provenance::Inherited { .. })
                && targets.len() == 1
                && let Some(sec_id) = source_section
            {
                row.row.source = Some(SourceLink::Record {
                    id: sec_id,
                    row: format!("section/{path}"),
                });
            }
            out.push(row);
        }
        out
    }

    /// A representation's derived rows: the cross-reference text, and of one symbol the texts it does not print.
    pub(super) fn derived_rows_of_representation(q: &Q, cx: &SheetCx<'_>, targets: &[Uuid]) -> Vec<Built> {
        let mut out = Vec::new();
        // One bus symbol selected: with what it is drawn, and the way to another look.
        if let [one] = targets
            && let Some(rep) = q.reps().get(Id::from_uuid(*one))
            && q.symbols()
                .get(rep.symbol)
                .is_some_and(|s| ew_derive::is_bus_copy(&s.item))
            && let Some(device) = rep.functions.first().and_then(|f| q.functions().get(*f)?.device)
        {
            out.extend(super::device_rows::bus_symbol_row(q, device));
        }
        let per: Vec<(Option<Value>, Provenance)> = targets
            .iter()
            .map(|t| {
                let x = q.get::<XrefTextOf>(Id::from_uuid(*t));
                (
                    (!x.text.is_empty()).then(|| Value::String(x.text.clone())),
                    Provenance::Derived {
                        via: text!("via-cross-reference-format"),
                    },
                )
            })
            .collect();
        let (value, provenance) = merge(cx, &FieldType::Text, per);
        // A cross-reference is an electrical device's (a contact's to its coil); an empty one of a symbol
        // with no electrical point is not listed.
        let electrical = targets.iter().any(|t| {
            q.reps().get(Id::from_uuid(*t)).is_some_and(|r| {
                r.functions.iter().any(|f| {
                    q.get::<ew_derive::FunctionCps>(*f)
                        .iter()
                        .any(|c| c.discipline == ew_schema::Discipline::Electrical)
                })
            })
        });
        if value != RowValue::Absent || electrical {
            out.push(derived(DerivedRow {
                kind: "representation",
                name: "xref",
                label: text!("field-representation-derived-xref").into(),
                partner: None,
                category: Category::Texts,
                ty: FieldType::Text,
                value,
                provenance,
                actions: Vec::new(),
            }));
        }
        if let [one] = targets {
            out.extend(
                (crate::output::quiet_texts::rows(q, *one).into_iter())
                    .map(|row| Built { row, derived: true }),
            );
        }
        // The coil symbol of a valve's solenoid says which valve it belongs to, a link to the valve.
        if let [one] = targets
            && let Some(rep) = q.reps().get(Id::from_uuid(*one))
            && let [f] = rep.functions.as_slice()
            && let Some(device) = q.functions().get(*f).and_then(|x| x.device)
            && let Some(s) = crate::output::rack::solenoids(q, device)
                .into_iter()
                .find(|s| s.function == f.as_uuid())
        {
            let tag = device_tag_text(q, device);
            let value = RowValue::One {
                json: serde_json::json!({"device": device.as_uuid().to_string(), "name": s.name, "tag": tag}),
                text: format!("Solenoid {} of {tag}", s.name),
            };
            out.push(derived(DerivedRow {
                kind: "representation",
                name: "solenoid_of",
                label: text!("field-representation-derived-solenoid-of").into(),
                partner: None,
                category: Category::Structure,
                ty: FieldType::Link { kind: "valve".into() },
                value,
                provenance: Provenance::Derived {
                    via: text!("via-valve-part"),
                },
                actions: Vec::new(),
            }));
        }
        out
    }
}
