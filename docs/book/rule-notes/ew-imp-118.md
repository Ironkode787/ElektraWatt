## What it checks

A QElectroTech junction where the importer assumed star wiring.

It is an import finding: the importer recorded it in the project's import run, and it appears in that import's
migration report, which the `migration` and `full` schemes show; `pre-delivery` leaves it out. Where a live rule
reports the same condition on the same records, the report shows the live rule's row, with this code as its origin.

## Why

The migration report is the list of everything an import changed, guessed or left out, so that you can review the
result before you work on in EW. The source does not say how the wires at a junction run.

## Standard

No standard: a project-hygiene rule.

## Example

Import a QElectroTech project with a junction of three conductors.

## How to fix

Right-click the junction and choose Junction sequence…; its Wiring row in Properties opens the same dialog. There is no
quick fix.

## Waiving

Waive the finding once you have reviewed it and accept what the importer did; the waiver records the review. Prefer
fixing where the hint offers a fix.
