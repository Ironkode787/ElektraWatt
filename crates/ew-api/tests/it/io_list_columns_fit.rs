// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! An I/O list block on the form of the sample's PLC overview prints every CPU tag and part number whole: a
//! column whose text would be cut takes room from the columns that print smaller than their room, down to the smallest
//! size (doc 09 §7 item 5).

use crate::common;

use ew_api::AnyCommand;
use ew_api::output::page_layer;
use ew_derive::PageOrder;
use ew_dl::Layer;
use ew_scene::page::PageFinding;
use ew_scene::table::TableFinding;
use ew_schema::{ReportKind, ReportSource};
use serde_json::json;

/// The I/O list's columns of the CPU tag and of the part number (`ew_reports`' `io_list` columns).
const CPU_AND_PART: [usize; 2] = [1, 6];

#[test]
fn an_io_list_on_the_plc_overviews_form_cuts_no_cpu_tag_or_part_number() {
    let mut s = common::sample();
    let form = {
        let q = s.query();
        q.report_blocks()
            .iter()
            .find(|(_, b)| b.source == ReportSource::Kind(ReportKind::PlcOverview))
            .map(|(_, b)| b.form)
            .expect("the PLC overview's block")
    };
    let cmd = AnyCommand {
        name: "report_block.create".into(),
        params: json!({"source": {"kind": "io_list"}, "form": form, "first_folio": 950, "title": "I/O List {n}"}),
    };
    let preview = s.preview(&cmd).expect("the block");
    s.commit(preview).expect("committed");
    let q = s.query();
    let order = q.get::<PageOrder>(());
    let pages: Vec<_> = order
        .entries
        .iter()
        .filter(|e| e.folio == "950" || e.folio.starts_with("950."))
        .collect();
    assert!(!pages.is_empty());
    for e in pages {
        let layer = page_layer(&q, e.page, Layer::Tables);
        let cut: Vec<&PageFinding> = layer
            .findings
            .iter()
            .filter(|f| {
                matches!(f, PageFinding::Table(TableFinding::Overflow { column, .. })
                    if CPU_AND_PART.contains(column))
            })
            .collect();
        assert!(cut.is_empty(), "folio {}: {cut:?}", e.folio);
    }
}

#[test]
fn dutch_io_list_keeps_english_page_count_and_breaks_no_tag_or_part() {
    let run = |dutch: bool| -> (usize, Vec<String>, Vec<String>) {
        let mut s = common::sample();
        if dutch {
            common::run_cmd(
                &mut s,
                "project.settings.set",
                json!({ "member": "languages", "value": {"source": "nl-NL", "date": "dd_mm_yyyy", "decimal_separator": "comma"} }),
            );
        }
        let form = {
            let q = s.query();
            q.report_blocks()
                .iter()
                .find(|(_, b)| b.source == ReportSource::Kind(ReportKind::PlcOverview))
                .map(|(_, b)| b.form)
                .expect("the PLC overview's block")
        };
        let cmd = AnyCommand {
            name: "report_block.create".into(),
            params: json!({"source": {"kind": "io_list"}, "form": form, "first_folio": 950, "title": "I/O List {n}"}),
        };
        let preview = s.preview(&cmd).expect("the block");
        s.commit(preview).expect("committed");
        let q = s.query();
        let order = q.get::<PageOrder>(());
        let pages: Vec<_> = order
            .entries
            .iter()
            .filter(|e| e.folio == "950" || e.folio.starts_with("950."))
            .collect();
        let mut overflows = Vec::new();
        let mut widths = Vec::new();
        for e in &pages {
            let layer = page_layer(&q, e.page, Layer::Tables);
            for f in &layer.findings {
                if let PageFinding::Table(TableFinding::Overflow {
                    row, column, text, ..
                }) = f
                    && row.is_some()
                {
                    overflows.push(format!("folio {} row {row:?} col {column}: {text:?}", e.folio));
                }
            }
            if let ew_derive::PageRef::Generated { block, index } = e.page {
                let lm = q.get::<ew_reports::lines::ListMeasureQ>(block);
                let set = q.get::<ew_reports::BlockRows>(block);
                let bp = q.get::<ew_reports::BlockPages>((block, 0));
                if let Some(p) = bp.get(index as usize) {
                    let form_obj = q.forms().get(form).expect("form");
                    let tb = form_obj.item.title_block.and_then(|t| q.forms().get(t));
                    let area = form_obj
                        .item
                        .list_area(tb.as_ref().map(|t| &t.item), false, false);
                    let sheet = ew_scene::forms::SheetMap::of(&form_obj.item);
                    let edges = lm
                        .table
                        .edges(p.rows.start as usize..p.rows.end as usize, &area, sheet);
                    let (rows, _) =
                        lm.table
                            .page(&[], p.rows.start as usize..p.rows.end as usize, &[], &area, sheet);
                    let lines = lm.page_lines(&set, index as usize, p.rows.clone());
                    let cont = rows
                        .iter()
                        .filter(|r| r.kind == ew_scene::table::TableRowKind::Continuation)
                        .count();
                    widths.push(format!(
                        "--- folio {} rows={:?} printed_rows={} cont={} lines={lines} size_nm={}",
                        e.folio,
                        p.rows,
                        rows.len(),
                        cont,
                        lm.table.size().0
                    ));
                    if index == 0 {
                        for c in 0..lm.table.columns().len() {
                            let w_mm = (edges[c + 1].0 - edges[c].0) as f64 / 1e6;
                            let col = &set.columns[c];
                            widths.push(format!(
                                "{c:2} {:15} hdr={:?} w={w_mm:5.1}mm",
                                col.key,
                                lm.table.columns()[c].header
                            ));
                        }
                    }
                    for r in &rows {
                        if r.kind == ew_scene::table::TableRowKind::Continuation {
                            let non_empty: Vec<_> = r
                                .cells
                                .iter()
                                .enumerate()
                                .filter(|(_, s)| !s.is_empty())
                                .map(|(c, s)| format!("{}={s:?}", set.columns[c].key))
                                .collect();
                            widths.push(format!("  cont: {}", non_empty.join(", ")));
                        }
                    }
                }
            }
        }
        (pages.len(), overflows, widths)
    };
    let (en_pages, en_over, en_w) = run(false);
    let (nl_pages, nl_over, nl_w) = run(true);
    let en_info = format!(
        "EN pages={en_pages}\n  over={en_over:?}\n  {}\n",
        en_w.join("\n  ")
    );
    let nl_info = format!(
        "NL pages={nl_pages}\n  over={nl_over:?}\n  {}\n",
        nl_w.join("\n  ")
    );
    let broken_token = nl_w.iter().any(|line| {
        line.starts_with("  cont:")
            && (line.contains("cpu=")
                || line.contains("module=")
                || line.contains("part=")
                || line.contains("target="))
    });
    assert!(
        nl_pages <= en_pages && nl_over.is_empty() && !broken_token,
        "\n{en_info}{nl_info}"
    );
}
