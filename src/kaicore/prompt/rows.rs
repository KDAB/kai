/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/
use std::collections::HashSet;
use std::ops::Range;

use super::multiselect::MultiSelectLayout;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Row {
    Header {
        label: String,
        expanded: bool,
        children: Range<usize>,
    },
    Leaf {
        item: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum GroupMark {
    Full,
    Empty,
    Partial,
}

pub(super) fn build_rows(
    labels: &[&str],
    layout: MultiSelectLayout,
    collapsed: &HashSet<String>,
) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut open_header = None;
    for (item, label) in labels.iter().enumerate() {
        append_row(&mut rows, &mut open_header, item, label, layout, collapsed);
    }
    rows
}

/// Adds the rows for `item`, which must come right after the items already in `rows`,
/// in constant time. `open_header` is the row of the last group's header: pass `None`
/// for a new list and keep passing the same variable for the following items.
pub(super) fn append_row(
    rows: &mut Vec<Row>,
    open_header: &mut Option<usize>,
    item: usize,
    label: &str,
    layout: MultiSelectLayout,
    collapsed: &HashSet<String>,
) {
    // An item without a group (the "All of the above" sentinel) stands alone.
    if layout == MultiSelectLayout::List || label.is_empty() {
        rows.push(Row::Leaf { item });
        return;
    }

    // Only consecutive items with the same label share a group.
    if let Some(Row::Header {
        label: open_label,
        expanded,
        children,
    }) = open_header.and_then(|header| rows.get_mut(header))
        && open_label == label
        && children.end == item
    {
        children.end += 1;
        if *expanded {
            rows.push(Row::Leaf { item });
        }
        return;
    }

    let expanded = !collapsed.contains(label);
    *open_header = Some(rows.len());
    rows.push(Row::Header {
        label: label.to_string(),
        expanded,
        children: item..item + 1,
    });
    if expanded {
        rows.push(Row::Leaf { item });
    }
}

pub(super) fn group_mark(children: &Range<usize>, selection: &[usize]) -> GroupMark {
    let lo = selection.partition_point(|&x| x < children.start);
    let hi = selection.partition_point(|&x| x < children.end);
    let count = hi - lo;
    if count == 0 {
        GroupMark::Empty
    } else if count == children.len() {
        GroupMark::Full
    } else {
        GroupMark::Partial
    }
}

pub(super) fn header_of(rows: &[Row], row: usize) -> Option<usize> {
    match rows.get(row)? {
        Row::Header { .. } => Some(row),
        Row::Leaf { item } => {
            let index = rows[..row]
                .iter()
                .rposition(|r| matches!(r, Row::Header { .. }))?;

            match &rows[index] {
                Row::Header { children, .. } if children.contains(item) => Some(index),
                _ => None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LABELS: [&str; 6] = ["Build", "Build", "Review", "Review", "Test", ""];

    fn collapsed(labels: &[&str]) -> HashSet<String> {
        labels.iter().map(|label| label.to_string()).collect()
    }

    fn header(label: &str, expanded: bool, children: Range<usize>) -> Row {
        Row::Header {
            label: label.to_string(),
            expanded,
            children,
        }
    }

    fn leaf(item: usize) -> Row {
        Row::Leaf { item }
    }

    #[test]
    fn tree_emits_one_header_per_group() {
        let rows = build_rows(&LABELS, MultiSelectLayout::Tree, &collapsed(&[]));
        assert_eq!(
            rows,
            [
                header("Build", true, 0..2),
                leaf(0),
                leaf(1),
                header("Review", true, 2..4),
                leaf(2),
                leaf(3),
                header("Test", true, 4..5),
                leaf(4),
                leaf(5),
            ]
        );
    }

    #[test]
    fn collapsed_group_hides_its_leaves_without_shifting_items() {
        let rows = build_rows(&LABELS, MultiSelectLayout::Tree, &collapsed(&["Review"]));
        assert_eq!(
            rows,
            [
                header("Build", true, 0..2),
                leaf(0),
                leaf(1),
                header("Review", false, 2..4),
                header("Test", true, 4..5),
                leaf(4),
                leaf(5),
            ]
        );
    }

    #[test]
    fn list_layout_ignores_groups() {
        let rows = build_rows(&LABELS, MultiSelectLayout::List, &collapsed(&["Review"]));
        assert_eq!(rows, (0..6).map(leaf).collect::<Vec<_>>());
    }

    #[test]
    fn empty_label_is_a_loose_leaf() {
        let rows = build_rows(&["Build", ""], MultiSelectLayout::Tree, &collapsed(&[]));
        assert_eq!(rows, [header("Build", true, 0..1), leaf(0), leaf(1)]);
    }

    #[test]
    fn no_items_no_rows() {
        for layout in [MultiSelectLayout::List, MultiSelectLayout::Tree] {
            assert_eq!(build_rows(&[], layout, &collapsed(&[])), [], "{layout:?}");
        }
    }

    #[test]
    fn header_of_a_header_is_itself() {
        let rows = build_rows(&LABELS, MultiSelectLayout::Tree, &collapsed(&[]));
        for row in [0, 3, 6] {
            assert_eq!(header_of(&rows, row), Some(row), "row {row}");
        }
    }

    #[test]
    fn header_of_a_leaf_is_its_group_header() {
        let rows = build_rows(&LABELS, MultiSelectLayout::Tree, &collapsed(&[]));
        // The first leaf of each group sits right below its header.
        assert_eq!(header_of(&rows, 1), Some(0));
        assert_eq!(header_of(&rows, 2), Some(0));
        assert_eq!(header_of(&rows, 4), Some(3));
        assert_eq!(header_of(&rows, 5), Some(3));
        assert_eq!(header_of(&rows, 7), Some(6));
    }

    #[test]
    fn header_of_skips_collapsed_groups() {
        let rows = build_rows(&LABELS, MultiSelectLayout::Tree, &collapsed(&["Review"]));
        assert_eq!(header_of(&rows, 3), Some(3));
        assert_eq!(header_of(&rows, 5), Some(4));
    }

    #[test]
    fn header_of_a_loose_leaf_is_none() {
        let rows = build_rows(&LABELS, MultiSelectLayout::Tree, &collapsed(&[]));
        // The sentinel follows the "Test" group but does not belong to it.
        assert_eq!(header_of(&rows, 8), None);

        let rows = build_rows(&["", "Build"], MultiSelectLayout::Tree, &collapsed(&[]));
        assert_eq!(header_of(&rows, 0), None);
    }

    #[test]
    fn header_of_in_list_layout_is_none() {
        let rows = build_rows(&LABELS, MultiSelectLayout::List, &collapsed(&[]));
        for row in 0..rows.len() {
            assert_eq!(header_of(&rows, row), None, "row {row}");
        }
    }

    #[test]
    fn header_of_out_of_range_is_none() {
        let rows = build_rows(&LABELS, MultiSelectLayout::Tree, &collapsed(&[]));
        assert_eq!(header_of(&rows, rows.len()), None);
        assert_eq!(header_of(&[], 0), None);
    }

    #[test]
    fn group_mark_empty_when_no_child_is_selected() {
        assert_eq!(group_mark(&(2..4), &[]), GroupMark::Empty);
        assert_eq!(group_mark(&(2..4), &[0, 1, 4, 5]), GroupMark::Empty);
    }

    #[test]
    fn group_mark_full_when_every_child_is_selected() {
        assert_eq!(group_mark(&(2..4), &[2, 3]), GroupMark::Full);
        // Selections in other groups do not matter.
        assert_eq!(group_mark(&(2..4), &[0, 2, 3, 5]), GroupMark::Full);
        assert_eq!(group_mark(&(4..5), &[4]), GroupMark::Full);
    }

    #[test]
    fn group_mark_partial_when_some_children_are_selected() {
        assert_eq!(group_mark(&(0..3), &[0]), GroupMark::Partial);
        assert_eq!(group_mark(&(0..3), &[1, 2, 5]), GroupMark::Partial);
    }
}
