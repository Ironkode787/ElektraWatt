// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The three-way merge core (doc 05 §11.2, §11.3; ADR-0012 decisions 2 to 4).
//!
//! - **One record** ([`merge_record`]): the core that the merge driver, the conflict-marker loader and the
//!   external-change apply all call, on `serde_json::Value`. By the record table of doc 05 §11.2: a record on one side
//!   only is kept; a record deleted on one side and unchanged on the other is deleted; deleted on one side and modified
//!   on the other, the modified side is kept with a delete/modify conflict; on both sides, the record merges per
//!   top-level member, with an empty base when it was added on both.
//! - **One member** merges as one value (`atomic`: the side that changed it wins, both changed it differently is a
//!   conflict that keeps ours) unless `ew-schema`'s [`MERGE_STRATEGIES`] names its path and the member exists at the
//!   base: `object` (member by member, each atomic unless listed), `keyed` (a map by the key member, each element
//!   atomic), `kept` (as `keyed`, without a conflict: an element the sides changed differently is left out), `set` and
//!   `max`; a strategy settles a member that both sides changed, the side that changed it alone
//!   winning as for an atomic one. A member above a listed path merges as an `object`. A record of a kind this reader
//!   does not implement merges as a whole.
//! - **Conflict records**: one per target, `{"$k":"conflict","id":<target id>,"kind":<target $k>,"base":…,
//!   "ours":…,"theirs":…}`, holding only the conflicting members as partial objects, `"deleted"` for a deleted side.
//!   A conflict inside a keyed list holds the whole list: ours as merged, theirs as merged with theirs' elements.
//! - **One file** ([`merge_file`]): a record file per `($k, id)`, a library document as one record whose conflict is a
//!   top-level `$conflict` member holding theirs' document, and `manifest.json` by doc 05 §11.3. The three inputs are
//!   read under the loader's [`Limits`]; an older side is migrated with the chain the caller passes ([`MIGRATIONS`]
//!   in production); a side that does not read (a broken line, a limit, a failed step), or that is newer than this
//!   reader (its format, or a record's `$v` above its kind's), keeps the other side and adds the file-level conflict
//!   `{"$k":"conflict","id":v5(NS_CONFLICT, path),"kind":"file","path":…,"side":…,"lines":[…]}` with its lines
//!   verbatim. A base that is not empty but does not read follows the no-base rule. A record a side holds unchanged
//!   is written as that side's own line.
//!
//! [`MIGRATIONS`]: crate::MIGRATIONS

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use ew_ids::v5::conflict_file_id;
use ew_schema::{
    ConflictBody, ConflictSide, Date, FORMAT, Kind, KindStatus, LibDocument, MERGE_STRATEGIES, MergeOrder,
    MergeStrategy, Record,
};
use serde_json::{Map, Value};

use crate::limits::Limits;
use crate::line::{jsonl_file, lib_document_text, pretty, record_line};
use crate::manifest::{FileHash, MAX_GENERATION, Manifest};
use crate::migrate::{Migration, Migrations};
use crate::order::LineKey;
use crate::path::{PathClass, classify};
use crate::read::{exceeds_depth, parse_document, parse_line, rehash_migrated_copy};
use crate::version;

/// One side of a file merge ([`merge_file`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MergeSide<'a> {
    /// The file's bytes; empty for a side without the file (git's ancestor of a file added on both sides).
    pub bytes: &'a [u8],
    /// The format of the side's project, its manifest's `format` ([`FORMAT`] for a current side). `manifest.json`
    /// states its own format, so this one is not used for it.
    pub format: &'a str,
}

impl<'a> MergeSide<'a> {
    /// A side of this reader's format.
    pub fn current(bytes: &'a [u8]) -> MergeSide<'a> {
        MergeSide {
            bytes,
            format: FORMAT,
        }
    }
}

/// The merge of one file ([`merge_file`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FileMerge {
    /// The merged file.
    pub bytes: Vec<u8>,
    /// The conflict records written (record-level and file-level, or a library document's `$conflict`); for a
    /// manifest or a file of another class, 1 when the sides could not be merged; 1 when ours is kept as it is
    /// because the merged file would pass a reader limit. 0 is a clean merge.
    pub conflicts: usize,
}

/// The merge of one record ([`merge_record`]).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct RecordMerge {
    /// The merged record; `None` when it is deleted.
    pub merged: Option<Value>,
    /// Its conflict record, when the sides conflict. A `Value` holds its members sorted; [`merge_file`] writes them in
    /// The order.
    pub conflict: Option<Value>,
}

/// The member a save writes with the hash of the manifest it replaced (`ew-store`'s `BASE_MEMBER`): a merged
/// manifest has none (doc 05 §11.3).
const BASE: &str = "base";

/// A conflicting member: its path from the record, and its value on each side (`None`: absent).
struct Conflict {
    path: Vec<String>,
    base: Option<Value>,
    ours: Option<Value>,
    theirs: Option<Value>,
}

#[derive(Clone, Copy)]
enum Who {
    Ours,
    Theirs,
}

/// Merges one record three-way (doc 05 §11.2): `base`, `ours` and `theirs` are the record's
/// values under one `($k, id)` key, `None` where a side does not hold it. The values are read and current already
/// (the loader's limits, the migration chain); [`merge_file`] reads a file's records so.
///
/// ```
/// use ew_format::merge_record;
/// use serde_json::json;
///
/// let base = json!({"$k":"connection","id":"5e07c3b9-1a4d-7f82-a6c3-90d8e2b71f4c","overrides":{"csa":"1.5"}});
/// let ours = json!({"$k":"connection","id":"5e07c3b9-1a4d-7f82-a6c3-90d8e2b71f4c","overrides":{"csa":"1.5","colour":["BU"]}});
/// let theirs = json!({"$k":"connection","id":"5e07c3b9-1a4d-7f82-a6c3-90d8e2b71f4c","overrides":{"csa":"2.5"}});
/// let merged = merge_record(Some(&base), Some(&ours), Some(&theirs));
/// assert_eq!(merged.conflict, None);
/// assert_eq!(merged.merged.unwrap()["overrides"], json!({"csa":"2.5","colour":["BU"]}));
/// ```
pub fn merge_record(base: Option<&Value>, ours: Option<&Value>, theirs: Option<&Value>) -> RecordMerge {
    match (ours, theirs) {
        (None, None) => RecordMerge::default(),
        (Some(a), None) => one_sided(base, a, Who::Theirs),
        (None, Some(b)) => one_sided(base, b, Who::Ours),
        (Some(a), Some(b)) if a == b => RecordMerge {
            merged: Some(a.clone()),
            conflict: None,
        },
        (Some(a), Some(b)) => both_sides(base, a, b),
    }
}

/// A record that one side holds and the other (`deleted`) does not.
fn one_sided(base: Option<&Value>, kept: &Value, deleted: Who) -> RecordMerge {
    let Some(o) = base else {
        return RecordMerge {
            merged: Some(kept.clone()),
            conflict: None,
        };
    };
    // Delete/modify: the modified side stays, and the conflict holds the members it changed. Places the program alone
    // kept are no change to ask about: the record is deleted.
    let names: BTreeSet<&String> = members(Some(o))
        .chain(members(Some(kept)))
        .filter(|name| o.get(name.as_str()) != kept.get(name.as_str()) && !never_asked(kept, name))
        .collect();
    if names.is_empty() {
        return RecordMerge::default();
    }
    let pick = |v: &Value| {
        let mut out = Map::new();
        for name in &names {
            if let Some(value) = v.get(name.as_str()) {
                out.insert((*name).clone(), value.clone());
            }
        }
        Value::Object(out)
    };
    let gone = Value::from("deleted");
    let (ours, theirs) = match deleted {
        Who::Ours => (gone, pick(kept)),
        Who::Theirs => (pick(kept), gone),
    };
    RecordMerge {
        merged: Some(kept.clone()),
        conflict: Some(conflict_record(kept, pick(o), ours, theirs)),
    }
}

/// The member names of an object value (none for anything else).
fn members(value: Option<&Value>) -> impl Iterator<Item = &String> {
    value
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|m| m.keys())
}

/// One record by the no-base rule, for a base that is not empty but does not read: equal on
/// both sides it is kept; different, ours is kept with a conflict of every top-level member that differs; on one side
/// only, it is kept with a conflict whose other side is `"deleted"`, since the other side may have deleted it. The
/// base of such a conflict is empty.
pub(crate) fn no_base(ours: Option<&Value>, theirs: Option<&Value>) -> RecordMerge {
    let (kept, other) = match (ours, theirs) {
        (None, None) => return RecordMerge::default(),
        (Some(a), Some(b)) if a == b => {
            return RecordMerge {
                merged: Some(a.clone()),
                conflict: None,
            };
        }
        (Some(a), b) => (a, b),
        (None, Some(b)) => (b, None),
    };
    let names: BTreeSet<&String> = members(Some(kept))
        .chain(members(other))
        .filter(|name| *name != "$k" && *name != "id" && !never_asked(kept, name))
        .filter(|name| kept.get(name.as_str()) != other.and_then(|o| o.get(name.as_str())))
        .collect();
    let pick = |v: &Value| {
        let mut out = Map::new();
        for name in &names {
            if let Some(value) = v.get(name.as_str()) {
                out.insert((*name).clone(), value.clone());
            }
        }
        Value::Object(out)
    };
    if names.is_empty() && other.is_some() {
        return RecordMerge {
            merged: Some(kept.clone()),
            conflict: None,
        };
    }
    let gone = Value::from("deleted");
    let (a, b) = match (ours, other) {
        (Some(_), Some(b)) => (pick(kept), pick(b)),
        (Some(_), None) => (pick(kept), gone),
        (None, _) => (gone, pick(kept)),
    };
    RecordMerge {
        merged: Some(kept.clone()),
        conflict: Some(conflict_record(kept, Value::Object(Map::new()), a, b)),
    }
}

/// A record both sides hold, differently.
fn both_sides(base: Option<&Value>, a: &Value, b: &Value) -> RecordMerge {
    let kind = a
        .get("$k")
        .and_then(Value::as_str)
        .and_then(Kind::from_name)
        // A conflict record merges as a whole, as it did while its kind was reserved.
        .filter(|k| k.status() == KindStatus::Implemented && *k != Kind::Conflict);
    let mut conflicts = Vec::new();
    let merged = match (kind, a.as_object(), b.as_object()) {
        (Some(kind), Some(am), Some(bm)) => {
            let om = base.and_then(Value::as_object);
            let names: BTreeSet<&String> = members(base).chain(am.keys()).chain(bm.keys()).collect();
            let mut out = Map::new();
            for name in names {
                // The key members are equal on both sides.
                let merged = if name == "$k" || name == "id" {
                    am.get(name).cloned()
                } else {
                    merge_value(
                        kind,
                        std::slice::from_ref(name),
                        om.and_then(|m| m.get(name)),
                        am.get(name),
                        bm.get(name),
                        &mut conflicts,
                    )
                };
                if let Some(value) = merged {
                    out.insert(name.clone(), value);
                }
            }
            Value::Object(out)
        }
        // A kind this reader does not implement merges as a whole record.
        _ => {
            if base == Some(a) {
                b.clone()
            } else if base == Some(b) {
                a.clone()
            } else {
                conflicts.push(Conflict {
                    path: Vec::new(),
                    base: base.cloned(),
                    ours: Some(a.clone()),
                    theirs: Some(b.clone()),
                });
                a.clone()
            }
        }
    };
    let conflict = (!conflicts.is_empty()).then(|| {
        let side = |pick: fn(&Conflict) -> Option<&Value>| {
            let mut out = Map::new();
            for c in &conflicts {
                insert_at(&mut out, &c.path, pick(c));
            }
            Value::Object(out)
        };
        conflict_record(
            a,
            side(|c| c.base.as_ref()),
            side(|c| c.ours.as_ref()),
            side(|c| c.theirs.as_ref()),
        )
    });
    RecordMerge {
        merged: Some(merged),
        conflict,
    }
}

/// `value` at `path` in the partial object `out`, its parents created; nothing at the leaf when `value` is absent.
/// An empty path stands for the whole record.
fn insert_at(out: &mut Map<String, Value>, path: &[String], value: Option<&Value>) {
    let Some((leaf, parents)) = path.split_last() else {
        if let Some(Value::Object(whole)) = value {
            out.extend(whole.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        return;
    };
    let mut at = out;
    for name in parents {
        let entry = at
            .entry(name.clone())
            .or_insert_with(|| Value::Object(Map::new()));
        let Value::Object(next) = entry else {
            return;
        };
        at = next;
    }
    if let Some(value) = value {
        at.insert(leaf.clone(), value.clone());
    }
}

/// The conflict record of `target`.
fn conflict_record(target: &Value, base: Value, ours: Value, theirs: Value) -> Value {
    let mut out = Map::new();
    out.insert("$k".to_owned(), Value::from("conflict"));
    out.insert("id".to_owned(), target.get("id").cloned().unwrap_or(Value::Null));
    out.insert(
        "kind".to_owned(),
        target.get("$k").cloned().unwrap_or(Value::Null),
    );
    out.insert("base".to_owned(), base);
    out.insert("ours".to_owned(), ours);
    out.insert("theirs".to_owned(), theirs);
    Value::Object(out)
}

/// The strategy of the member at `path` of a `kind` record: its row of [`MERGE_STRATEGIES`], else
/// [`MergeStrategy::Object`] when a row lies below it, else none (atomic).
fn strategy_at(kind: Kind, path: &[String]) -> Option<MergeStrategy> {
    let dotted = path.join(".");
    let rows = || MERGE_STRATEGIES.iter().filter(move |r| r.kind == kind);
    if let Some(row) = rows().find(|r| r.path == dotted) {
        return Some(row.strategy);
    }
    rows()
        .any(|r| {
            r.path
                .strip_prefix(dotted.as_str())
                .is_some_and(|rest| rest.starts_with('.'))
        })
        .then_some(MergeStrategy::Object)
}

/// One member three-way, its conflicts pushed to `out`; ours where the sides conflict.
fn merge_value(
    kind: Kind,
    path: &[String],
    o: Option<&Value>,
    a: Option<&Value>,
    b: Option<&Value>,
    out: &mut Vec<Conflict>,
) -> Option<Value> {
    if a == b || b == o {
        return a.cloned();
    }
    if a == o {
        return b.cloned();
    }
    // Both sides changed it: a strategy applies where the member exists at the base; an object or a list of kept
    // places absent there counts as its default, the empty one (doc 05 §11.2), so two sides that each add another
    // member merge.
    let strategy = strategy_at(kind, path)
        .filter(|s| o.is_some() || matches!(s, MergeStrategy::Object | MergeStrategy::Kept { .. }));
    let merged = match strategy {
        Some(MergeStrategy::Object) => merge_object(kind, path, o, a, b, out),
        Some(MergeStrategy::Keyed { key, order }) => merge_keyed(path, key, order, o, a, b, out),
        Some(MergeStrategy::Kept { key }) => Some(merge_kept(key, o, a, b)),
        Some(MergeStrategy::Set { order }) => merge_set(order, o, a, b),
        Some(MergeStrategy::Max) => merge_max(a, b),
        None => None,
    };
    if let Some(merged) = merged {
        return merged;
    }
    out.push(Conflict {
        path: path.to_vec(),
        base: o.cloned(),
        ours: a.cloned(),
        theirs: b.cloned(),
    });
    a.cloned()
}

/// An absent member as its default (an empty object or list, which the canonical form omits); `None` when a value is
/// not of that shape, so that the member merges atomically.
fn object_or_absent(value: Option<&Value>) -> Option<Option<&Map<String, Value>>> {
    match value {
        None => Some(None),
        Some(Value::Object(m)) => Some(Some(m)),
        Some(_) => None,
    }
}

fn list_or_absent(value: Option<&Value>) -> Option<&[Value]> {
    match value {
        None => Some(&[]),
        Some(Value::Array(items)) => Some(items),
        Some(_) => None,
    }
}

/// An empty merged object or list is absent when a side omitted it.
fn present(value: Value, empty: bool, a: Option<&Value>, b: Option<&Value>) -> Option<Value> {
    (!(empty && (a.is_none() || b.is_none()))).then_some(value)
}

/// `max`: the later date of the two sides; `None` (atomic) when a side's value is not a date.
fn merge_max(a: Option<&Value>, b: Option<&Value>) -> Option<Option<Value>> {
    let date = |v: Option<&Value>| match v {
        None => Some(None),
        Some(v) => serde_json::from_value::<Date>(v.clone()).ok().map(Some),
    };
    let (da, db) = (date(a)?, date(b)?);
    Some(if db > da { b.cloned() } else { a.cloned() })
}

/// `object`: member by member, each by its own row or atomic.
fn merge_object(
    kind: Kind,
    path: &[String],
    o: Option<&Value>,
    a: Option<&Value>,
    b: Option<&Value>,
    out: &mut Vec<Conflict>,
) -> Option<Option<Value>> {
    let om = object_or_absent(o)?;
    let am = object_or_absent(a)?;
    let bm = object_or_absent(b)?;
    let names: BTreeSet<&String> = om
        .into_iter()
        .flat_map(|m| m.keys())
        .chain(am.into_iter().flat_map(|m| m.keys()))
        .chain(bm.into_iter().flat_map(|m| m.keys()))
        .collect();
    let mut merged = Map::new();
    for name in names {
        let mut child = path.to_vec();
        child.push(name.clone());
        let value = merge_value(
            kind,
            &child,
            om.and_then(|m| m.get(name)),
            am.and_then(|m| m.get(name)),
            bm.and_then(|m| m.get(name)),
            out,
        );
        if let Some(value) = value {
            merged.insert(name.clone(), value);
        }
    }
    let empty = merged.is_empty();
    Some(present(Value::Object(merged), empty, a, b))
}

/// The elements of a keyed list by the compact JSON text of their key, in list order; `None` when an element is not an
/// object with the key or two elements share a key (the member then merges atomically).
fn keyed_elements<'v>(items: &'v [Value], key: &str) -> Option<Vec<(String, &'v Value, &'v Value)>> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let k = item.as_object()?.get(key)?;
        let text = k.to_string();
        if !seen.insert(text.clone()) {
            return None;
        }
        out.push((text, k, item));
    }
    Some(out)
}

/// The elements of [`keyed_elements`] by key text.
fn by_key<'v>(list: &[(String, &'v Value, &'v Value)]) -> BTreeMap<String, &'v Value> {
    list.iter().map(|(text, _, e)| (text.clone(), *e)).collect()
}

/// The natural order of keys: numbers numerically, strings byte-wise, anything else by its JSON text.
fn key_order(x: &Value, y: &Value) -> Ordering {
    match (x, y) {
        (Value::Number(p), Value::Number(q)) => match (p.as_u64(), q.as_u64()) {
            (Some(p), Some(q)) => p.cmp(&q),
            _ => match (p.as_i64(), q.as_i64()) {
                (Some(p), Some(q)) => p.cmp(&q),
                _ => x.to_string().cmp(&y.to_string()),
            },
        },
        (Value::String(p), Value::String(q)) => p.as_bytes().cmp(q.as_bytes()),
        _ => x.to_string().cmp(&y.to_string()),
    }
}

/// `keyed(key)`: a map by `key`, each element atomic. Only keys that are all unsigned integers or all strings have a
/// total order ([`key_order`]); a list with other keys merges atomically.
fn merge_keyed(
    path: &[String],
    key: &str,
    order: MergeOrder,
    o: Option<&Value>,
    a: Option<&Value>,
    b: Option<&Value>,
    out: &mut Vec<Conflict>,
) -> Option<Option<Value>> {
    let ol = keyed_elements(o?.as_array()?, key)?;
    let al = keyed_elements(list_or_absent(a)?, key)?;
    let bl = keyed_elements(list_or_absent(b)?, key)?;
    let keys_of = || ol.iter().chain(&al).chain(&bl).map(|(_, k, _)| *k);
    if !keys_of().all(Value::is_u64) && !keys_of().all(Value::is_string) {
        return None;
    }
    let (om, am, bm) = (by_key(&ol), by_key(&al), by_key(&bl));
    // Ours' order, then theirs' additions in theirs' order; the canonical order sorts by key.
    let mut seen = BTreeSet::new();
    let mut keys: Vec<(&String, &Value)> = Vec::new();
    for (text, k, _) in al.iter().chain(bl.iter()).chain(ol.iter()) {
        if seen.insert(text) {
            keys.push((text, k));
        }
    }
    if order == MergeOrder::Canonical {
        keys.sort_by(|x, y| key_order(x.1, y.1));
    }
    let (mut ours, mut theirs, mut conflicted) = (Vec::new(), Vec::new(), false);
    for (text, _) in keys {
        let (eo, ea, eb) = (om.get(text), am.get(text), bm.get(text));
        let (keep_a, keep_b) = if ea == eb || eb == eo {
            (ea, ea)
        } else if ea == eo {
            (eb, eb)
        } else {
            conflicted = true;
            (ea, eb)
        };
        ours.extend(keep_a.map(|e| (*e).clone()));
        theirs.extend(keep_b.map(|e| (*e).clone()));
    }
    let (empty_a, empty_b) = (ours.is_empty(), theirs.is_empty());
    let merged = present(Value::Array(ours), empty_a, a, b);
    if conflicted {
        out.push(Conflict {
            path: path.to_vec(),
            base: o.cloned(),
            ours: merged.clone(),
            theirs: present(Value::Array(theirs), empty_b, a, b),
        });
    }
    Some(merged)
}

/// `kept(key)`: as [`merge_keyed`] in the canonical order, but it never asks: an element both sides changed differently
/// is left out, and a side's list that does not read as one leaves the member out. An empty result is absent.
fn merge_kept(key: &str, o: Option<&Value>, a: Option<&Value>, b: Option<&Value>) -> Option<Value> {
    let read = |v| keyed_elements(list_or_absent(v)?, key);
    let (ol, al, bl) = (read(o)?, read(a)?, read(b)?);
    let (om, am, bm) = (by_key(&ol), by_key(&al), by_key(&bl));
    let mut keys: Vec<(&String, &Value)> = al.iter().chain(&bl).map(|(text, k, _)| (text, *k)).collect();
    keys.sort_by(|x, y| key_order(x.1, y.1));
    keys.dedup_by(|x, y| x.0 == y.0);
    let kept: Vec<Value> = keys
        .into_iter()
        .filter_map(|(text, _)| {
            let (eo, ea, eb) = (om.get(text), am.get(text), bm.get(text));
            let one = if ea == eb || eb == eo {
                ea
            } else if ea == eo {
                eb
            } else {
                None
            };
            one.map(|e| (*e).clone())
        })
        .collect();
    (!kept.is_empty()).then_some(Value::Array(kept))
}

/// Whether the member `name` of the record `value` is one the merge never asks about ([`MergeStrategy::Kept`]).
fn never_asked(value: &Value, name: &str) -> bool {
    let kind = value.get("$k").and_then(Value::as_str).and_then(Kind::from_name);
    kind.is_some_and(|k| {
        matches!(
            strategy_at(k, &[name.to_owned()]),
            Some(MergeStrategy::Kept { .. })
        )
    })
}

/// `set`: (o ∩ a ∩ b) ∪ (a ∖ o) ∪ (b ∖ o), in ours' order then theirs' additions, or sorted by the elements' compact
/// JSON text.
fn merge_set(
    order: MergeOrder,
    o: Option<&Value>,
    a: Option<&Value>,
    b: Option<&Value>,
) -> Option<Option<Value>> {
    let ol = o?.as_array()?;
    let al = list_or_absent(a)?;
    let bl = list_or_absent(b)?;
    let texts = |list: &[Value]| -> BTreeSet<String> { list.iter().map(Value::to_string).collect() };
    let (in_o, in_b) = (texts(ol), texts(bl));
    let mut seen = BTreeSet::new();
    let mut merged: Vec<(String, Value)> = Vec::new();
    for x in al {
        let text = x.to_string();
        if (!in_o.contains(&text) || in_b.contains(&text)) && seen.insert(text.clone()) {
            merged.push((text, x.clone()));
        }
    }
    for x in bl {
        let text = x.to_string();
        if !in_o.contains(&text) && seen.insert(text.clone()) {
            merged.push((text, x.clone()));
        }
    }
    if order == MergeOrder::Canonical {
        merged.sort_by(|x, y| x.0.cmp(&y.0));
    }
    let empty = merged.is_empty();
    let list = Value::Array(merged.into_iter().map(|(_, v)| v).collect());
    Some(present(list, empty, a, b))
}

// ---- files ------------------------------------------------------------------------------------------------------

/// Merges one project file three-way (doc 05 §11.2, §11.3): the entry point of the merge driver.
/// `path` is the file's project-relative path (`/` separators) and selects the handling: a record file merges per
/// `($k, id)` ([`merge_record`]), a library document as one record, `manifest.json` by doc 05 §11.3; a file of any
/// other class keeps ours with one conflict when both sides changed it. `chain` migrates an older side ([`MIGRATIONS`]
/// in production). The result is the merged file's bytes and the number of conflicts written; it never fails, and a
/// side that cannot be merged is kept verbatim in a conflict record, but for the two cases below.
///
/// **The one loss.** The result never holds a record line longer than `limits.max_line_bytes` or nested deeper than
/// `limits.max_depth` (a library document: the document), nor a file above `limits.max_file_bytes` or
/// `limits.max_lines_per_file` (a manifest: `limits.max_manifest_bytes` or `limits.max_files`), which the loader would
/// refuse ("the file stays loadable"). A conflict record nests its partial objects one level below its target,
/// `$conflict` holds theirs' document one level below ours', and a file-level record holds a side's lines in one line,
/// so a merge can pass a limit that neither side passes. Then ours is returned as it is with 1 conflict, and theirs
/// survives only in git's index (stage 3): the "nothing of either side is lost" and the merge properties give way for this case.
///
/// **The second case.** A library document that neither side reads while ours still parses (a newer `$v`, no `$k`, a
/// failed step) is kept as ours is with 1 conflict: a file-level record after it would make it a syntax error, so
/// theirs again survives only in git's stage 3.
///
/// **A side that is not UTF-8.** A record file or library document whose ours or theirs is not UTF-8 is a binary
/// conflict with 1 conflict, its lines not held verbatim as strings: theirs is kept when ours is the side that is not
/// UTF-8 and theirs reads, else ours as it is; the other side survives in git's index.
///
/// [`MIGRATIONS`]: crate::MIGRATIONS
pub fn merge_file(
    path: &str,
    base: MergeSide<'_>,
    ours: MergeSide<'_>,
    theirs: MergeSide<'_>,
    limits: &Limits,
    chain: &Migrations,
) -> FileMerge {
    if ours.bytes == theirs.bytes || theirs.bytes == base.bytes {
        return FileMerge {
            bytes: ours.bytes.to_vec(),
            conflicts: 0,
        };
    }
    if ours.bytes == base.bytes {
        return FileMerge {
            bytes: theirs.bytes.to_vec(),
            conflicts: 0,
        };
    }
    match classify(path) {
        // A side that is not UTF-8 has no lines to hold verbatim and is never held lossily: the file is a binary
        // conflict, the side that reads kept and the other in git's index (doc 05 §11.2).
        class @ (PathClass::Records(_) | PathClass::LibDocument { .. })
            if std::str::from_utf8(ours.bytes).is_err() || std::str::from_utf8(theirs.bytes).is_err() =>
        {
            let theirs_reads = std::str::from_utf8(ours.bytes).is_err()
                && match class {
                    PathClass::Records(_) => read_records(theirs, limits, chain).is_some(),
                    _ => read_document(theirs, limits, chain).is_some(),
                };
            if theirs_reads {
                FileMerge {
                    bytes: theirs.bytes.to_vec(),
                    conflicts: 1,
                }
            } else {
                ours_as_it_is(ours)
            }
        }
        PathClass::Records(_) => merge_records_file(path, base, ours, theirs, limits, chain),
        PathClass::LibDocument { .. } => merge_document(path, base, ours, theirs, limits, chain),
        PathClass::Manifest => merge_manifest(base, ours, theirs, limits, chain),
        _ => FileMerge {
            bytes: ours.bytes.to_vec(),
            conflicts: 1,
        },
    }
}

/// Whether `format` (`major.minor`) is newer than this reader's [`FORMAT`]; a format that does not parse
/// ([`ew_schema::parse_format`]) is not.
pub fn newer_than_reader(format: &str) -> bool {
    matches!(
        (ew_schema::parse_format(format), ew_schema::parse_format(FORMAT)),
        (Some(side), Some(reader)) if side > reader
    )
}

/// The migration of a side of `format` towards this reader's: none within the reader's major at or below it, the chain
/// from an older major; `None` for a format newer than the reader's, one that does not parse, or one the chain does not
/// reach.
fn migration<'c>(format: &str, chain: &'c Migrations) -> Option<Migration<'c>> {
    if newer_than_reader(format) {
        return None;
    }
    let (side, reader) = (ew_schema::parse_format(format)?, ew_schema::parse_format(FORMAT)?);
    let from = if version::same_major(side, reader) {
        FORMAT
    } else {
        format
    };
    chain.towards(from, FORMAT).ok()
}

/// Whether a value's `$v` is above its kind's schema version (a newer record).
fn newer_record(value: &Value) -> bool {
    let Some(kind) = value.get("$k").and_then(Value::as_str).and_then(Kind::from_name) else {
        return false;
    };
    value
        .get("$v")
        .and_then(Value::as_u64)
        .is_some_and(|v| v > u64::from(kind.schema_version()))
}

/// Whether a side of the project file `path` holds a record this reader cannot merge: a record file with a line whose
/// `$v` is above this reader's version of its kind, or a library document whose own `$v` is (ADR-0011 amendment
/// 2), which [`merge_file`] cannot read. The merge driver then merges nothing in that file. A
/// record of a kind or with a member this reader does not know is not one, since the merge keeps every member of a
/// record's value; nor is a line or a document that does not parse, nor any other file.
pub fn holds_newer_records(path: &str, sides: [&[u8]; 3], limits: &Limits) -> bool {
    match classify(path) {
        PathClass::Records(_) => {}
        PathClass::LibDocument { .. } => {
            return sides
                .iter()
                .any(|bytes| parse_document(bytes, limits).is_ok_and(|value| newer_record(&value)));
        }
        _ => return false,
    }
    sides.iter().any(|bytes| {
        let data = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
        data.split(|b| *b == b'\n').any(|raw| {
            let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
            parse_line(raw, limits).is_ok_and(|(_, value)| newer_record(&value))
        })
    })
}

/// The `($k, id)` key of a record value.
pub(crate) fn record_key(value: &Value) -> Option<(String, String)> {
    let k = value.get("$k")?.as_str()?;
    let id = value.get("id")?.as_str()?.parse::<ew_schema::AnyId>().ok()?;
    Some((k.to_owned(), id.to_string()))
}

/// One record of a side as read: its value, and the side's own line when that value is the line's as written (no
/// migration step and no NFC normalisation changed it).
struct ReadRecord<'b> {
    value: Value,
    line: Option<&'b str>,
}

/// The records of one side of a record file by key, read as the loader reads them, migrated and NFC-normalised; `None`
/// when the side cannot be merged: a limit, a line that is not a record with a key, a key twice, a failed step, or a
/// newer format or record.
fn read_records<'b>(
    side: MergeSide<'b>,
    limits: &Limits,
    chain: &Migrations,
) -> Option<BTreeMap<(String, String), ReadRecord<'b>>> {
    if side.bytes.len() as u64 > limits.max_file_bytes {
        return None;
    }
    let migration = migration(side.format, chain)?;
    let data = side.bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(side.bytes);
    let body = data.strip_suffix(b"\n").unwrap_or(data);
    let mut out = BTreeMap::new();
    for (i, raw) in body.split(|b| *b == b'\n').enumerate() {
        if i >= limits.max_lines_per_file {
            return None;
        }
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        if raw.is_empty() {
            continue;
        }
        let (text, parsed) = parse_line(raw, limits).ok()?;
        let mut value = migration.record(parsed.clone()).ok()?;
        let normalised = ew_schema::normalize_nfc(&mut value);
        if newer_record(&value) {
            return None;
        }
        let line = (!normalised && value == parsed).then_some(text);
        if out
            .insert(record_key(&value)?, ReadRecord { value, line })
            .is_some()
        {
            return None;
        }
    }
    Some(out)
}

/// The canonical line of a record value: its typed form's, or its compact JSON when it does not read typed.
fn line_of(value: &Value) -> (LineKey, String) {
    let text = Record::load(value.clone())
        .ok()
        .and_then(|(record, _)| record_line(&record).ok())
        .unwrap_or_else(|| value.to_string());
    (LineKey::of_value(value), text)
}

/// The line of a merged record: the own line of a side whose record it is unchanged, so that an unknown kind or the
/// members of a newer minor keep their order (doc 05 §10.3, FR-COL-010), else its canonical line.
fn merged_line(merged: &Value, sides: [Option<&ReadRecord<'_>>; 2]) -> (LineKey, String) {
    match sides
        .into_iter()
        .flatten()
        .filter(|side| side.value == *merged)
        .find_map(|side| side.line)
    {
        Some(line) => (LineKey::of_value(merged), line.to_owned()),
        None => line_of(merged),
    }
}

/// The line of a record-level conflict record ([`conflict_record`]), written through `ew-schema`'s [`Conflict`] so that
/// its members are in the documented order (the `Value` sorts them) and the reader reads what the writer
/// writes; its compact JSON if it is not one.
///
/// [`Conflict`]: ew_schema::Conflict
fn conflict_line(conflict: &Value) -> (LineKey, String) {
    let text = Record::from_value(conflict.clone())
        .ok()
        .filter(|record| matches!(record, Record::Conflict(_)))
        .and_then(|record| record_line(&record).ok())
        .unwrap_or_else(|| conflict.to_string());
    (LineKey::of_value(conflict), text)
}

/// The text of a side that [`merge_file`] has found to be UTF-8.
fn utf8(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap_or_default()
}

/// The line of the file-level conflict record of `path` holding `side`'s lines verbatim, written through
/// `ew-schema`'s [`Conflict`](ew_schema::Conflict).
fn file_conflict(path: &str, side: ConflictSide, text: &str) -> (LineKey, String) {
    let body = text.strip_suffix('\n').unwrap_or(text);
    let lines: Vec<String> = if text.is_empty() {
        Vec::new()
    } else {
        body.split('\n').map(str::to_owned).collect()
    };
    let id = conflict_file_id::<ew_schema::Conflict>(path);
    let record = Record::Conflict(ew_schema::Conflict {
        id,
        v: 1,
        body: ConflictBody::File {
            path: path.to_owned(),
            side,
            lines,
        },
        extra: Default::default(),
    });
    let key = LineKey::new("conflict", Some(id.cast()));
    // Strings and a list of strings always serialise.
    (key, serde_json::to_string(&record).unwrap_or_default())
}

/// Whether a line is within the loader's line limits (doc 05 §3.6): its length and its nesting.
pub(crate) fn within_limits(line: &str, limits: &Limits) -> bool {
    line.len() <= limits.max_line_bytes && !exceeds_depth(line.as_bytes(), limits.max_depth)
}

/// Whether a record file is within the loader's file limits (doc 05 §3.6): its size and its line count.
fn within_file_limits(bytes: &[u8], limits: &Limits) -> bool {
    bytes.len() as u64 <= limits.max_file_bytes
        && bytes.iter().filter(|b| **b == b'\n').count() <= limits.max_lines_per_file
}

/// Ours as it is: the merged file would pass a reader limit. Theirs survives in git's index.
fn ours_as_it_is(ours: MergeSide<'_>) -> FileMerge {
    FileMerge {
        bytes: ours.bytes.to_vec(),
        conflicts: 1,
    }
}

/// The records of the side that reads, each by its own line where it has one, and the file-level conflict holding the
/// other side.
fn with_failed(
    kept: &BTreeMap<(String, String), ReadRecord<'_>>,
    failed: (LineKey, String),
) -> Vec<(LineKey, String)> {
    let mut lines: Vec<(LineKey, String)> = kept
        .values()
        .map(|r| merged_line(&r.value, [Some(r), None]))
        .collect();
    lines.push(failed);
    lines
}

/// Neither side reads: ours as it is, theirs in the file-level conflict record appended to it, unless that record's
/// line would pass a reader limit.
fn hold_theirs(path: &str, ours: MergeSide<'_>, theirs: MergeSide<'_>, limits: &Limits) -> FileMerge {
    let (_, held) = file_conflict(path, ConflictSide::Theirs, utf8(theirs.bytes));
    if !within_limits(&held, limits) {
        return ours_as_it_is(ours);
    }
    let mut bytes = ours.bytes.to_vec();
    if !bytes.is_empty() && !bytes.ends_with(b"\n") {
        bytes.push(b'\n');
    }
    bytes.extend(held.bytes());
    bytes.push(b'\n');
    if !within_file_limits(&bytes, limits) {
        return ours_as_it_is(ours);
    }
    FileMerge { bytes, conflicts: 1 }
}

fn merge_records_file(
    path: &str,
    base: MergeSide<'_>,
    ours: MergeSide<'_>,
    theirs: MergeSide<'_>,
    limits: &Limits,
    chain: &Migrations,
) -> FileMerge {
    // An empty base has no records (a file added on both sides); one that does not read follows the no-base rule.
    let o = if base.bytes.is_empty() {
        Some(BTreeMap::new())
    } else {
        read_records(base, limits, chain)
    };
    let (lines, conflicts) = match (
        read_records(ours, limits, chain),
        read_records(theirs, limits, chain),
    ) {
        (Some(a), Some(b)) => {
            let keys: BTreeSet<&(String, String)> = o
                .iter()
                .flat_map(BTreeMap::keys)
                .chain(a.keys())
                .chain(b.keys())
                .collect();
            let mut lines = Vec::new();
            let mut conflicts = 0;
            // The record-level conflict records by target (its kind and ID), one per target: the sides' record
            // with its line, and the merge's own; a second conflict on a target joins the first.
            let mut held: BTreeMap<(String, &str), Held> = BTreeMap::new();
            for key in keys {
                let (ra, rb) = (a.get(key), b.get(key));
                let (va, vb) = (ra.map(|r| &r.value), rb.map(|r| &r.value));
                let mut merged = match &o {
                    Some(o) => merge_record(o.get(key).map(|r| &r.value), va, vb),
                    None => no_base(va, vb),
                };
                match (va, vb, &merged.conflict) {
                    // Both sides changed their conflict record of one target: one record holds both, or ours' as it
                    // is where they differ on a member.
                    (Some(x), Some(y), Some(_)) if record_conflict(x) && record_conflict(y) => {
                        conflicts += 1;
                        merged = RecordMerge {
                            merged: Some(combined(x, y).unwrap_or_else(|| x.clone())),
                            conflict: None,
                        };
                    }
                    // A conflict record deleted on one side (resolved) and changed on the other: the changed one is
                    // kept, still unresolved, with no conflict of its own.
                    (x, y, Some(_)) if key.0 == "conflict" && (x.is_none() || y.is_none()) => {
                        merged.conflict = None;
                    }
                    _ => {}
                }
                match merged.merged {
                    Some(m) if record_conflict(&m) => {
                        let line = merged_line(&m, [ra, rb]);
                        let kind = m
                            .get("kind")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned();
                        held.entry((kind, &key.1)).or_default().side = Some((m, line));
                    }
                    Some(m) => lines.push(merged_line(&m, [ra, rb])),
                    None => {}
                }
                if let Some(conflict) = merged.conflict {
                    conflicts += 1;
                    held.entry((key.0.clone(), &key.1)).or_default().own = Some(conflict);
                }
            }
            // Where the new conflict would replace a member the held one names with another value, the held record
            // stays as it is and the file is conflicted, so git keeps theirs in its index: nothing pending is dropped.
            lines.extend(held.into_values().filter_map(|held| match (held.side, held.own) {
                (Some((_, line)), None) => Some(line),
                (Some((side, line)), Some(own)) => {
                    Some(combined(&side, &own).map_or(line, |c| conflict_line(&c)))
                }
                (None, own) => own.as_ref().map(conflict_line),
            }));
            (lines, conflicts)
        }
        (Some(a), None) => (
            with_failed(&a, file_conflict(path, ConflictSide::Theirs, utf8(theirs.bytes))),
            1,
        ),
        (None, Some(b)) => (
            with_failed(&b, file_conflict(path, ConflictSide::Ours, utf8(ours.bytes))),
            1,
        ),
        (None, None) => return hold_theirs(path, ours, theirs, limits),
    };
    if !lines.iter().all(|(_, line)| within_limits(line, limits)) {
        return ours_as_it_is(ours);
    }
    let bytes = jsonl_file(lines);
    if !within_file_limits(&bytes, limits) {
        return ours_as_it_is(ours);
    }
    FileMerge { bytes, conflicts }
}

/// A target's record-level conflict records in a record file merge: the one the sides hold, merged, with its line; the
/// one the merge writes.
#[derive(Default)]
struct Held {
    side: Option<(Value, (LineKey, String))>,
    own: Option<Value>,
}

/// Whether a record value is a record-level conflict record (a file-level one is of `kind` `file`).
fn record_conflict(value: &Value) -> bool {
    value.get("$k").and_then(Value::as_str) == Some("conflict")
        && value
            .get("kind")
            .and_then(Value::as_str)
            .is_some_and(|kind| kind != "file")
}

/// One conflict record of a target holding two (the one record per target): `later`'s, with each of its `base`,
/// `ours` and `theirs` partial objects laid over `earlier`'s. `None` where they cannot be held together without a loss:
/// a member both name with different values, or a side that is not an object on both (`"deleted"`) and differs.
fn combined(earlier: &Value, later: &Value) -> Option<Value> {
    let mut out = later.clone();
    for side in ["base", "ours", "theirs"] {
        match (earlier.get(side), later.get(side)) {
            (Some(Value::Object(e)), Some(Value::Object(l))) => {
                let mut members = e.clone();
                if !overlay(&mut members, l) {
                    return None;
                }
                out[side] = Value::Object(members);
            }
            (e, l) if e != l => return None,
            _ => {}
        }
    }
    Some(out)
}

/// `over`'s members laid over `into`'s, object members member by member; `false` where a member both hold differs.
fn overlay(into: &mut Map<String, Value>, over: &Map<String, Value>) -> bool {
    for (name, value) in over {
        match (into.get_mut(name), value) {
            (Some(Value::Object(i)), Value::Object(o)) => {
                if !overlay(i, o) {
                    return false;
                }
            }
            (Some(held), _) if held != value => return false,
            _ => {
                into.insert(name.clone(), value.clone());
            }
        }
    }
    true
}

/// One side's library document, read as the loader reads it, migrated (its copy rehashed) and NFC-normalised; `None`
/// when it cannot be merged.
fn read_document(side: MergeSide<'_>, limits: &Limits, chain: &Migrations) -> Option<Value> {
    if side.bytes.len() as u64 > limits.max_file_bytes {
        return None;
    }
    let migration = migration(side.format, chain)?;
    let before = parse_document(side.bytes, limits).ok()?;
    let mut value = migration.record(before.clone()).ok()?;
    rehash_migrated_copy(&before, &mut value);
    ew_schema::normalize_nfc(&mut value);
    value.get("$k")?.as_str()?;
    (!newer_record(&value)).then_some(value)
}

/// The canonical text of a library document value: its typed form's, or the pretty form of its JSON.
fn document_text(value: &Value) -> Vec<u8> {
    LibDocument::load(value.clone())
        .ok()
        .filter(|(_, malformed)| malformed.is_empty())
        .and_then(|(doc, _)| lib_document_text(&doc).ok())
        .unwrap_or_else(|| pretty(&value.to_string()))
        .into_bytes()
}

/// `value` with the top-level member `$conflict` holding `other`. One conflict per document: a `$conflict` that
/// `value` holds already is held at the end of the chain of `other`'s own `$conflict` members, unless that chain holds
/// it; an `other` that is no document (the text of a side that does not read) is held at the end of that earlier chain
/// instead. `None` when the chain ends in a value that is not a document.
fn with_conflict(mut value: Value, mut other: Value) -> Option<Vec<u8>> {
    if let Value::Object(members) = &mut value {
        let held = match members.remove("$conflict") {
            None => other,
            Some(earlier) if other.is_object() => {
                if !hold_at_end(&mut other, earlier) {
                    return None;
                }
                other
            }
            Some(mut earlier) => {
                if !hold_at_end(&mut earlier, other) {
                    return None;
                }
                earlier
            }
        };
        members.insert("$conflict".to_owned(), held);
    }
    Some(document_text(&value))
}

/// Holds `earlier` at the end of the chain of `doc`'s `$conflict` members, unless the chain holds it; `false` when the
/// chain ends in a value that is not a document.
fn hold_at_end(doc: &mut Value, earlier: Value) -> bool {
    let Value::Object(members) = doc else {
        return false;
    };
    match members.get_mut("$conflict") {
        Some(held) if *held == earlier => true,
        Some(held) => hold_at_end(held, earlier),
        None => {
            members.insert("$conflict".to_owned(), earlier);
            true
        }
    }
}

fn merge_document(
    path: &str,
    base: MergeSide<'_>,
    ours: MergeSide<'_>,
    theirs: MergeSide<'_>,
    limits: &Limits,
    chain: &Migrations,
) -> FileMerge {
    let text = |side: MergeSide<'_>| Value::from(utf8(side.bytes));
    let (bytes, conflicts) = match (
        read_document(ours, limits, chain),
        read_document(theirs, limits, chain),
    ) {
        (Some(a), Some(b)) => {
            // An empty base: added on both sides; a base that does not read: the no-base rule.
            let merged = match (base.bytes.is_empty(), read_document(base, limits, chain)) {
                (false, None) => no_base(Some(&a), Some(&b)),
                (_, o) => merge_record(o.as_ref(), Some(&a), Some(&b)),
            };
            let doc = merged.merged.unwrap_or(a);
            match merged.conflict {
                None => (Some(document_text(&doc)), 0),
                Some(_) => (with_conflict(doc, b), 1),
            }
        }
        (Some(a), None) => (with_conflict(a, text(theirs)), 1),
        (None, Some(b)) => (with_conflict(b, text(ours)), 1),
        // Neither side reads: theirs is held by the file-level record when ours does not open either (the
        // `$conflict` needs a readable ours); an ours that opens stays as it is, since a line after it would make
        // it a syntax error.
        (None, None) => {
            return match parse_document(ours.bytes, limits) {
                Err(fault) if fault.kind.forces_read_only() => hold_theirs(path, ours, theirs, limits),
                _ => ours_as_it_is(ours),
            };
        }
    };
    let Some(bytes) = bytes else {
        return ours_as_it_is(ours);
    };
    // `$conflict` holds theirs' document one level below the merged one's root.
    if exceeds_depth(&bytes, limits.max_depth) || bytes.len() as u64 > limits.max_file_bytes {
        return ours_as_it_is(ours);
    }
    FileMerge { bytes, conflicts }
}

/// One side's manifest, an older major migrated; `None` when it does not read.
fn read_manifest(bytes: &[u8], limits: &Limits, chain: &Migrations) -> Option<Manifest> {
    let manifest = Manifest::parse(bytes, limits).ok()?;
    let (side, reader) = (
        ew_schema::parse_format(&manifest.format)?,
        ew_schema::parse_format(FORMAT)?,
    );
    if side < reader && !version::same_major(side, reader) {
        return chain
            .towards(&manifest.format, FORMAT)
            .ok()?
            .manifest(&manifest, limits)
            .ok();
    }
    Some(manifest)
}

/// The later of two formats; `a` when they are equal or neither parses.
fn later_format(a: &str, b: &str) -> String {
    if ew_schema::parse_format(b) > ew_schema::parse_format(a) {
        b.to_owned()
    } else {
        a.to_owned()
    }
}

/// Three-way on one entry: the side that changed it, else `both` (ours for a member, pending for a hash).
fn three_way<T: PartialEq + Clone>(
    o: Option<&T>,
    a: Option<&T>,
    b: Option<&T>,
    both: Option<T>,
) -> Option<T> {
    if a == b || b == o {
        a.cloned()
    } else if a == o {
        b.cloned()
    } else {
        both
    }
}

/// `manifest.json` (doc 05 §11.3): `generation = max(a, b) + 1`, `format` and `min_reader` the later, `generator`
/// and `project` ours, `files` three-way per path with `sha256:pending` where both changed, `merged: true`, no `base`;
/// when a side names a format newer than this reader's, ours as it is with 1 conflict.
fn merge_manifest(
    base: MergeSide<'_>,
    ours: MergeSide<'_>,
    theirs: MergeSide<'_>,
    limits: &Limits,
    chain: &Migrations,
) -> FileMerge {
    let o = read_manifest(base.bytes, limits, chain);
    let (a, b) = (
        read_manifest(ours.bytes, limits, chain),
        read_manifest(theirs.bytes, limits, chain),
    );
    // A side of a format newer than this reader's is never merged, so the merge never stamps a
    // format this reader cannot read: ours as it is, not clean.
    if [&o, &a, &b]
        .into_iter()
        .flatten()
        .any(|m| ew_schema::parse_format(&m.format) > ew_schema::parse_format(FORMAT))
    {
        return ours_as_it_is(ours);
    }
    // A base that is not empty but does not read (markers a web merge committed, doc 05 §11.4) cannot tell a path one
    // side added from one the other deleted: a path on one side only is a conflict.
    let unread_base = o.is_none() && !base.bytes.is_empty();
    let next = |g: u64| g.saturating_add(1).min(MAX_GENERATION);
    let (merged, conflicts) = match (a, b) {
        (Some(a), Some(b)) => {
            let mut m = a.clone();
            m.format = later_format(&a.format, &b.format);
            m.min_reader = later_format(&a.min_reader, &b.min_reader);
            m.generation = next(a.generation.max(b.generation));
            let paths: BTreeSet<_> = o
                .as_ref()
                .map(|m| m.files.keys())
                .into_iter()
                .flatten()
                .chain(a.files.keys())
                .chain(b.files.keys())
                .collect();
            let one_sided = paths
                .iter()
                .filter(|p| unread_base && a.files.contains_key(**p) != b.files.contains_key(**p))
                .count();
            m.files = paths
                .into_iter()
                .filter_map(|p| {
                    let ho = o.as_ref().and_then(|m| m.files.get(p));
                    three_way(ho, a.files.get(p), b.files.get(p), Some(FileHash::Pending))
                        .map(|h| (p.clone(), h))
                })
                .collect();
            m.unstable = a.unstable || b.unstable;
            let names: BTreeSet<_> = o
                .as_ref()
                .map(|m| m.extra.keys())
                .into_iter()
                .flatten()
                .chain(a.extra.keys())
                .chain(b.extra.keys())
                .collect();
            m.extra = names
                .into_iter()
                .filter_map(|k| {
                    let vo = o.as_ref().and_then(|m| m.extra.get(k));
                    let (va, vb) = (a.extra.get(k), b.extra.get(k));
                    three_way(vo, va, vb, va.cloned()).map(|v| (k.clone(), v))
                })
                .collect();
            // Two projects under one path: ours is kept, and the merge is not clean.
            let conflicts = usize::from(a.project != b.project) + one_sided;
            (m, conflicts)
        }
        (Some(mut m), None) | (None, Some(mut m)) => {
            m.generation = next(m.generation);
            (m, 1)
        }
        (None, None) => {
            return FileMerge {
                bytes: ours.bytes.to_vec(),
                conflicts: 1,
            };
        }
    };
    let mut merged = merged;
    merged.merged = true;
    merged.extra.remove(BASE);
    let bytes = merged.to_text().into_bytes();
    if merged.files.len() > limits.max_files || bytes.len() as u64 > limits.max_manifest_bytes {
        return ours_as_it_is(ours);
    }
    FileMerge { bytes, conflicts }
}
