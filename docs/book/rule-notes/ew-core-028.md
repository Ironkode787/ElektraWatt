## What it checks

A title page whose frame prints a field of the project that nobody filled in: the job's name on the drawings, the
document title, the long description, the drawing number, the job number, the date it was made or the name of a person
or a company. One finding per title page, which names the fields in the order of their cells. The project's description
stands for the long description while that is empty, so either of the two fills that cell. The address under a name,
the logo and the company's notice are not judged.

## Why

A cell without a value prints nothing, and a PDF shows it only when it is made: a title page without a name on it looks
like a mistake to the person who receives it.

## Standard

No standard: a project-hygiene rule.

## Example

In a new project with a title page, open the project's Properties and clear Name on the drawings.

## How to fix

Right-click the finding and choose **Fill in the title page…**, or choose **Page ▸ Title block fields…** on the title
page: the form lists every field the page prints. A field that no page of yours needs goes with its cell in **Page ▸
Frame ▸ Edit frame**.

## Waiving

Waive it when the cell is meant to stay empty. The finding is an info while you draw and a warning in the check before a
delivery; it does not block a release.
