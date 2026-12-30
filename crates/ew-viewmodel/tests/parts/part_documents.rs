// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The documents of a part of one's own (doc 07 §5.15), as a person adds, opens and reads them in the window: a
//! datasheet and a web address on its sheet, opened from the sheet and from its card, what a part takes no file of, and
//! a file that cannot be read. Every document is made here.

use std::path::PathBuf;

use crate::common;

use common::{Tmp, done};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::json;

const ADDRESS: &str = "https://example.invalid/files/manual.pdf";
/// Starts as a PDF does and holds nothing a reader can draw.
const DAMAGED: &[u8] = b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\n%%EOF\n";

/// A terminal of one's own, saved into My parts, on a copy of the sample in the window's mode.
fn own_part(tmp: &Tmp, number: &str) -> ShellModel {
    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    done(&mut s, "parts.new", json!({"start": "terminal"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", number)] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    s
}

fn file(tmp: &Tmp, name: &str, bytes: &[u8]) -> PathBuf {
    let path = tmp.dir().join(name);
    std::fs::write(&path, bytes).expect("written");
    path
}

/// What is said at the foot of the open sheet.
fn foot(s: &ShellModel) -> String {
    (s.parts_place().and_then(|p| p.sheet.as_ref()))
        .and_then(|o| o.foot_message())
        .unwrap_or_default()
}

/// The reader's line, once its jobs are done.
fn reader(s: &mut ShellModel) -> Vec<String> {
    s.wait_jobs();
    common::lines_with(s, "reader ")
}

#[test]
fn a_datasheet_added_to_a_part_of_ones_own_is_read_from_its_sheet_and_its_card() {
    let tmp = Tmp::new("documents-own");
    let mut s = own_part(&tmp, "EX-TB-9");
    let bytes = ew_testdir::blank_pdf(3);
    let datasheet = file(&tmp, "EX-TB-9 datasheet.pdf", &bytes);
    done(&mut s, "parts.document_add", json!({"path": datasheet}));
    done(&mut s, "parts.row", json!({"table": "documents"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "documents[1].url", "value": ADDRESS}),
    );
    done(&mut s, "parts.save", json!({}));
    let lines = common::lines_with(&s, "  document ");
    assert!(
        lines[0].starts_with(r#"  document 1 "EX-TB-9 datasheet" "Document" "PDF, "#),
        "{lines:?}"
    );
    assert_eq!(
        lines[1],
        format!(r#"  document 2 "manual" "Document" "{ADDRESS}""#)
    );

    done(&mut s, "part.document_open", json!({"document": 1}));
    assert_eq!(reader(&mut s), [r#"reader "EX-TB-9 datasheet" page 1 of 3"#]);
    done(&mut s, "document.page", json!({"to": "next"}));
    assert_eq!(reader(&mut s), [r#"reader "EX-TB-9 datasheet" page 2 of 3"#]);
    done(&mut s, "document.page", json!({"page": 99}));
    assert_eq!(reader(&mut s), [r#"reader "EX-TB-9 datasheet" page 3 of 3"#]);
    let bad_page = s.dispatch("document.page", &json!({"page": 0}));
    assert!(
        matches!(&bad_page, Outcome::Failed { message } if message.contains("page")),
        "page 0 must fail naming page: {bad_page:?}"
    );
    let bad_zoom = s.dispatch("document.zoom", &json!({"percent": 0}));
    assert!(
        matches!(&bad_zoom, Outcome::Failed { message } if message.contains("percent")),
        "percent 0 must fail naming percent: {bad_zoom:?}"
    );
    done(&mut s, "document.external", json!({}));
    let copy = s.take_open_request().expect("the system opens a copy");
    assert!(copy.starts_with(tmp.dir()), "{}", copy.display());
    assert_eq!(std::fs::read(&copy).expect("the copy"), bytes);
    assert!(
        std::fs::metadata(&copy)
            .expect("the copy")
            .permissions()
            .readonly()
    );
    done(&mut s, "document.close", json!({}));
    assert!(reader(&mut s).is_empty());

    // From the card, which names the part and the document.
    let part = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("its sheet")
        .sheet
        .copy;
    let card = s.part_card(part).expect("its card");
    let listed: Vec<(usize, &str)> = card
        .card
        .documents
        .iter()
        .map(|d| (d.number, d.title.as_str()))
        .collect();
    assert_eq!(listed, [(1, "EX-TB-9 datasheet"), (2, "manual")]);
    let open = json!({"part": format!("id:{part}"), "document": 2});
    done(&mut s, "part.document_open", open);
    assert_eq!(s.take_address_request().as_deref(), Some(ADDRESS));
    s.shutdown();
}

/// The card of a part only in a library asks for it by its copy's ID, as its "and 1 more" under five documents does:
/// Parts opens the library's part with all of them.
#[test]
fn a_librarys_part_the_project_does_not_hold_opens_in_parts_by_its_copy() {
    let tmp = Tmp::new("documents-library");
    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    done(&mut s, "parts.new", json!({"start": "terminal"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "EX-TB-12")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    for i in 0..6 {
        done(&mut s, "parts.row", json!({"table": "documents"}));
        let url = json!({"field": format!("documents[{i}].url"), "value": format!("{ADDRESS}?{i}")});
        done(&mut s, "parts.field", url);
    }
    done(&mut s, "parts.save", json!({}));
    let part = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("its sheet")
        .sheet
        .copy;
    // Undo takes the part out of the project; My parts keeps it.
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "parts.open", json!({"part": format!("id:{part}")}));
    assert_eq!(common::lines_with(&s, "  document ").len(), 6);
    s.shutdown();
}

#[test]
fn a_damaged_document_says_so_and_leaving_parts_closes_it() {
    let tmp = Tmp::new("documents-damaged");
    let mut s = own_part(&tmp, "EX-TB-7");
    let damaged = file(&tmp, "EX-TB-7.pdf", DAMAGED);
    done(&mut s, "parts.document_add", json!({"path": damaged}));
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "part.document_open", json!({"document": 1}));
    assert_eq!(
        reader(&mut s),
        [r#"reader "EX-TB-7" "This page cannot be shown. Open the document in another program.""#]
    );
    // What opens over the window closes it, so that nothing stands hidden under it.
    done(&mut s, "help.about", json!({}));
    assert!(reader(&mut s).is_empty(), "closed for the dialog");
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "part.document_open", json!({"document": 1}));
    done(&mut s, "parts.back", json!({}));
    assert!(reader(&mut s).is_empty(), "closed with the screen it stood on");
    let turned = s.dispatch("document.page", &json!({"to": "next"}));
    assert!(matches!(turned, Outcome::Refused { .. }), "{turned:?}");
    s.shutdown();
}

#[test]
fn what_a_part_takes_no_file_of_is_said_on_its_sheet() {
    let tmp = Tmp::new("documents-refused");
    let mut s = own_part(&tmp, "EX-TB-8");
    let notes = file(&tmp, "notes.txt", b"no document");
    let added = s.dispatch("parts.document_add", &json!({"path": notes}));
    assert!(matches!(added, Outcome::Failed { .. }), "{added:?}");
    assert_eq!(
        foot(&s),
        "notes.txt is not a PDF, PNG or JPEG file, so it cannot be added."
    );
    // A picture above the pixel limit is refused in plain words in English and Dutch.
    let mut big_png = b"\x89PNG\r\n\x1a\n".to_vec();
    big_png.extend_from_slice(&13u32.to_be_bytes());
    big_png.extend_from_slice(b"IHDR");
    big_png.extend_from_slice(&65535u32.to_be_bytes());
    big_png.extend_from_slice(&65535u32.to_be_bytes());
    big_png.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    let huge = file(&tmp, "huge.png", &big_png);
    let added = s.dispatch("parts.document_add", &json!({"path": huge}));
    assert!(matches!(added, Outcome::Failed { .. }), "{added:?}");
    assert_eq!(
        foot(&s),
        "huge.png is 65\u{a0}535 × 65\u{a0}535 pixels. A picture can be 16\u{a0}777\u{a0}216 pixels in total and 65\u{a0}535 on a side at most. Scale it down and add it again."
    );
    done(&mut s, "view.language", json!({"value": "nl"}));
    assert_eq!(
        foot(&s),
        "huge.png is 65\u{a0}535 × 65\u{a0}535 pixels. Een afbeelding mag ten hoogste 16\u{a0}777\u{a0}216 pixels in totaal en 65\u{a0}535 per zijde zijn. Verklein de afbeelding en voeg deze opnieuw toe."
    );
    done(&mut s, "view.language", json!({"value": "en"}));

    done(&mut s, "parts.row", json!({"table": "documents"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "documents[0].title", "value": "A script"}),
    );
    let _ = s.dispatch(
        "parts.field",
        &json!({"field": "documents[0].url", "value": "file:///run.cmd"}),
    );
    assert_eq!(
        foot(&s),
        "Web address: A web address starts with http:// or https://."
    );
    let opened = s.dispatch("part.document_open", &json!({"document": 1}));
    assert!(matches!(opened, Outcome::Refused { .. }), "{opened:?}");
    assert_eq!(s.take_address_request(), None);
    // A site's name before an `@` opens another site: what to take out is said.
    let spoof = "https://trusted.example@example.invalid/doc.pdf";
    let _ = s.dispatch(
        "parts.field",
        &json!({"field": "documents[0].url", "value": spoof}),
    );
    assert_eq!(
        foot(&s),
        "Web address: A web address here has no user name or password in it."
    );
    let opened = s.dispatch("part.document_open", &json!({"document": 1}));
    assert!(matches!(opened, Outcome::Refused { .. }), "{opened:?}");
    assert_eq!(s.take_address_request(), None);

    // A starter part shows its documents and takes none.
    done(&mut s, "parts.discard", json!({}));
    done(&mut s, "parts.open", json!({"part": "EW-GEN-CON-1"}));
    let added = s.dispatch("parts.document_add", &json!({"path": notes}));
    assert!(matches!(added, Outcome::Refused { .. }), "{added:?}");
    s.shutdown();
}

/// A part's document size in Parts takes the window's decimal mark (doc 16 §12), not the open project's: in Dutch with
/// an English (decimal-point) project open, it still reads with a comma.
#[test]
fn a_document_size_takes_the_windows_decimal_mark_in_parts() {
    let tmp = Tmp::new("documents-decimal");
    let mut s = own_part(&tmp, "EX-TB-10");
    let pdf = file(&tmp, "EX-TB-10.pdf", &ew_testdir::blank_pdf(1));
    done(&mut s, "parts.document_add", json!({"path": pdf}));
    done(&mut s, "view.language", json!({"value": "nl"}));
    let nl = common::lines_with(&s, "  document ");
    assert_eq!(nl, [r#"  document 1 "EX-TB-10" "Document" "PDF, 0,1 MB""#]);
    done(&mut s, "view.language", json!({"value": "en"}));
    let en = common::lines_with(&s, "  document ");
    assert_eq!(en, [r#"  document 1 "EX-TB-10" "Document" "PDF, 0.1 MB""#]);
    s.shutdown();
}

/// A document open beside a part sheet stays open across Save, and closes when the sheet closes (Discard on a new
/// part, or New part's chooser) or when the symbol editor opens (so the reader never covers the Drawing tab).
#[test]
fn the_reader_stays_across_save_and_closes_on_symbol_editor_or_closed_sheet() {
    let tmp = Tmp::new("documents-beneath");
    let mut s = own_part(&tmp, "EX-TB-11");
    let pdf = file(&tmp, "EX-TB-11.pdf", &ew_testdir::blank_pdf(1));
    done(&mut s, "parts.document_add", json!({"path": pdf}));
    done(&mut s, "part.document_open", json!({"document": 1}));
    assert!(!reader(&mut s).is_empty());
    // Save keeps the datasheet open beside the sheet.
    done(
        &mut s,
        "parts.field",
        json!({"field": "description", "value": "Updated beside reader"}),
    );
    done(&mut s, "parts.save", json!({}));
    assert!(!reader(&mut s).is_empty(), "Save keeps the reader open");
    // Opening the symbol editor closes the reader instead of letting it cover the Drawing tab.
    done(&mut s, "parts.new_symbol", json!({}));
    assert!(reader(&mut s).is_empty(), "closed for the symbol editor");
    done(&mut s, "parts.back", json!({"discard": true}));
    // Opening New part's chooser (which clears the sheet) closes the reader.
    done(&mut s, "parts.open", json!({"part": "EX-TB-11"}));
    done(&mut s, "part.document_open", json!({"document": 1}));
    assert!(!reader(&mut s).is_empty());
    done(&mut s, "parts.new", json!({}));
    assert!(reader(&mut s).is_empty(), "closed when New part clears the sheet");
    // Discarding a new part (which closes its sheet) closes the reader.
    done(&mut s, "parts.new", json!({"start": "terminal"}));
    done(&mut s, "parts.document_add", json!({"path": pdf}));
    done(&mut s, "part.document_open", json!({"document": 1}));
    assert!(!reader(&mut s).is_empty());
    done(&mut s, "parts.discard", json!({}));
    assert!(
        reader(&mut s).is_empty(),
        "closed when Discard closes a new sheet"
    );
    s.shutdown();
}

/// An older part already saved with a user name in its web address still opens cleanly, shows its row, refuses Open
/// with the sentence in both languages, refuses Save with a field message until corrected, and saves and opens once
/// corrected.
#[test]
fn an_older_part_with_a_user_in_its_web_address_opens_refuses_open_and_can_be_corrected() {
    let tmp = Tmp::new("documents-legacy-user");
    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    common::import_parts(
        &mut s,
        &tmp,
        "EX-LEG-1,Example,EX-LEG-1,terminal,,Legacy terminal,piece,,,,,,,,,,,\n",
    );
    done(&mut s, "parts.open", json!({"part": "EX-LEG-1"}));
    done(&mut s, "parts.row", json!({"table": "documents"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "documents[0].url", "value": "https://example.invalid/old.pdf"}),
    );
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "file.save", json!({}));
    s.shutdown();

    // Rewrite the saved project part on disk to simulate an older file carrying user:password@.
    let legacy = "https://user:password@example.invalid/secret.pdf";
    let parts_dir = tmp.sample_copy().join("lib").join("parts");
    let mut rewritten = false;
    for entry in std::fs::read_dir(&parts_dir).expect("parts dir") {
        let path = entry.expect("entry").path();
        let text = std::fs::read_to_string(&path).expect("part json");
        if text.contains("EX-LEG-1") {
            let replaced = text.replace("https://example.invalid/old.pdf", legacy);
            assert_ne!(replaced, text);
            std::fs::write(&path, replaced).expect("rewritten");
            rewritten = true;
        }
    }
    assert!(rewritten, "EX-LEG-1 file found and rewritten");

    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    done(&mut s, "parts.open", json!({"part": "EX-LEG-1"}));
    let lines = common::lines_with(&s, "  document ");
    assert_eq!(lines, [format!(r#"  document 1 "old" "Document" "{legacy}""#)]);

    // Open is refused in English and Dutch with the user/password sentence.
    let Outcome::Refused { reason } = s.dispatch("part.document_open", &json!({"document": 1})) else {
        panic!("expected Open to be refused");
    };
    assert_eq!(
        ew_viewmodel::strings::render(&reason),
        "A web address here has no user name or password in it."
    );
    assert_eq!(s.take_address_request(), None);
    done(&mut s, "view.language", json!({"value": "nl"}));
    let Outcome::Refused { reason } = s.dispatch("part.document_open", &json!({"document": 1})) else {
        panic!("expected Open to be refused in Dutch");
    };
    assert_eq!(
        ew_viewmodel::strings::render(&reason),
        "Een webadres bevat hier geen gebruikersnaam of wachtwoord."
    );
    done(&mut s, "view.language", json!({"value": "en"}));

    // Saving another edit without fixing the legacy address reports the row's Web address field cleanly.
    done(
        &mut s,
        "parts.field",
        json!({"field": "description", "value": "Updated legacy"}),
    );
    let saved = s.dispatch("parts.save", &json!({}));
    assert!(!matches!(saved, Outcome::Done), "{saved:?}");
    assert_eq!(foot(&s), "A web address here has no user name or password in it.");

    // Correcting the address lets Save and Open succeed.
    let clean = "https://example.invalid/clean.pdf";
    done(
        &mut s,
        "parts.field",
        json!({"field": "documents[0].url", "value": clean}),
    );
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "part.document_open", json!({"document": 1}));
    assert_eq!(s.take_address_request().as_deref(), Some(clean));
    s.shutdown();
}
