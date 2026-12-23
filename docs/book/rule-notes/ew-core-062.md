## What it checks

A text in a cell of a PLC card (a channel's address with the function text of the device wired to it) that is too long
for the cell. The texts of a card are wrapped at their words and made smaller together as far as they stay readable. A
text with a word wider than its cell is then made smaller by itself; it is named here where its capitals print lower
than 1.2 mm on paper, or where it runs out of the cell even at half its size. One finding per text, shown on the page.

## Why

A text that small cannot be read on the printed page, and one that runs out of its cell prints on its neighbour's or
out of the card.

## Standard

No standard: a project-hygiene rule.

## Example

Give a sensor wired to a card of sixteen inputs the function text "Temperatuurbewakingsrelais": the word is twice as wide
as its cell.

## How to fix

Shorten the function text, or set a space where the long word may break: each part then takes a line of its own. A card
whose pins stand further apart has wider cells. There is no quick fix.

## Waiving

Waive it when the text is readable on the paper size you print on.
