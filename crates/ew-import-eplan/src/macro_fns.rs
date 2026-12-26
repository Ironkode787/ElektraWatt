// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The functions of a part's schematic macro (doc 14 §5.2.1 rule 3): of a PXF 1.23 macro one variant's function
//! elements, each as a template of the part file's shape. Nothing else of the macro is read: no graphic, position,
//! text, other attribute or other variant. The drawing of a macro is the symbol import's (`pxf::read`).

use roxmltree::Node;

use crate::parts::Template;

/// EPLAN's fluid representation of a macro variant (`MacroFuncType`).
const FLUID_VARIANT: &str = "8";

/// The functions of the macro `text`, in document order, and whether they are of its fluid variant (else of its first,
/// where it has none); `None` where it is no XML under the symbol import's limits, of another PXF version, or holds
/// no function.
pub(crate) fn functions(text: &str) -> Option<(Vec<Template>, bool)> {
    let doc = crate::pxf::xml(text.trim_start_matches('\u{feff}')).ok()?;
    let root = doc.root_element();
    if !root.has_tag_name("EplanPxfRoot") || root.attribute("PxfVersion") != Some("1.23") {
        return None;
    }
    let mut variants = root.children().filter(|n| n.has_tag_name("MacroVariant"));
    let fluid =
        (variants.clone()).find(|v| v.attribute("MacroFuncType").map(str::trim) == Some(FLUID_VARIANT));
    let variant = fluid.or_else(|| variants.next())?;
    let out: Vec<Template> = variant
        .descendants()
        .filter(|n| n.has_tag_name("O17"))
        .filter_map(function)
        .collect();
    (!out.is_empty()).then_some((out, fluid.is_some()))
}

/// One function element: its definition from `A1381`, `A1382`, `A1383` (none empty), its points `A185` and their
/// descriptions `A186`, each split at `;`.
fn function(n: Node<'_, '_>) -> Option<Template> {
    let part = |a: &str| Some(n.attribute(a)?.trim().to_owned()).filter(|v| !v.is_empty());
    let key = (part("A1381")?, part("A1382")?, part("A1383")?);
    Some(Template {
        designations: points(n, "A185"),
        descriptions: points(n, "A186"),
        terminal_nrs: Vec::new(),
        key: Some(key),
    })
}

/// What the attribute `a` of a function element says of each of its points, split at `;`: `A185` names them, a point
/// without a name empty.
pub(crate) fn points(n: Node<'_, '_>, a: &str) -> Vec<String> {
    n.attribute(a)
        .map(|v| v.split(';').map(|s| s.trim().to_owned()).collect())
        .unwrap_or_default()
}
