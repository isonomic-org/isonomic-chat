// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! `show_table`: a table the person can sort, on SortableTable.

use conversation_model::schema::Value;
use serde::Deserialize;
use ui::extra::sortable_table::{SortableTable, TableColumn, TableRow};
use ui::prelude::*;
use ui::{AnyElement, App};

use super::{BindError, WidgetBinding, WidgetContext, WidgetProps, parse, titled};

pub(super) struct Table;

#[derive(Deserialize)]
struct Input {
    title: Option<String>,
    columns: Vec<Column>,
    rows: Vec<Vec<String>>,
    sort: Option<Sort>,
}

#[derive(Deserialize)]
struct Column {
    title: String,
    #[serde(default)]
    numeric: bool,
    #[serde(default)]
    total: bool,
}

#[derive(Deserialize)]
struct Sort {
    column: usize,
    ascending: Option<bool>,
}

/// Make every column sort one way: the table's order goes by number where
/// two cells have one and by text otherwise, and a column that mixes the
/// two has no order, which a sort may panic on. A text column keeps its
/// numbers only when every cell is one. In a number column a cell without
/// one comes first, or counts as 0 where the column is totalled.
pub(crate) fn one_order(columns: &[TableColumn], rows: &mut [TableRow]) {
    for (index, column) in columns.iter().enumerate() {
        // Its value too: that is what the table sorts by.
        let number = |row: &TableRow| {
            row.values.get(index).is_some_and(Option::is_some)
                && row.cells.get(index).is_some_and(|cell| is_number(cell))
        };
        if !column.numeric && rows.iter().all(number) {
            continue;
        }
        let none = if column.total { 0. } else { f64::MIN };
        for value in rows.iter_mut().filter_map(|row| row.values.get_mut(index)) {
            *value = column.numeric.then(|| value.unwrap_or(none));
        }
    }
}

/// Whether a cell is a number and nothing else but its sign, its commas
/// and a mark before or after it. "Q1 2026" has digits and is text.
fn is_number(cell: &str) -> bool {
    let bare = cell.trim().trim_start_matches(['-', '+', '$', '€', '£']);
    let bare = bare.trim_end_matches('%').trim().replace(',', "");
    let digits = bare.chars().all(|c| c.is_ascii_digit() || c == '.');
    digits && bare.parse::<f64>().is_ok()
}

/// The table's props.
#[derive(Clone, Debug, PartialEq)]
pub struct TableProps {
    /// Its title.
    pub title: Option<String>,
    /// Its columns.
    pub columns: Vec<TableColumn>,
    /// Its rows, each as many cells as there are columns.
    pub rows: Vec<TableRow>,
    /// The sort the model asked for.
    pub sort: Option<(usize, bool)>,
}

impl WidgetBinding for Table {
    fn name(&self) -> &'static str {
        "show_table"
    }

    fn props(&self, input: &Value) -> Result<WidgetProps, BindError> {
        let input: Input = parse(input)?;
        let count = input.columns.len();
        if count == 0 {
            return Err(BindError("no columns".into()));
        }
        if let Some(row) = input.rows.iter().position(|row| row.len() != count) {
            return Err(BindError(format!(
                "rows[{row}] has the wrong number of cells"
            )));
        }
        if input.sort.as_ref().is_some_and(|sort| sort.column >= count) {
            return Err(BindError("sort.column is past the last column".into()));
        }
        let columns: Vec<TableColumn> = input
            .columns
            .iter()
            .map(|column| {
                let mut out = if column.numeric {
                    TableColumn::number(column.title.clone())
                } else {
                    TableColumn::text(column.title.clone())
                };
                // A total only on a number column.
                if column.total && column.numeric {
                    out = out.totalled();
                }
                out
            })
            .collect();
        let mut rows: Vec<TableRow> = input
            .rows
            .iter()
            .enumerate()
            .map(|(index, cells)| {
                TableRow::new(
                    format!("r{index}"),
                    cells.iter().map(String::as_str).collect(),
                )
            })
            .collect();
        one_order(&columns, &mut rows);
        Ok(WidgetProps::new(TableProps {
            title: input.title,
            columns,
            rows,
            sort: input
                .sort
                .map(|sort| (sort.column, sort.ascending.unwrap_or(true))),
        }))
    }

    fn render(&self, props: &WidgetProps, cx: &WidgetContext, app: &App) -> AnyElement {
        let Some(props) = props.get::<TableProps>() else {
            return ui::Empty.into_any_element();
        };
        // The person's sort, else the model's. Sorting is the view's own
        // state: nothing goes back to the model.
        let mut table =
            SortableTable::new(cx.id.clone(), props.columns.clone(), props.rows.clone())
                .sort(cx.sort.or(props.sort))
                .empty(cx.copy.empty_table.clone());
        if let Some(on_sort) = cx.on_sort.clone() {
            table = table.on_sort(move |column, window, app| on_sort(column, window, app));
        }
        titled(props.title.as_deref(), table.into_any_element(), app)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ordered(column: TableColumn, cells: &[&str]) -> Vec<Option<f64>> {
        let row = |cell: &&str| TableRow::new("r", vec![*cell]);
        let mut rows: Vec<TableRow> = cells.iter().map(row).collect();
        one_order(&[column], &mut rows);
        rows.iter().map(|row| row.values[0]).collect()
    }

    #[test]
    fn a_column_is_sorted_as_numbers_or_as_text_never_as_both() {
        let [one, two, ten] = [1., 2., 10.].map(Some);
        let text = || TableColumn::text("n");
        let number = || TableColumn::number("n");
        assert_eq!(ordered(text(), &["10", "1", "2"]), [ten, one, two]);
        assert_eq!(ordered(text(), &["10", "none", "2"]), [None; 3]);
        assert_eq!(ordered(text(), &["Q1 2026", "Q4 2025"]), [None; 2]);
        assert_eq!(ordered(text(), &["--5", "$1200", "5"]), [None; 3]);
        let money = ["$1,200", "-3%"];
        assert_eq!(ordered(text(), &money), [Some(1_200.), Some(-3.)]);
        assert_eq!(ordered(number(), &["10", "none"]), [ten, Some(f64::MIN)]);
        let totalled = number().totalled();
        assert_eq!(ordered(totalled, &["10", "none"]), [ten, Some(0.)]);
    }
}
