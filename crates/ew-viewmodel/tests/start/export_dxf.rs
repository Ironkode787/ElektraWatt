// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Output ▸ Export DXF… (`file.export_dxf`, doc 09 §4.9): the DXF set of the open project as a job, written
//! into a folder as a whole, one file per page of the page order and the pictures they name, the toast saying so in
//! words; a folder that holds other files is refused before the job starts and left as it was, and an earlier set is
//! replaced only when the step is confirmed.

use std::collections::BTreeSet;
use std::path::Path;

use crate::common::{Tmp, done, tables};
use ew_api::file::FILE_SET_MARK;
use ew_api::output::PageSelection;
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use ew_viewmodel::strings;
use serde_json::json;

fn path_text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn names(dir: &Path) -> BTreeSet<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn the_dxf_set_goes_into_its_folder_and_a_folder_of_other_files_is_refused() {
    let tmp = Tmp::new("export-dxf");
    let mut s = tmp.sample_shell("101");
    let dir = tmp.0.join("set");
    done(&mut s, "file.export_dxf", json!({"dir": path_text(&dir)}));
    // One file per page of the page order, by the name the export gives a page, and the set's mark.
    let order: BTreeSet<String> = {
        let session = ew_api::Session::open_read_only(Path::new(crate::common::SAMPLE), "test")
            .expect("the sample opens")
            .0;
        let options = ew_api::output::ExportOptions {
            pages: PageSelection::All,
            ..Default::default()
        };
        session
            .export_pages(&options)
            .expect("the pages")
            .pages
            .iter()
            .map(|p| ew_api::output::dxf_file_name(&p.label))
            .chain([FILE_SET_MARK.to_owned()])
            .collect()
    };
    assert_eq!(names(&dir), order);
    let toast = s.toast().expect("a toast").text.clone();
    // The set's folder whole, and that it holds one file per page.
    let start = format!("Exported the DXF set, one file per page, to {}: ", dir.display());
    assert!(toast.starts_with(&start), "{toast}");
    assert!(
        s.describe()
            .contains("item file.export_dxf \"Export DXF…\" enabled"),
        "in the Output menu beside Export PDF"
    );
    // Again into the same folder: a script must confirm, as the window asks, and nothing goes before it does.
    let page = dir.join(order.iter().find(|n| n.ends_with(".dxf")).expect("a page file"));
    std::fs::write(&page, b"edited in a CAD program").unwrap();
    let Outcome::Failed { message } = s.dispatch("file.export_dxf", &json!({"dir": path_text(&dir)})) else {
        panic!("an earlier set is replaced only when confirmed");
    };
    assert_eq!(
        message,
        "The folder holds an earlier DXF set, which the export replaces and undo does not bring back: the step needs \
         \"confirm\": true."
    );
    assert_eq!(std::fs::read(&page).unwrap(), b"edited in a CAD program");
    // Confirmed: the set replaces itself, and the toast says so.
    done(
        &mut s,
        "file.export_dxf",
        json!({"dir": path_text(&dir), "confirm": true}),
    );
    assert_ne!(std::fs::read(&page).unwrap(), b"edited in a CAD program");
    assert_eq!(names(&dir), order);
    assert!(
        s.toast()
            .expect("a toast")
            .text
            .starts_with("Earlier files of these names replaced. ")
    );

    // A folder of the person's own pictures (a file type a DXF set holds too): refused in words, nothing in it changes.
    let mine = tmp.0.join("mine");
    std::fs::create_dir_all(&mine).unwrap();
    std::fs::write(mine.join("shot.png"), b"mine").unwrap();
    // The refusal names the file that is in the way (it said "files" alone).
    let Outcome::Refused { reason } = s.dispatch("file.export_dxf", &json!({"dir": path_text(&mine)})) else {
        panic!("a folder of other files is refused");
    };
    assert_eq!(names(&mine), BTreeSet::from(["shot.png".to_owned()]));
    assert_eq!(std::fs::read(mine.join("shot.png")).unwrap(), b"mine");
    assert_eq!(
        strings::render(&reason),
        "The folder holds “shot.png”, which no earlier DXF export wrote there; choose an empty folder or one an \
         earlier DXF export wrote"
    );
    assert!(strings::set_locale("nl"));
    let dutch = strings::render(&reason);
    assert!(strings::set_locale("en"));
    assert_eq!(
        dutch,
        "De map bevat “shot.png”, dat geen eerdere DXF-export daar schreef; kies een lege map of een map die een \
         eerdere DXF-export schreef"
    );
    s.shutdown();
}

/// A picture whose art runs past its box, which a DXF cannot clip.
const PAST_ITS_BOX: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 10"><path fill="#123456" d="M30 0H60V10H30Z"/></svg>"##;
const PAST_ITS_BOX_HASH: &str = "sha256:d586dcbaf9aac72a954f24365a6933a85e505fffa87f5407cf3b05de448ac712";

/// The export's end names the pages with shapes drawn whole, once each, in the window's language: such a logo is on so
/// many pages that the toast names the first of them and the notifications' list every one; an export without such shapes
/// says nothing of them.
#[test]
fn the_end_of_the_export_names_the_pages_drawn_whole() {
    let tmp = Tmp::new("export-dxf-whole");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    // What the export says beside its end, which stays the newest toast: what the toast shows, and the list.
    let export = |s: &mut ShellModel| {
        let before = s.notifications().entries().next().map_or(0, |n| n.serial);
        let dir = path_text(&tmp.0.join("set"));
        done(s, "file.export_dxf", json!({"dir": dir, "confirm": true}));
        let mut said = s.notifications().entries().take_while(|n| n.serial > before);
        assert!(said.next().expect("the end").text.contains(&dir));
        said.map(|n| (n.shown().to_owned(), n.text.clone()))
            .collect::<Vec<_>>()
    };
    let logo = |s: &mut ShellModel, svg: &str| {
        let params = json!({"logo": ew_api::base64_encode(svg.as_bytes())});
        done(
            s,
            "command.run",
            json!({"cmd": "project.company.set", "params": params}),
        );
    };
    let picture = |s: &mut ShellModel, folio: &str| {
        done(s, "page.goto", json!({"folio": folio}));
        let page = tables(s).page.to_string();
        let kind = json!({"image": {"asset": PAST_ITS_BOX_HASH, "rect": [[0, 0], [40_000_000, 10_000_000]]}});
        done(
            s,
            "command.run",
            json!({"cmd": "item.place", "params": {"page": page, "kind": kind}}),
        );
    };
    assert_eq!(export(&mut s), []);

    logo(&mut s, PAST_ITS_BOX);
    let [(toast, list)] = <[_; 1]>::try_from(export(&mut s)).expect("said once");
    let said = " have shapes that a DXF cannot clip or make transparent. They are drawn whole and opaque.";
    let named = toast.strip_suffix(said).expect("the pages, then what they are");
    let (first, more) = named
        .split_once(" and ")
        .expect("the first pages and how many more");
    assert!(more.ends_with(" more"), "{toast}");
    assert!(
        list.starts_with(first) && list.ends_with(said) && !list.contains(" more"),
        "{list}"
    );

    // The logo off again, its picture on one page, then on a second.
    logo(&mut s, "");
    picture(&mut s, "101");
    let one =
        "Page 101 has shapes that a DXF cannot clip or make transparent. They are drawn whole and opaque.";
    assert_eq!(export(&mut s), [(one.to_owned(), one.to_owned())]);
    picture(&mut s, "102");
    done(&mut s, "view.language", json!({"value": "nl"}));
    let two = "Pagina's 101, 102 hebben vormen die een DXF niet kan afsnijden of doorzichtig maken. Ze zijn heel en \
               dekkend getekend.";
    assert_eq!(export(&mut s), [(two.to_owned(), two.to_owned())]);
    s.shutdown();
}
