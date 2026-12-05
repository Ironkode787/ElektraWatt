# Reports, forms and page output

**Status:** Draft v0.1 · **Date:** 2026-10-18 · **Part of:** ElektraWatt design document set

> **Anonymization note:** dates and the manufacturing year of the reference project in this document are synthetic placeholders, not the original values.

**Purpose.** This document specifies how ElektraWatt (EW) turns the model into documents. It covers the built-in
report kinds and user SQL reports, the declarative forms engine (report forms, frames, title blocks, cover pages),
report blocks whose pages are derived and join the page order, and the single display-list pipeline that feeds
PDF/A-2b, SVG, PNG, DXF and printing, plus XLSX/CSV tables from the same row source. It elaborates the REP and OUT
areas of [02a](02a-requirements-core.md) and the output side of I18N in [02b](02b-requirements-extended.md), within
the accepted [architecture](04-architecture.md) (§8, §10.2, §11; ADR-0015, ADR-0017, ADR-0018).

**Where each section lives.** The section numbers are the ones the code and the other documents cite.

| Section | File |
|---|---|
| [§1. Scope and context](09-reports-forms.md#1-scope-and-context) | [report blocks, rows, forms and pagination](09-reports-forms.md) |
| [§2. Concepts and data](09-reports-forms.md#2-concepts-and-data) | [report blocks, rows, forms and pagination](09-reports-forms.md) |
| [§2.5 `FormDef`](09-forms.md#25-formdef) | [forms, placeholders, frames and text styles](09-forms.md) |
| [§2.6 Placeholders](09-forms.md#26-placeholders) | [forms, placeholders, frames and text styles](09-forms.md) |
| [§2.7 Frames and title blocks](09-forms.md#27-frames-and-title-blocks) | [forms, placeholders, frames and text styles](09-forms.md) |
| [§2.8 Text styles and fonts](09-forms.md#28-text-styles-and-fonts) | [forms, placeholders, frames and text styles](09-forms.md) |
| [§2.10 Fields of the project's own](09-frames.md#210-fields-of-the-projects-own) | [the frame and its title block, changed by a person](09-frames.md) |
| [§3. Behaviour and rules](09-reports-forms.md#3-behaviour-and-rules) | [report blocks, rows, forms and pagination](09-reports-forms.md) |
| [§3.9 Changing a frame and its title block](09-frames.md#39-changing-a-frame-and-its-title-block) | [the frame and its title block, changed by a person](09-frames.md) |
| [§4. Page output pipeline](09-output.md#4-page-output-pipeline) | [the page output pipeline and exports](09-output.md) |
| [§5. UI and UX touchpoints](09-output.md#5-ui-and-ux-touchpoints) | [the page output pipeline and exports](09-output.md) |
| [§6. Outputs](09-output.md#6-outputs) | [the page output pipeline and exports](09-output.md) |
| [§7. Edge cases and pitfalls](09-output.md#7-edge-cases-and-pitfalls) | [the page output pipeline and exports](09-output.md) |
| [§8. The tests](09-output.md#8-the-tests) | [the page output pipeline and exports](09-output.md) |
