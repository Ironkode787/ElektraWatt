# ADR-0002: Derived-data engine: cold-first queries plus a cut-down memo layer (`ew-memo`); no salsa

**Status:** Accepted · amended 2026-10-18, 2026-10-19, 2026-10-20 (G-SP outcome: Recycle; the memo engine as built; incremental connectivity as built), 2026-10-21 (orphan-collection retention) · **Date:** 2026-10-17 · **Deciders:** core team (chief architect, after the architecture judge panel)

## Context

ADR-0001 makes every printed value a query over the model. The XL size class reaches 5,000 pages, 50k devices and
250k connections; its estimate case XL-A has 2,000 pages, 50k devices, about 150k functions, 200k connections and
500k instantiated connection points ([non-functional requirements](../design/02c-nonfunctional-requirements.md)
§2.1). Recomputing everything per frame is impossible there, while the budgets are tight:

| Budget | Requirement |
|---|---|
| Frame ≤ 16 ms, of which derived updates of visible views ≤ 5 ms | NFR-PERF-04 |
| Commit of a move or wire gesture p99: S/M ≤ 5 ms, L ≤ 10 ms, XL ≤ 20 ms | NFR-PERF-05 |
| A change touching many derived values (profile colour of "24 V DC") visible within ≤ 100 ms at XL | NFR-PERF-07 |
| Memo memory ≤ 300 MB at XL | NFR-PERF-13 |

Three engine options were on the table:
- **Proposal A as written:** a full hand-rolled incremental engine (about 4 kLOC) with parallel fork evaluation,
  sharded locks and memo merge-back. The judges called it the largest novel infrastructure on the critical path,
  with a bus factor of one.
- **salsa 0.28.5:** a write cancels or blocks in-flight readers. EW must export 500 pages from a snapshot while the
  user edits (NFR-PERF-11). Salsa inputs would also duplicate the imbl tables, and the crate is still 0.x.
- **Hand-declared invalidation per service** (proposal D): freshness by discipline.

Stale memos would recreate the D-01 class invisibly. This is risk 1 of
[architecture](../design/04-architecture.md) §16.

## Decision

1. **Query shape.** A derived value is a pure function `fn(q: &Q, key) -> Arc<V>`. `Q` exposes only tracked
   accessors (`q.devices().get(id)`, `q.idx().reps_by_page(p)`, `q.get::<PageOrder>(())`). Model tables are
   `pub(crate)` in `ew-model`, so **an untracked read inside a query does not compile**. rhai formulas inside
   queries read through the same accessors.
2. **Phase 1 (spine): cold.** Queries are computed on demand, with a request-scoped cache that prevents repeated
   work within one top-level evaluation. No engine is needed, and contributors write plain functions.
3. **Phase 2 (from the performance spike, gate G-SP of the plan, right after the core model WP WP-S1.03): memoise where measured.** A query is promoted to `Memo` when profiling
   on the synthetic L/XL projects shows it on an interactive path. Promotion and demotion are one-line policy
   changes.
4. **`ew-memo` v1 contains exactly:**
   - revision stamps (`changed_at: Rev`) on every row, index key and table, and memos
     `{value: Arc<V>, deps: SmallVec<(DepKey, observed)>, verified_at, changed_at}`;
   - red-green verification and **early cut-off**: an unchanged result (`Eq`, or a 128-bit hash for bulky values)
     is backdated, so dependents stay green;
   - three durability levels (library, settings, drawing);
   - a byte-budget LRU for bulky memos (display lists, pagination);
   - cycle detection (panic in debug builds; the TOC page-count fixpoint iterates inside one query, at most three
     rounds);
   - statistics per query and per commit (hits, verifications, re-executions, cut-offs), emitted through
     `tracing`.

   *State of the code:* the byte-budget LRU and all byte accounting of memo values, the 128-bit fingerprint and the
   `tracing` events are specified for 1.0; not built (the three families that were to sit under the LRU are plain
   `Memo`). Counters, revisions, early cut-off, durability, cycle detection and the oracle are built.
5. **Out of v1:** parallel evaluation of the main store, sharded locks, memo merge-back from forks and salsa-style
   reader cancellation. The single exception is **adopt-if-unchanged**: when a job finishes and the main memo store
   is still pointer-equal to the job's base at the same revision, the session adopts the job's store in O(1) (warm-up
   after open, idle full checks). *State of the code:* adopt-if-unchanged is specified; not built.
6. **Granularity rules.**
   - No per-CP memos. The finest key is a page, device, potential, strip, module, station, report block or layout
     space.
   - Per-connection values are grouped per potential: `wire_props_of(potential) -> Arc<Map>`, with `wire_props(conn)`
     a cold lookup into it.
   - Memoise only when the cold cost exceeds about 20 µs or the query is read every frame.
   - CI gates memo count and bytes per query family on the XL fixture (*State of the code:* specified for 1.0; not built).
7. **Fallback.** A query family that cannot meet its budget within the memory limits falls back to page-scoped dirty
   flags with coarse recomputation, still under the oracle.
8. **Ownership.** `ew-memo` is a generic, permissive crate that knows nothing about ECAD. It has two named owners by
   M1 (NFR-MAINT-07) and is not published to crates.io before that.

Initial policy for representative queries ([architecture](../design/04-architecture.md) §6.4):

| Query | Initial policy |
|---|---|
| `page_order()`, `device_tag(dev)`, `xref_text(rep)`, `potential_partition()`, `bom_rows(mode)` | Memo |
| `function_cps(f)`, `rep_anchor_cell(rep)` | Cold |
| `page_display_list(page, layer)` | Memo + LRU |
| `sql_table(api_table)` | Class II job (ADR-0003, ADR-0017) |

## Amendments

Accepted on 2026-10-18. The decision text above is unchanged; these entries refine it.

1. **Reverse dependencies per query family** (2026-10-18;
   [checks, revisions and collaboration](../design/15-checks-revisions-collaboration.md) §3.3, open question 18;
   [architecture](../design/04-architecture.md) §6.2). `ew-memo` v1 also offers a generic API that returns, per query
   family, the memos whose recorded reads include a given key. It stays ECAD-agnostic. The online check engine
   builds its `rdeps` index from it, so a commit re-evaluates exactly the check scopes whose last evaluation read a
   touched key. The performance spike (G-SP) measures its memory (≤ 40 MB estimated at XL); above budget the engine falls back to
   coarse page and shard keys with re-verification of the matching scopes. *State of the code:* the family-level API
   (`Query::RDEPS`, `Store::dependents`) is specified; not built; the push index, keyed by page-level keys, is built.
2. **"Does not compile" in practice** (2026-10-18, core team; ADR-0001 amendment 1;
   [architecture](../design/04-architecture.md) §3 rule 1). Rust cannot limit visibility to chosen crates, so
   decision 1's guarantee is carried by two facts: the raw read API of `ew-model` exists only with its cargo feature
   `raw-read`, which only `ew-derive`, `ew-commands` and `ew-store` may enable (the feature rule of `cargo xtask rules`); and a
   query receives only `&Q`, which exposes tracked accessors and never the `Model` itself. A crate outside the
   dependency cone of those three cannot name the raw API at all. Because cargo features are additive, crates that
   depend on `ew-derive` compile with the raw API present; for them the guarantee rests on `Q` being the only handle
   a query gets, on review, and on oracle mode.
   Since cycle 6 the source guard, the raw-read rule of `cargo xtask rules`, also covers them (ADR-0001 amendment 2).
3. **`ew-memo` v1 as built** (2026-10-19, core team; decision log ID-81 to ID-83, ID-95, ID-96;
   [architecture](../design/04-architecture.md) §6.2). Decision 4 is implemented with these precisions:
   - **Durability contract.** `advance(rev, d)` records `rev` as the last change of level `d` and of every less
     durable level. `d` must cover the durability of every changed input **both before and after** the change: an
     input moved from library to drawing durability changes a library-level dependency, and the naive rule (the
     level after the change) let a library-durable memo skip its verification wrongly, which the property test
     found. Conversely, every verification that finds a memo green recomputes its durability as the minimum of its
     dependencies' **current** durabilities, so a memo whose input became less durable cannot keep skipping on the
     old level (a stale-memo path found in the review).
   - **Cut-off and eviction.** A cut-off of a held `Eq` value keeps the old `Arc`. An LRU-evicted memo keeps its dependencies and its
     fingerprint, so its dependents can still be verified without recomputing it; when an evicted `Eq` value is
     recomputed because it is read again and its dependencies are unchanged, the new value is treated as unchanged
     (the query is pure), so `changed_at` stays.
   - **Cycles.** A cycle panics in debug builds and is an error (`Cycle`) otherwise; the error leaves the previous
     memo in place.
   - **Oracle.** Oracle mode re-runs memoised reads cold at every depth, not only at the top-level read, and
     checks every memoised read (`Oracle::Every`; the deterministic sample `Oracle::OneIn(n)` went in 0.4.5, when the
     cold twin made the full oracle cheap); mismatches are collected for the caller (`take_mismatches`).
   - **Statistics** are `tracing` events (target `ew_memo::stats`) emitted on `advance`, which also resets the
     commit window.
   - **Forks.** `fork()` is O(1) (`imbl`), and `adopt_if_unchanged` is the decision-5 exception and nothing more.
     "Unchanged" is exact: a fork is adopted only when the store's mutation token still equals the fork's base
     token, and the store's revision and the fork's revision both equal the base revision, so a fork that advanced
     on its own is never adopted.
   - **Determinism.** No hash-map iteration, floating point or clock.
   `ew-derive`'s `Q` does not use `ew-memo` yet: phase 1 runs every family cold behind a no-op `Tracker`, so that
   promoting a family after the spike (decision 3) changes its `POLICY` and the tracker, never the query body.
4. **G-SP outcome: Recycle; incremental connectivity replaces the coarse fallback** (2026-10-20, project owner
   (delegated); decision log ID-218 to ID-226; spike report
   [`spike-g-sp-2026-10.md`](../research/spike-g-sp-2026-10.md); gates §5.1;
   [architecture](../design/04-architecture.md) §6.1 to §6.4). This closes PD-8 and is the amendment G-SP-02 asks
   for.
   - **Outcome.** Recycle: one re-spike of at most four weeks after the reshaped queries below exist. On S, M and L
     evidence the cold global connectivity misses the commit budget of NFR-PERF-05 by 2.6–3× at S, 25–27× at M and
     66–97× at L, and memoising `potential_partition` as one opaque unit is worse than cold (339 ms against 135 ms
     at M), because every drawing edit re-executes it. The folio renumber (NFR-PERF-07) and the open-time proxy
     (NFR-PERF-03) are within budget cold at S, M and L, and so is the affected-only part of the profile change. The causes are of the kind a recycle addresses, and all four are confirmed in the code by the review:
     whole-table reads in `stitch_graph` and `potential_partition`; potential names computed inside the topology
     query; a super-linear wire-property chain whose cause is not yet isolated; and pull verification that is
     O(dependencies), hits included. The XL run (report appendix A.4; medians decide, because concurrent builds
     inflated its tails) confirms the direction: the move commit p99 is 9.24 s (462×, median 2.85 s), the wire
     commit 6.17 s (308×); the folio renumber with page order and tags takes 6.09 ms (1.2×), so at XL it needs the
     planned memos of `page_order` and `device_tag`; the affected-only profile change takes 209 ms (2.1×), a lower
     bound already over the budget, so the wire chain must get cheaper as well; the memo prototype stays over budget
     (partition 7.6× after an unrelated edit, 139–142× after a move or wire; per-page local nets 4.4× with 4,999
     verifications); the open-time proxy passes (2.49 s of 20 s). The oracle found no mismatch (420 comparisons at
     XL). **KT-3 is not triggered**: it applies after the fallback prototype and one recycle, and the XL open time
     is far below its 40 s line. Exit criteria at this outcome: G-SP-01, -02, -03 (S to XL, with predicted values),
     -05 and -06 are met; G-SP-04 (memory) and G-SP-08 (the pilot's size data) are open. The NFR-PERF budgets are
     unchanged; a recycle never relaxes them.
   - **The memo list stays.** Decisions 2 and 3 and the initial policy stand: cold first, memoise where measured,
     under the oracle. The query shapes change as listed below.
   - **Decision 7 is replaced: incremental connectivity.** The fallback "page-scoped dirty flags with coarse
     recomputation" does not meet NFR-PERF-05 as worded, because the coarse recompute of the global part alone
     costs 87 ms at M. Global connectivity becomes component-scoped: the local nets stay one memo per page (one
     page re-executes per edit, within budget at M); the stitch graph and the potential partition are kept per
     connected component; an edit that only adds stitch edges unions components in near-constant time, and an edit
     that removes an edge or changes a page's nets recomputes only the components that held the touched page nets,
     from the per-page nets. The incremental result must equal the cold family, which stays the oracle's reference
     in CI. `ew-memo` makes this possible without knowing ECAD: a family's re-execution may receive its previous
     value and the touched inputs (an incremental re-execution hook), and its result is still checked against
     `run` cold. The detailed algorithm is cycle 9's WP-S1.07 work for the lead programmer.
   - **Decision 4 gains four items, still v1.** (a) **Push invalidation**: `advance` receives the commit's touched
     inputs from the change feed; the memos reachable from them through the reverse-dependency index (amendment 1)
     are marked possibly changed and verified at their next read, and every other memo is re-stamped in O(1) at its
     next read without walking its dependencies. Pull verification alone costs 12 µs per page memo (18.8 ms for the
     1,499 untouched page memos at L, over the budget on its own) and 0.1–0.2 µs per dependency entry. The index is
     keyed by **page-level keys** (page, device shard, table, settings member), as amendment 1 foresees: with
     row-level keys it would hold about 56 MB at XL (0.87 million dependency entries of the two prototyped families
     alone), over its 40 MB budget. (b) **O(1) hits**: a read checks `verified_at` before it clones
     anything; dependency lists sit behind an `Arc`. (c) **Nested memos**: `Q` gets a memo backend, and a read of a
     memoised family inside another records one memo dependency instead of the nested family's flattened reads.
     (d) **Value bytes**: the connectivity families implement `Query::bytes`, so the memory gate counts values and
     not only dependencies.
   - **Query shapes** (architecture §6.4). `potential_names` is split out of `potential_partition`, which keeps the
     topology only; `profile_row_for(attributes)` is a new memo, and `wire_props_of(potential)` reads the profile
     only through it, so a profile edit re-derives the affected potentials only; the project row is read per
     settings member (one projection memo per member with early cut-off, so a colour-profile edit no longer
     invalidates the pairing); `potential_flow(potential)` becomes Cold (a lookup into `potential_flow_bfs`);
     `stitch_graph` reads page-less connections, bridges, interruption-point functions and rail-bonded terminals
     through indexes; the super-linear chain of `physical_wires_of` is fixed before that family is memoised, and
     `physical_wires_of` and `wire_props_of` go under the LRU if their value bytes stay bulky. Granularity rule
     (decision 6) added: **no whole-table read on an interactive path**.
   - **Expectations for the re-test.** The commit of a move or a wire (NFR-PERF-05) is predicted at a few
     milliseconds at L (commit, one page's local nets, the touched components and their names). The profile change
     (NFR-PERF-07) is feasible **only with push invalidation**: the affected-only measurement (56 ms p99 at L
     against 60 ms) is a lower bound, because it leaves out the verification of the about 33,000 unaffected
     `wire_props_of` memos, and pull verification of those alone would exceed the budget at L; at XL even the lower
     bound (209 ms) is over, so the wire-chain fix is needed too. Memory (G-SP-04) is open: the benchmark's peak
     working set, an upper bound that includes the generator's records, is 1.83 GiB at L, over the 1.5 GB of
     NFR-PERF-13, and 5.78 GB at XL, over the 4 GB budget, although the XL run left out the two heaviest
     (super-linear) families, so the true worst case is higher and the XL peak is not comparable with L. The model
     rows are 313 MiB at XL and the prototyped dependency lists 28 MB; the re-spike measures the value bytes per
     family after the wire-chain fix.
   - **Evidence rules, accepted once.** The spike ran on a non-dedicated Windows desktop and clamped a latency
     family to 100 timed samples when its warm-up median exceeded ten times the budget (the row decided by its
     median). Both deviations from [quality](../design/18-quality-security-release.md) §4.3 are accepted as evidence
     for this outcome only, because every gap is an order of magnitude beyond the machine factor (about 1.5–2 to
     BM). The re-test after the recycle runs on a BM-class runner by §4.3.
   - **ADR-0001 is unchanged.** Push invalidation works over the existing row, index-key and table stamps; the
     page-level keys are **required in the reverse-dependency index** (56 MB at XL with row-level keys) and live only
     there, and per-member settings keys are projection memos over the one project-row stamp. Page-scoped stamps in
     `ew-model` remain the fallback, to be proposed as an ADR-0001 amendment only if page-level keys in the index do
     not bring it within 40 MB at XL.
   - **Plan impact** (G-SP-06; work breakdown): WP-S1.05 +3 pw, WP-S1.07 +4 pw and
     WP-S1.08 +0.5 pw (likely); M1 of the plan of record moves from month 15 to month 16 (+3 to +5 weeks on the
     critical chain); the likelihood of SR-7 (R-018) rises. Cycle 9 takes WP-S1.07's incremental connectivity with
     the `ew-memo` integration as its lead item.
5. **The memo engine and the memo backend of `Q` as built** (2026-10-20, project owner (delegated); decision log
   ID-241 to ID-250; WP-S1.07 part 1, reviewed in cycle 9 and all twelve findings fixed in its fix round;
   [architecture](../design/04-architecture.md) §2, §6.2, §6.4). Amendment 4's items (a) to (d) and its incremental
   hook are implemented in `ew-memo`, and `Q` is memoised through it in every `Session`, with these readings:
   - **Re-entrant store.** Every read takes `&self`, and no internal borrow is held while host code runs (a query
     body, `changed_at`, `durability`, `coarse`); a body that calls back into the store through a shared handle
     nests safely, and its reads are attributed to the innermost execution. `ew-derive`'s `MemoStore` keeps this
     state behind shared interior mutability, so **`MemoStore` and `Session` are not `Send`** (a `compile_fail`
     doctest pins it). That is the thread model of
     architecture §2: the `Session` lives on the UI thread, and a job receives an O(1) fork, never the session;
     the job-model work makes the fork it hands out sendable.
   - **Coarse registration keys.** A read is registered in the reverse-dependency index under `Db::coarse` of the
     input, computed in the snapshot the read observed (the page a row is drawn on, a 4,096-way ID or index-key shard, or the read itself for whole tables, whole indexes, the project row and the reserved records). The touch contract: a commit reports, for every put row, its coarse keys before and after the
     change. As first built the registrations were not kept with the memo, so a row that moved to another page left
     a stale registration (over-marking only); the fix round **stores each memo's registrations with it**
     (`Memo::reg`) and replaces them when the memo re-executes, so nothing leaks. Their memory at XL is measured in
     the re-spike.
   - **Marking cost.** `Changes::via` is collected only for incremental families. A **mark epoch** bounds the walk:
     a commit does not re-walk a memo whose mark already walked its readers in the current epoch, and the epoch is
     bumped whenever a mark is cleared without verifying what marked it (a durability skip, or an incremental run
     that left a `via` memo unread). The reserved records count as touched only when they differ.
   - **Part dependencies are the "per connected component" mechanism** of amendment 4. A reader takes one part of a
     producer's value (`get_part`: a potential's topology, an endpoint's potential, a potential's flow entry) and
     is invalidated only when the producer's re-execution declares that part changed (`changed_parts`), or changes
     without declaring parts. Every verification of a reader **recomputes the producers** it depends on, so the
     latent stale path the review found (a green memo keeping old producers after a cut-off) is closed. No family
     reads parts yet; the partition becomes a producer in WP-S1.07 part 2.
   - **Volatile executions; amendment 3 "Cycles" is amended.** Amendment 3 said that a cycle error "leaves the
     previous memo in place". As built, an execution that caught a cycle below it, or read a volatile value, is
     **volatile**: its value depends on the evaluation context, so it is returned but **never kept**, and its
     readers become volatile too. A memoised `Q` therefore re-runs such a value on every read, while a cold `Q`
     caches it for its own lifetime; both return the same value for the same snapshot and order. The store counts
     volatile executions in its statistics (`Counters::volatile`). Debug builds still panic on a cycle unless the
     host turns that off.
   - **Notes are part of the memoised value.** The value of a memoised `ew-derive` family is its value with the
     derivation notes its execution pushed; a hit replays the notes, and cut-off and the oracle compare both (a
     changed note is a changed value). The notes form a shared DAG (`NoteSet`): a reader refers to the note sets of
     the values it read instead of copying them, replays them by reference, and memory counts a note set once, with
     the value that owns it. This closes FT-44.
   - **Memoisation is on by default, under a committed oracle test.** `SessionOptions::memo` is `Off`, `On` (the
     default) or `Oracle` (every memoised read also runs cold); `Session::query` hands out a memoised `Q`, a commit
     advances the store with the touched keys of its change feed, and `query_over(model)` stays cold. Every
     `Memo` and `Memo + LRU` family is memoised, those of `ew-reports` included. The default rests on
     `crates/ew-api/tests/it/memo_oracle.rs`: over 16 edit states of the golden project (moves on and across pages,
     wires, a delete, an override, a rename, renumbers, undo and redo, a colour-profile edit) it reads every key of
     every memoised family twice through memoising `Q`s and once cold, comparing values and notes, and runs the
     same states in `Oracle` mode, every memoised read re-run cold (`Oracle::Every`), in every check.
     The cold reference of the oracle is a cold `Q` over the same snapshot, one per memoising `Q` (its cold twin):
     the checks of one request read each cold value computed once from nothing, not their whole dependency tree
     again per check (2026-12-05).
   - **Stamp content rule.** The `Db` stamp contract is one-sided: every change of what a read observes must change
     its stamp, but a changed stamp with equal content need not be avoided or reported specially. A row put twice
     in one batch bumps an index bucket's stamp without changing its content; that costs a verification, never a
     wrong value. The rule is part of the `Db` contract.
   - **No silent defaults; no history jumps.** `Query::fingerprint` has no default: a family compared by
     fingerprint must implement it (a default of 0 would have cut off every change). `MemoStore::replace` is
     removed: a new history (another lineage of snapshots) needs a new store, and a store never moves to an
     arbitrary snapshot.
   - **Value bytes and the query shapes.** The five connectivity families implement `Query::bytes` (amendment 4
     item (d)), tested on a small wired fixture because `ew-derive`'s golden fixture has no connections,
     and `potential_flow` is Cold, a lookup into `potential_flow_bfs`.
   - **Page order inside pagination.** The connectivity queries (`physical_wires_of`, the potential queries and
     the stitch graph) read `drawn_page_order`, never `page_order`, so they can run inside the report engine's
     pagination without a cycle; the cross-reference token `{page_index}` still reads `page_order`.
   - **Still whole-project**: `stitch_graph` and `potential_partition` are memoised as
     one value each and read whole tables; the hub specification scans every interruption-point group per
     potential, `wire_props_of` parses the profile per potential, the PE rule scans the whole strip per wire end,
     and the bond vias, the interruption-point pairing and the flow BFS are global. Part 2 makes the partition a
     producer (a topology-only value keyed by `PotentialId`, cold = the global algorithm, the incremental
     re-execution a union-find over the affected components), adds `settings_member`, `profile_row_for` and
     `potential_names`, fixes the wire chain and benchmarks on `MemoStore`. The G-SP re-test waits for it.
   - **Licence.** `ew-memo` stays permissive (MIT OR Apache-2.0); `ew-derive` and `ew-api` are GPL-3.0-or-later;
     no dependency was added.
6. **Incremental connectivity as built: the partition as a producer of parts** (2026-10-20, project owner
   (delegated); decision log ID-251 to ID-265; WP-S1.07 part 2, reviewed in cycle 10 with the verdict "accept with
   fixes" and no soundness defect, its cost and memory findings fixed in cycle 10;
   [architecture](../design/04-architecture.md) §3, §6.3, §6.4). Amendment 4's incremental connectivity is built on
   amendment 5's part dependencies, inside `ew-derive`:
   - **Value parts are cut-off firewalls.** `Q::get_value_part` reads the whole value of a family as one part
     (`PartKey::Value`): a commit that marks the family does not mark the reader; only a re-execution that changes
     the value does. It serves the high fan-out values with early cut-off (settings members, profile rows,
     `bond_vias`); a family read this way never declares parts. Every part read also depends on the producer's
     `PartKey::Notes`, because a part reader replays the producer's notes, and a producer that declares the parts
     it changed declares `Notes` whenever its notes changed. The part keys are `Potential` (one potential's
     topology), `Endpoint` (the potential of one endpoint), `Bonds` (the bond records), `BondsOf` (the bonds with
     an end on one potential), `Ip` (the pairing of one interruption point), `Flow` (one potential's flow entry),
     `Value` and `Notes`. `ew-memo` needed no change for them; the fix round added the compaction and guards below.
   - **Producers of parts carry no notes.** An incremental family whose hook re-reads only what changed cannot
     reproduce the notes of what it did not re-read. The topology families (the partition, the index families,
     `ip_pairing`, `ip_info`, `function_links`, `rail_terminal`, `rail_bonds`, `bond_paths`, `potential_flow_bfs`,
     `potential_attrs`) are therefore note-free: what they must report is part of their value, and helper queries
     whose notes belong to their own readers (the default frame of an anchor cell, a structure cycle) run in
     `Q::detached`. The notes are pushed by reader families: `stitch_graph` (the cold reference), `ip_notes`
     (EW-CORE-051), `flow_notes` (EW-POT-001 of pass-through conflicts) and `potential_name` (EW-POT-001 and
     EW-POT-017 of a potential's attributes and definitions). Reading the partition surfaces no notes. Amendment 5's
     rule that notes are part of the memoised value stands.
   - **`Q::detached`** (as fixed). A detached scope shares the request cache of the frame it runs in,
     up to the nearest memo frame: a value computed before the scope is a hit inside it, and a miss inside it is
     cached; the notes pushed inside the scope are dropped from the running query but stay with the cache entry and
     are replayed to a later reader outside the scope, as a fresh evaluation would push them. A cold `Q` thus
     evaluates every (family, key) once (`a_cold_q_evaluates_every_query_once`), and the scope behaves the same in
     a cold and in a memoising `Q`. As first built a scope had a request cache of its own, so the cold path
     re-evaluated the helper queries per interruption point and page, O(interruption points × pages) at XL; that
     hit `MemoMode::Off`, `query_over` (previews and exports), the oracle's cold twin and the benchmark's cold rows.
   - **Names and attributes per potential.** Amendment 4's `potential_names()` is built as two per-potential
     families that read one `Potential` part each: `potential_name(p)` (the canonical name, the aliases, the
     interruption-point names and the name of each signal; it pushes the attribute notes) and `potential_attrs(p)`
     (type, voltage, environment and class with their conflicts; note-free, so a rename does not reach the wire
     properties or the flow). `Signal` gains its interruption points; a signal outside a potential has no name.
   - **The partition per component.** The value is stored per connected component in persistent maps, with the
     incidence the maintenance needs (which component holds an endpoint, the local nets of every page, the links of
     every function in the graph, the index values it was built from). Cut-off is structural equality, with a
     128-bit fingerprint per component as a fast inequality test; there is no whole-value fingerprint. `imbl` 7.0.2
     (MPL-2.0+, already a dependency of `ew-memo` and `ew-model`) becomes a dependency of `ew-derive`.
   - **The incremental hook and its cold fallback.** Cold (`run`, the oracle's reference) is the global algorithm
     of cycle 7. The incremental execution classifies `Changes::via` into touched pages, functions and index
     families, takes their endpoints as seeds, removes the components that held a seed, searches the components
     through the seeds over the current inputs (a reached untouched component is absorbed: an added connection
     unions), recomputes only those from the per-page nets and declares the potentials and endpoints whose topology
     changed. When `via` holds an entry the hook cannot attribute (a direct input read, an unknown family), or is
     absent because it exceeded the 4,096 entries that `ew-memo` collects, the hook runs the cold algorithm and
     **declares the difference** between the previous and the new value, so its readers stay exact. A bulk device
     edit at L takes this path today.
   - **What is incremental.** `page_local_nets` per page (it reads `bond_vias` as a value part); the index families
     `page_ids`, `pageless_links`, `ip_functions`, `def_points`, `bond_index` and `rail_terminals`, which re-select
     only the touched rows of their table; the per-key memos `settings_member`, `profile_row_for`, `end_class`,
     `ip_info`, `function_links`, `rail_terminal`, `potential_name` and `potential_attrs`; `ip_pairing`, which keeps
     its value when no point changed and is a producer of `Ip` parts; `rail_bonds`, which keeps its value when no
     terminal value changed; and the partition. **Still whole-project:** `stitch_graph` (kept as the cold reference,
     read by tests only); `potential_flow_bfs`, which keeps its value when neither the partition nor an attribute it
     read changed and otherwise runs the BFS whole (a producer of `Flow` parts); the re-pairing of `ip_pairing`
     after a change; `bond_paths`, `bond_vias` and `rail_bonds` (small); and the report kinds, which read the whole
     partition.
   - **Value bytes** (as fixed; *State of the code:* `Query::bytes`, `HeapBytes` and the LRU are specified for 1.0; not built; `Store::memory` counts memos and dependency entries only). `Query::bytes` walked the whole value on every execution, cut-offs
     included (at XL about two million partition entries). Now `ew-memo` asks for it only when a family with an LRU
     budget writes a value (a cut-off keeps the old bytes); every other family's bytes are computed on demand when
     `Store::memory` reports. The incremental producers keep running estimates that their hooks update (the index
     families through `Index::set`, the partition per component, page list and bonds), and `ip_pairing` and
     `potential_flow_bfs` count theirs once when built, so their `bytes` is O(1). Amendment 4 item (d) stands: the
     memory gate counts values.
   - **Compaction and collection** (as fixed; `ew-memo` additions). `Store::forget` and
     `Store::drop_carried` (also on `Cx`) let a producer forget the dependencies of deleted keys and drop every
     carried dependency before it rebuilds whole (the index families drop theirs, because the table stamp covers
     every row; the partition forgets the nets of deleted pages and the links of functions that left the graph). A
     declared part that no memo reads keeps no stamp, and a stamp goes when its last reader unregisters. Every
     advance collects orphans: a memo with no reader left, which lost its last reader or was marked, and which the
     host did not read in the revision just closed, is dropped with its registrations, marks, part stamps and LRU
     entry (`Counters::collected`; incremental families are exempt). Collected slots stay interned, so the store is
     bounded by the distinct keys ever read (slot reuse is follow-up task FT-126). The review measured the growth
     before the fix over 300 page create and delete cycles: the partition's dependencies from 110 to 410, those of
     `page_ids` from 1 to 301, the `page_local_nets` memos from 13 to 313 and the push index from 9,526 to 10,726
     entries; after it the committed test holds every count flat (110, 2, 14 and 1,065).
   - **Engine guards.** Two trait constants are enforced by debug guards: `Query::PRODUCER` (only a producer
     declares parts, and a value-part read is never of a producer) and `Query::NOTE_FREE` (true by default for an
     incremental family, which then pushes no note). `a_part_reader_follows_the_producers_notes` tests the `Notes`
     part. The note families `ip_notes` and `flow_notes` are read whole as value parts, so their fan-out is bounded
     by the cut-off; keying them per point and per potential is a design decision about which notes one reader
     shows.
   - **Forks.** `MemoStore::fork` is public: an O(1) snapshot for a benchmark sample or a job. A fork advances only
     along its own descendants (snapshots derived from the one it was taken at), never touches the store it came
     from, and returns its memos only through adopt-if-unchanged (decision 5).
   - **The profile key.** `ProfileKey` orders and hashes by a canonical tuple (a known variant by its index, an
     unknown one by the text of its value), because the `ew-schema` enums with an `Unknown` variant are neither
     `Ord` nor `Hash`; `ew-schema` is unchanged.
   - **Caches outside equality.** The pairing, the rail joins and the flow keep in their values the inputs their
     hooks compare; these caches are excluded from equality, so they never defeat a cut-off. The flow's notes
     became `conflicts` in its value, reported by `flow_notes`.
   - **Evidence.** `crates/ew-api/tests/it/memo_oracle.rs` covers 20 edit states; the property test
     `crates/ew-derive/tests/it/incremental_partition.rs` compares the incremental with the cold partition over 36
     generated cases; an engine test pins amendment 5's mark-epoch rule for an incremental execution that leaves a
     `via` memo unread. The review's eight groups of adversarial probes (splits, joins, page delete, undo and redo
     across a split, bridge re-add, star and chain pairing, rename and delete, bond via moves, a flow direction flip,
     a strip move, a cascaded delete, a four-member chain group) matched cold, and none fell back to the cold
     algorithm. The spike benchmark runs on `MemoStore` (one smoke run, not evidence) with the composite NFR-PERF-05
     family (`memo.composite.move`, `.wire`: the partition, the names and the cross-reference texts after the edit),
     notes compared by its oracle, and timed samples on the second commit of a fork; the G-SP re-test runs it on a
     BM-class runner.
7. **Orphan collection keeps the memos of live keys** (2026-10-21, project owner (delegated); decision log ID-297;
   follow-up task FT-157). Amendment 6's collection was too aggressive: a memo read only by the host was dropped after
   one unread revision following a mark, cascading to its unshared dependencies. On the golden project one
   representation move discarded 96 `device_part_lines` and 73 `device_tag` memos that would have verified cheaply at
   the next export. The policy becomes:
   - **A memo is collected only when its key is dead or its family's LRU budget evicts it.** An unread memo of a
     live key is kept: it costs memory, which the LRU budgets and the memory gate govern (amendment 4 item (d)), and it
     verifies cheaply on its next read. Collection no longer cascades by readership; a dependency of a collected memo
     is collected only when its own key is dead.
   - **Dead keys.** A key is dead when it names a record that the closing revision deleted: the host passes the
     deleted record IDs of each commit, and `ew-derive` maps a record kind to the families keyed by it. For families
     keyed by derived identities (potentials, profile rows), the producer that mints them retires a key through
     `Store::forget`, as the partition already does for the nets of deleted pages. `ew-memo` stays generic: liveness
     reaches it as key lists, never as ECAD knowledge.
   - **Rejected: a grace period** (collect an orphan after k unread revisions). Its right value depends on the
     front-end's read pattern, and it would still discard the export-only memos that motivated the change.
   - **Unchanged.** The 300-cycle growth test of amendment 6 must stay flat (its page memos are keyed by deleted
     pages); collected slots stay interned until FT-126.

## Consequences

### Positive

- The engine shrinks to about 1.5–2.5 kLOC, owned by two people by M1. Most contributors never touch it.
- Early cut-off keeps a wire edit on folio 102 from touching folio 203, and lets an unchanged display-list layer keep
  its GPU buffers (ADR-0015).
- Jobs never block edits and are never invalidated by them: a job works on a read-only memo snapshot plus a
  job-local overlay that is dropped at the end.
- Memo bugs are diagnosable:
  - **oracle mode** in CI, debug builds and nightly runs recomputes sampled queries cold after each transaction
    (all of them nightly) and compares;
  - `ew verify-derived` recomputes everything cold;
  - `ew query <name> <key> --explain` prints the dependency trail, memo state and provenance (FR-EXT-005,
    FR-UI-011).

### Negative

- EW owns a memo engine. Its correctness rests on the oracle, the command-sequence fuzzer and the access rules.
- There is no parallel speed-up on the interactive path. Global connectivity remains the hotspot at 5–10 ms per
  committed wire edit in the XL-A estimate case; live highlighting during a drag uses page-local nets only.
- Promotion decisions need profiling infrastructure before the performance spike (G-SP): the synthetic S/M/L/XL
  fixtures and the perf gate (ADR-0022). The date of the spike is the plan's (global plan
  §14, PD-8; milestones.csv), not a calendar week of the spine.
- Memory must be actively policed (granularity rules, LRU, memory gate).

## Alternatives considered

| Alternative | Why rejected |
|---|---|
| **salsa 0.28.5** | Writes cancel or block readers, which conflicts with snapshot exports during editing; inputs would duplicate the imbl tables; 0.x API churn |
| **Proposal A's full engine** | Parallel fork evaluation and memo merge-back are subtle; about 4 kLOC of novel critical-path code with a bus factor of one |
| **Hand-declared service invalidation everywhere** (D) | A missed invalidation is a stale value: freshness by discipline |
| **Cold only, forever** | Likely to meet S/M budgets but not L/XL ones (estimate). It stays the default and the per-query fallback |
| **ECS change detection** (B) | Rejected with the substrate in ADR-0001 |

## Related

- **ADRs:** [ADR-0001](0001-core-model-persistent-maps.md), [ADR-0003](0003-freshness-contract.md),
  [ADR-0008](0008-transactions-undo-preview.md), [ADR-0015](0015-display-list-renderers-pdf.md), [ADR-0022](0022-platform-matrix-and-performance-budgets.md),
  [ADR-0024](0024-licence-set-and-permissive-gpl-boundary.md).
- **Design:** [architecture](../design/04-architecture.md) §2, §6, §13, §16 (risks 1–4), [roadmap](../../ROADMAP.md);
  [quality, security and release](../design/18-quality-security-release.md) §3–§4.
- **Requirements:** FR-EXT-005, FR-UI-011, NFR-PERF-04, NFR-PERF-05, NFR-PERF-07, NFR-PERF-13, NFR-PERF-20,
  NFR-REL-08, NFR-MAINT-07.
