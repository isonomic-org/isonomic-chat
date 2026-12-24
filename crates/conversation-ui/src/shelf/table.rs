// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Comma-separated values as a table the person can sort.

use ui::extra::sortable_table::{SortableTable, TableColumn, TableRow, read_number};
use ui::prelude::*;
use ui::{AnyElement, ElementId, SharedString};

/// The rows on a page of it.
const PAGE: usize = 50;

/// The rows of comma-separated text: cells in double quotes may have
/// commas, line ends and doubled quotes in them. Empty lines are left out.
pub fn read_csv(text: &str) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut cell) = (Vec::new(), Vec::new(), String::new());
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if cell.trim().is_empty() => {
                cell.clear();
                quoted = true;
            }
            ',' if !quoted => row.push(std::mem::take(&mut cell)),
            '\r' if !quoted && chars.peek() == Some(&'\n') => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows.retain(|row| row.iter().any(|cell| !cell.trim().is_empty()));
    rows
}

/// The first row names the columns. Every row gets as many cells as the
/// longest.
pub(super) fn draw(id: ElementId, text: &SharedString) -> AnyElement {
    let mut rows = read_csv(text);
    let width = rows.iter().map(Vec::len).max().unwrap_or_default();
    rows.iter_mut()
        .for_each(|row| row.resize(width, String::new()));
    let mut rows = rows.into_iter();
    let titles = rows.next().unwrap_or_default();
    let rows: Vec<Vec<String>> = rows.collect();
    let numeric = |column: usize| {
        let mut cells = rows.iter().map(|row| row[column].trim()).peekable();
        cells.peek().is_some() && cells.all(|cell| cell.is_empty() || read_number(cell).is_some())
    };
    let columns = titles
        .into_iter()
        .enumerate()
        .map(|(n, title)| match numeric(n) {
            true => TableColumn::number(title),
            false => TableColumn::text(title),
        });
    let columns = columns.collect();
    let rows = rows.iter().enumerate().map(|(n, row)| {
        let cells = row.iter().map(String::as_str).collect();
        TableRow::new(format!("r{n}"), cells)
    });
    SortableTable::new(id, columns, rows.collect())
        .page_size(PAGE)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::read_csv;

    #[test]
    fn cells_are_read_with_their_quotes() {
        let text = "Name,Note\r\n\"Gal, Dana\",\"said \"\"yes\"\"\ntwice\"\n\n4\" pipe,\n";
        let want = [
            vec!["Name", "Note"],
            vec!["Gal, Dana", "said \"yes\"\ntwice"],
            vec!["4\" pipe", ""],
        ];
        assert_eq!(read_csv(text), want);
        assert!(read_csv(" \n").is_empty());
        assert_eq!(read_csv("a,b"), [["a", "b"]]);
    }
}
