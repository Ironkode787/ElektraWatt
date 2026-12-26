// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The symbol a piece of a part is drawn with (doc 07 §2.5, §5.6): the piece's own symbol (`TemplateFn.symbol`), else
//! the starter library's, else the first there is. Placing a part or one of its functions, its picture and its words
//! in Parts, a part that takes another's place, the cells of a valve terminal and Drive a cylinder all ask
//! [`placed_symbol`].

use ew_ids::{Id, Uuid};
use ew_schema::{FnDef, LibCopy, RepType, SymbolDef, TemplateFn};
use ew_units::Grid;

/// The copy ID the piece's own symbol has in a project (`v5(NS_LIBCOPY, library ‖ item)`); `None` without one.
pub fn piece_symbol_copy(entry: &TemplateFn) -> Option<Uuid> {
    let s = entry.symbol.as_ref()?;
    Some(ew_ids::v5::lib_copy_id::<()>(s.library.as_uuid(), s.item.as_uuid()).as_uuid())
}

/// Which of `symbols` draws FnDef copy `def` for template entry `entry` (`None`: a function that follows none) as one
/// of `kinds` (`None`: any kind) on a page of grid `grid` (`None`: a picture, on no page):
///
/// 1. the entry's own symbol, where it draws `def` as one of `kinds`, **on any grid**: a caller that draws on a page
///    compares the grids (the window places a copy on the page's grid, a command keeps the drawing there is);
/// 2. else the starter library's on `grid`;
/// 3. else the first on `grid`.
///
/// Among several, the first of `kinds`, then the first by the symbol's own key, then by ID.
pub fn placed_symbol<'a>(
    entry: Option<&TemplateFn>,
    def: Id<FnDef>,
    kinds: Option<&[RepType]>,
    grid: Option<Grid>,
    symbols: impl IntoIterator<Item = &'a LibCopy<SymbolDef>>,
) -> Option<&'a LibCopy<SymbolDef>> {
    let own = entry.and_then(piece_symbol_copy);
    symbols
        .into_iter()
        .filter_map(|s| {
            let kind = kinds.map_or(Some(0), |k| k.iter().position(|k| *k == s.item.rep_type))?;
            let r = &s.item.fndef;
            let draws: Id<FnDef> = ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid());
            let is_own = own == Some(s.id.as_uuid());
            if draws != def || !is_own && grid.is_some_and(|g| g != s.item.grid) {
                return None;
            }
            let starter = s.library_id.as_uuid() == ew_schema::starter::LIBRARY;
            let key = s.item.meta.key.as_ref().map(|k| k.as_str());
            Some(((!is_own, !starter, kind, key, s.id), s))
        })
        .min_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(_, s)| s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const FN: u128 = 2;
    const OTHER_FN: u128 = 3;
    const STARTER: Uuid = ew_schema::starter::LIBRARY;
    const HIS: Uuid = Uuid::from_u128(0x70);
    const COMPANY: Uuid = Uuid::from_u128(0x71);

    fn copy_of<T>(library: Uuid, item: u128) -> Id<T> {
        ew_ids::v5::lib_copy_id(library, Uuid::from_u128(item))
    }

    /// Symbol `key`, item `item` of `library`, that draws function `def` as `kind` on `grid`.
    fn symbol(
        (library, item): (Uuid, u128),
        key: &str,
        def: u128,
        kind: &str,
        grid: Grid,
    ) -> LibCopy<SymbolDef> {
        let id = Uuid::from_u128(item);
        serde_json::from_value(json!({
            "id": copy_of::<SymbolDef>(library, item),
            "library_id": library,
            "item_id": id,
            "version": "0.1.0",
            "sha256": format!("sha256:{}", "0".repeat(64)),
            "meta": {"key": key},
            "fndef": {"library": STARTER, "item": Uuid::from_u128(def), "version_req": "^0.1"},
            "rep_type": kind,
            "grid": grid,
        }))
        .expect("a symbol copy")
    }

    /// A piece of function [`FN`] that names symbol `own`.
    fn piece(own: Option<(Uuid, u128)>) -> TemplateFn {
        let r = |(library, item): (Uuid, u128)| ew_schema::LibRef {
            library: Id::from_uuid(library),
            item: Id::from_uuid(Uuid::from_u128(item)),
            version_req: "^0.1".into(),
            extra: ew_schema::Extra::new(),
        };
        TemplateFn {
            fndef: r((STARTER, FN)),
            main: true,
            cps: Vec::new(),
            symbol: own.map(r),
            extra: ew_schema::Extra::new(),
        }
    }

    /// A case: its name, the symbol the piece names, the symbols there are, and the key of the one that draws it.
    type Case<'a> = (
        &'a str,
        Option<(Uuid, u128)>,
        Vec<&'a LibCopy<SymbolDef>>,
        Option<&'a str>,
    );

    /// The rule, a row per case: a multi-line page of 4 mm, the symbols there are, and the one that draws the piece.
    #[test]
    fn a_piece_is_drawn_by_its_own_symbol_else_the_starters_else_the_first() {
        let (mm4, other) = (Grid::MM4, Grid::QET_10PX);
        let on = |id, key, grid| symbol(id, key, FN, "multi_line", grid);
        let starter = on((STARTER, 10), "ew.coil", mm4);
        let starter_other = on((STARTER, 11), "ew.coil@other", other);
        let his = on((HIS, 20), "user.coil", mm4);
        let his_other = on((HIS, 20), "user.coil", other);
        let his_fn = symbol((HIS, 20), "user.coil", OTHER_FN, "multi_line", mm4);
        let his_kind = symbol((HIS, 20), "user.coil", FN, "fluid", mm4);
        let company = on((COMPANY, 30), "aa.coil", mm4);
        let named = Some((HIS, 20));
        let rows: [Case; 10] = [
            (
                "its own on the grid",
                named,
                vec![&company, &starter, &his],
                Some("user.coil"),
            ),
            (
                "its own on another grid",
                named,
                vec![&starter, &his_other],
                Some("user.coil"),
            ),
            (
                "its own of another function",
                named,
                vec![&his_fn, &starter],
                Some("ew.coil"),
            ),
            (
                "its own of another kind",
                named,
                vec![&his_kind, &starter],
                Some("ew.coil"),
            ),
            (
                "its own at hand nowhere",
                named,
                vec![&company, &starter],
                Some("ew.coil"),
            ),
            (
                "none named, his held",
                None,
                vec![&his, &starter],
                Some("ew.coil"),
            ),
            (
                "none named, a key before the starter's",
                None,
                vec![&company, &starter],
                Some("ew.coil"),
            ),
            (
                "no starter symbol for the grid",
                None,
                vec![&his, &starter_other, &company],
                Some("aa.coil"),
            ),
            ("none on the grid", None, vec![&starter_other], None),
            ("nothing at hand", named, vec![], None),
        ];
        for (case, own, symbols, expected) in rows {
            let drawn = placed_symbol(
                Some(&piece(own)),
                copy_of(STARTER, FN),
                Some(&[RepType::MultiLine]),
                Some(mm4),
                symbols,
            );
            let key = drawn.and_then(|s| s.item.meta.key.as_ref()).map(|k| k.as_str());
            assert_eq!(key, expected, "{case}");
        }
    }
}
