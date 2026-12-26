// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the window's List columns and Rows of your own forms read of a list page or a legend (doc 09 §3.8): the report
//! block, every column of its report kind with the block's own choice (printed or not, its heading, its width), its
//! caption and legend, and the rows it holds that the model does not. The forms write them back with `fields.set_many`
//! on the block; this module writes nothing. Also the form a new list starts on and the words of a block's columns.

use ew_derive::{PageOrder, PageRef, text_in};
use ew_ids::{Id, Uuid};
use ew_mltext::{LangTag, MlText};
use ew_reports::Registry;
use ew_schema::{ReportBlock, ReportKind, ReportSource};

use super::view::page_uuid;
use crate::Session;

/// One column a list can print.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ListColumn {
    /// The column's key in its report kind (`terminal`).
    pub key: String,
    /// The kind's heading of the column, in the language asked.
    pub label: String,
    /// Whether the block prints it.
    pub shown: bool,
    /// The block's own heading of the column, in the language asked; empty: the kind's.
    pub heading: String,
    /// Its width: the block's, else the kind's weight.
    pub width: u32,
    /// What it holds, for the line under List columns…'s table (doc 13 §3.7): a part's field with its group in Parts and
    /// how many rows of the list lack it, what a quantity is counted from; `None` for a column that says it by its name.
    pub note: Option<crate::Text>,
}

/// A list page's block and what it prints.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ListLook {
    /// The report block.
    pub block: Uuid,
    /// The columns: those the block prints, in its order, then the kind's others; every column of the kind in its
    /// order when the block chooses none.
    pub columns: Vec<ListColumn>,
    /// The caption, in the language asked; empty for none.
    pub caption: String,
    /// The legend, in the language asked; empty for none.
    pub legend: String,
    /// The rows the block holds that the model does not, each its texts by column key, in the language asked.
    pub added: Vec<Vec<(String, String)>>,
    /// Whether the list is a table of contents (which lists the pages and takes no rows of its own).
    pub contents: bool,
}

/// How many data rows of the list of `block` have no value in its column `key`, and how many data rows it has; `None`
/// for a column it lacks.
fn lacking(q: &ew_derive::Q, block: Id<ReportBlock>, key: &str) -> Option<(usize, usize)> {
    let rows = q.get::<ew_reports::BlockRows>(block);
    let at = rows.columns.iter().position(|c| c.key == key)?;
    let data: Vec<_> = rows
        .rows
        .iter()
        .filter(|r| r.kind == ew_reports::RowKind::Data)
        .collect();
    let empty = data
        .iter()
        .filter(|r| matches!(r.cells.get(at), Some(ew_reports::Cell::Empty) | None))
        .count();
    Some((empty, data.len()))
}

impl Session {
    /// How many rows of the list of the report block `block` have no order number, and how many rows it has (doc 13
    /// §3.7: what the order list's button says); `None` for a list without that column.
    pub fn order_numbers_lacking(&self, block: Uuid) -> Option<(usize, usize)> {
        lacking(&self.query(), Id::from_uuid(block), "order_number")
    }

    /// The form a new list of the project starts on (doc 09 §3.8): the set's own frame
    /// (`ew_reports::layout::set_frame`: the frame defaults' `default`, else the frame most drawn pages print on) when it
    /// stands for no starter form; `None`, the starter frame without the grid, for a project on the starter forms or
    /// without drawn pages. A copy made from a starter stands for that starter (`ew_schema::starter::form_stands_for`):
    /// once a first change made the starter forms the project's own (doc 09 §3.9), the list starts on the copy that
    /// stands for the frame without the grid (`ew_derive::starter_form`, the project's own first).
    pub fn new_list_form(&self) -> Option<Uuid> {
        let q = self.query();
        let frame = ew_reports::layout::set_frame(&q)?;
        if ew_schema::starter::form_stands_for(&q.forms().get(frame)?.item).is_none() {
            return Some(frame.as_uuid());
        }
        // The program's own copy is where a list starts without one: `None`, as for a project on the starter forms.
        let plain = ew_derive::starter_form(&q, ew_schema::starter::NOGRID_FRAME)?;
        (q.forms().get(plain)?.library_id.as_uuid() != ew_schema::starter::LIBRARY).then(|| plain.as_uuid())
    }

    /// The forms a page or a report block prints on, each by its name in words in the reader's language (a frame of
    /// the project's own by its paper and the pages it is on): the Form row's choices (doc 09 §3.8), which the window
    /// shows in its language.
    pub fn frame_forms(&self) -> Vec<(Uuid, crate::Text)> {
        super::navigators::libraries::frame_forms(&self.query())
    }

    /// The headings of the columns of the report block `block`'s kind in `lang` (`nl-NL`), by key; empty for a block
    /// without a report kind of this build. The window words a block's printed columns and its own rows by them.
    pub fn report_column_words(&self, block: Uuid, lang: &str) -> Vec<(String, String)> {
        let q = self.query();
        let Some(ReportSource::Kind(kind)) = q.report_blocks().get(Id::from_uuid(block)).map(|b| &b.source)
        else {
            return Vec::new();
        };
        let lang: Option<LangTag> = lang.parse().ok();
        Registry::builtin().get(kind).map_or_else(Vec::new, |def| {
            def.columns()
                .into_iter()
                .map(|c| (c.key.clone(), text_in(&c.label, lang.as_ref()).to_owned()))
                .collect()
        })
    }

    /// The look of the list whose page has the ID `page` (a generated page's, [`page_uuid`]), its texts in `lang`
    /// (`nl-NL`); `None` for another page and a list without a report kind of this build (a user SQL report).
    pub fn list_look(&self, page: Uuid, lang: &str) -> Option<ListLook> {
        let order = self.query().get::<PageOrder>(());
        // A report block's place is a page of its list too.
        let block = order
            .shown_entries()
            .into_iter()
            .find_map(|(e, _)| match e.page {
                PageRef::Generated { block, .. } if page_uuid(e.page) == page => Some(block),
                _ => None,
            })?;
        self.block_look(block.as_uuid(), lang)
    }

    /// The look of the report block `block` (a list's, or a legend's embedded on its page), its texts in `lang`
    /// (`nl-NL`); `None` for no such block and one without a report kind of this build. A block that chooses no columns
    /// prints its kind's: the columns a list of its kind prints (`ReportKindDef::printed`, else every column), the columns
    /// of the kind's box of an embedded block (a legend made before 0.3 prints position, tag, quantity and part number,
    /// doc 09 §2.2), the others unticked, each after the column before it in the kind's order.
    pub fn block_look(&self, block: Uuid, lang: &str) -> Option<ListLook> {
        let q = self.query();
        let block: Id<ReportBlock> = Id::from_uuid(block);
        let b: &ReportBlock = q.report_blocks().get(block)?;
        let ReportSource::Kind(kind) = &b.source else {
            return None;
        };
        let def = Registry::builtin().get(kind)?;
        let defs = def.columns();
        // What a column holds where its heading does not say it all.
        let note = |d: &ew_reports::ColumnDef| -> Option<crate::Text> {
            if let Some(path) = d.part_field {
                let field = ew_derive::part_fields::field(path)?;
                let (lacking, rows) = lacking(&q, block, &d.key)?;
                return Some(text!(
                    "list-column-part-field",
                    ew_derive::part_fields::word_in(field.word),
                    ew_derive::part_fields::word(field.group.word()),
                    lacking.to_string(),
                    rows.to_string()
                ));
            }
            match d.key.as_str() {
                "counted" => Some(text!("list-column-counted")),
                "category" => Some(text!("list-column-category")),
                _ => None,
            }
        };
        let lang: Option<LangTag> = lang.parse().ok();
        let words = |m: &MlText| text_in(m, lang.as_ref()).to_owned();
        // The columns the block prints, its own else its kind's, as `(key, width, heading)`.
        let printed: Vec<(String, u32, MlText)> = if !b.columns.is_empty() {
            b.columns
                .iter()
                .map(|c| (c.key.clone(), c.weight, c.heading.clone()))
                .collect()
        } else if b.embedded.is_some() {
            def.embedded_layout()
                .columns
                .into_iter()
                .map(|(key, weight)| (key, weight, MlText::default()))
                .collect()
        } else if let Some(keys) = def.printed() {
            keys.iter()
                .filter_map(|key| defs.iter().find(|d| d.key == *key))
                .map(|d| (d.key.clone(), d.weight, MlText::default()))
                .collect()
        } else {
            defs.iter()
                .filter(|d| !d.offered)
                .map(|d| (d.key.clone(), d.weight, MlText::default()))
                .collect()
        };
        // A key of an earlier version of the kind is the column it became (`ColumnDef::former`), under the column's key,
        // once, as wide as its former keys together; several keys that became one take its heading. The form writes
        // the new keys back.
        let mut columns: Vec<ListColumn> = Vec::new();
        for (key, width, heading) in &printed {
            let Some(def) = ew_reports::column_of(&defs, key).map(|i| &defs[i]) else {
                continue;
            };
            match columns.iter_mut().find(|c| c.key == def.key) {
                Some(c) => c.width = c.width.saturating_add(*width),
                None => columns.push(ListColumn {
                    key: def.key.clone(),
                    label: words(&def.label),
                    shown: true,
                    heading: if def.key == *key || def.former.len() <= 1 {
                        words(heading)
                    } else {
                        String::new()
                    },
                    width: *width,
                    note: note(def),
                }),
            }
        }
        // A column the block does not print stands after the column before it in the kind's order (the first of the
        // kind's columns listed above it), so that ticked it prints there: an offered column beside the one it goes with.
        for (n, def) in defs.iter().enumerate() {
            if !columns.iter().any(|c| c.key == def.key) {
                let at = (defs[..n].iter().rev())
                    .find_map(|d| columns.iter().position(|c| c.key == d.key))
                    .map_or(0, |i| i + 1);
                columns.insert(
                    at,
                    ListColumn {
                        key: def.key.clone(),
                        label: words(&def.label),
                        shown: false,
                        heading: String::new(),
                        width: def.weight,
                        note: note(def),
                    },
                );
            }
        }
        let added = b
            .added_rows
            .iter()
            .map(|r| {
                defs.iter()
                    .filter_map(|d| d.stored_text(&q, &r.cells).map(|t| (d.key.clone(), words(&t))))
                    .collect()
            })
            .collect();
        Some(ListLook {
            block: block.as_uuid(),
            columns,
            caption: words(&b.caption),
            legend: words(&b.legend),
            added,
            contents: matches!(kind, ReportKind::Toc),
        })
    }
}
