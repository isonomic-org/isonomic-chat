// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Comma-separated values as a table the person can sort.

use crate::widgets::one_order;
use ui::extra::sortable_table::{SortableTable, TableColumn, TableRow, read_number};
use ui::prelude::*;
use ui::{AnyElement, App, ElementId, Window};

/// The rows on a page of it.
const PAGE: usize = 50;
/// The most cells drawn as a table; a larger one is shown as its text.
const CELLS: usize = 20_000;
/// The most columns, likewise.
const COLUMNS: usize = 100;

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

/// A table read once from its text.
pub(super) struct Sheet {
    columns: Vec<TableColumn>,
    rows: Vec<TableRow>,
}

impl Sheet {
    /// The first row names the columns. Every row gets as many cells as the
    /// longest. None when that would be more than [`CELLS`] or [`COLUMNS`].
    pub(super) fn read(text: &str) -> Option<Self> {
        let mut rows = read_csv(text);
        let width = rows.iter().map(Vec::len).max().unwrap_or_default();
        if width > COLUMNS || width.saturating_mul(rows.len()) > CELLS {
            return None;
        }
        rows.iter_mut()
            .for_each(|row| row.resize(width, String::new()));
        let mut rows = rows.into_iter();
        let titles = rows.next().unwrap_or_default();
        let rows: Vec<Vec<String>> = rows.collect();
        let numeric = |column: usize| {
            let mut cells = rows.iter().map(|row| row[column].trim()).peekable();
            cells.peek().is_some()
                && cells.all(|cell| cell.is_empty() || read_number(cell).is_some())
        };
        let columns = titles.into_iter().enumerate();
        let columns = columns.map(|(n, title)| match numeric(n) {
            true => TableColumn::number(title),
            false => TableColumn::text(title),
        });
        let columns: Vec<TableColumn> = columns.collect();
        let rows = rows.iter().enumerate().map(|(n, row)| {
            let cells = row.iter().map(String::as_str).collect();
            TableRow::new(format!("r{n}"), cells)
        });
        let mut rows: Vec<TableRow> = rows.collect();
        one_order(&columns, &mut rows);
        Some(Self { columns, rows })
    }

    pub(super) fn draw(
        &self,
        id: ElementId,
        sort: Option<(usize, bool)>,
        on_sort: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        SortableTable::new(id, self.columns.clone(), self.rows.clone())
            .when(self.rows.len() > PAGE, |table| table.page_size(PAGE))
            .sort(sort)
            .on_sort(on_sort)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{Sheet, read_csv};
    use ui::extra::sortable_table::sorted_order;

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

    /// A sort may panic on cells without one order.
    #[test]
    fn a_column_of_words_and_numbers_sorts_as_text() {
        let places = ["Room", "Stage", "Cake", "Sound check", "Hall", "Book"];
        let cell = |n: usize| match n % 3 {
            0 => places[n % 6].to_owned(),
            _ => format!("{} {}", places[n % 6], (n * 37) % 23),
        };
        let lines: String = (0..200).map(|n| format!("{},{n}\n", cell(n))).collect();
        let sheet = Sheet::read(&format!("Place,Cost\n{lines}Hall,\n")).expect("a table");
        let sorted = |column: usize| -> Vec<String> {
            let order = sorted_order(&sheet.rows, column, true).into_iter();
            order
                .map(|n| sheet.rows[n].cells[column].to_lowercase())
                .collect()
        };
        assert!(sorted(0).is_sorted());
        let costs = sorted(1);
        assert_eq!((costs[0].as_str(), costs[200].as_str()), ("", "199"));
    }

    #[test]
    fn a_table_too_large_to_draw_is_not_read() {
        assert!(Sheet::read("a,b\n1").is_some_and(|sheet| sheet.rows.len() == 1));
        let wide = format!("a{}\n{}", ",".repeat(1_000), "x\n".repeat(1_000));
        assert!(Sheet::read(&wide).is_none());
        assert!(Sheet::read(&",x".repeat(101)).is_none());
    }
}
