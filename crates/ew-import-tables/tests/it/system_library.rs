// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! L1-5: every starter document under `content/` carries [`starter::LIBRARY`] as its `library_id`, with
//! `item_id = v5(starter::LIBRARY, meta.key)`, and a part of the tables refers to it by that ID. Here, not in
//! `ew-schema`, a permissive crate whose own tests do not read files outside the crate.

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use ew_schema::{LibDocument, starter};

/// The JSON documents of one starter content directory, sorted by file name.
fn documents(dir: &str) -> Vec<(PathBuf, serde_json::Value)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(dir);
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("{}: {e}", root.display()))
        .map(|entry| entry.expect("directory entry").path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|p| {
            let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            let doc = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            (p, doc)
        })
        .collect()
}

/// Every starter document has the ID its key gives, one key each: a symbol of a function's key would share its ID.
#[test]
fn system_library_is_the_library_id_of_every_starter_document() {
    let mut keys = BTreeSet::new();
    for dir in ["symbols", "symbols/qet10", "fndefs", "forms"] {
        let docs = documents(dir);
        assert!(!docs.is_empty(), "content/{dir} holds no starter documents");
        for (path, doc) in docs {
            let name = path.display();
            assert_eq!(
                doc["library_id"].as_str(),
                Some(starter::LIBRARY.to_string().as_str()),
                "{name}: library_id"
            );
            let key = doc["meta"]["key"]
                .as_str()
                .unwrap_or_else(|| panic!("{name}: no meta.key"));
            let item = ew_ids::Uuid::new_v5(&starter::LIBRARY, key.as_bytes());
            assert_eq!(
                doc["item_id"].as_str(),
                Some(item.to_string().as_str()),
                "{name}: item_id"
            );
            assert!(keys.insert(key.to_owned()), "{name}: the key {key} is taken");
        }
    }
}

/// A function of a part refers to the starter definition the table names, by its ID, a version of its own kind and
/// its key.
#[test]
fn a_function_of_a_part_refers_to_its_starter_definition() {
    let b = common::run(&[
        (
            "parts.csv",
            "key,manufacturer,part_number,kind\nP1,ACME,N1,device\n",
        ),
        (
            "part_templates.csv",
            "key,part,n,fndef,main,cps\nP1:t0,P1,0,ew.fn.coil,true,\n",
        ),
    ]);
    common::assert_clean(&b);
    let part = (b.lib.iter())
        .find_map(|d| match d {
            LibDocument::Part(p) => Some(&p.item),
            _ => None,
        })
        .expect("the part");
    let r = &part.function_template[0].fndef;
    assert_eq!(r.library.as_uuid(), starter::LIBRARY);
    assert_eq!(
        r.item.as_uuid(),
        ew_ids::Uuid::new_v5(&starter::LIBRARY, b"ew.fn.coil")
    );
    assert_eq!(r.version_req, "^0.1");
    assert_eq!(r.extra["key"], "ew.fn.coil");
}
