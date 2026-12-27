## What it checks

An element QElectroTech says too little of to know what it is, imported as a box with its pins.

It is an import finding: the importer recorded it in the project's import run, and it appears in that import's
migration report, which the `migration` and `full` schemes show; `pre-delivery` leaves it out. Where a live rule
reports the same condition on the same records, the report shows the live rule's row, with this code as its origin.

## Why

The migration report is the list of everything an import changed, guessed or left out, so that you can review the
result before you work on in EW. A black box has pins but no function, so rules that need a function do not see it.

## Standard

No standard: a project-hygiene rule.

## Example

Import a QElectroTech project with an element of the "simple" type.

## How to fix

Click the element on its page and choose **Set function…** in its Properties: say which function it is and which pin each
of its points is. Every element drawn with the same symbol follows, and parts of that kind can then be chosen for it.
There is no quick fix; the finding stays as the import's record.

## Waiving

Waive the finding once you have reviewed it and accept what the importer did; the waiver records the review. Prefer
fixing where the hint offers a fix.
