/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/

use std::num::NonZeroUsize;
use std::ops::Range;

use ratatui::crossterm::event::KeyCode;
use ratatui::text::{Line, Span};

use super::theme;

#[derive(Clone)]
pub(super) struct Item<T>
where
    T: Clone,
{
    pub(super) data: T,
    pub(super) title: String,
    pub(super) info: String,
    pub(super) group: String,
}

impl<T> Item<T>
where
    T: Clone,
{
    pub fn display(&self, current: bool, icon: &str) -> Line<'_> {
        if !current {
            return Line::raw(format!(" {} {}", icon, self.title));
        }

        let mut spans = vec![Span::styled(
            format!(" {} {}", icon, self.title),
            theme::SELECTION,
        )];
        if !self.info.is_empty() {
            spans.push(Span::raw("  "));
            spans.push(Span::styled(format!("({})", self.info), theme::INFO));
        }
        Line::from(spans)
    }
}

pub(super) struct ListCursor {
    total_size: usize,
    current_index: usize,
    page_size: Option<NonZeroUsize>,
}

impl ListCursor {
    pub(super) fn new(total_size: usize) -> Self {
        Self {
            total_size,
            current_index: 0,
            page_size: None,
        }
    }

    pub(super) fn current_index(&self) -> usize {
        self.current_index
    }

    pub(super) fn current_range(&self) -> Range<usize> {
        let Some(page_size) = self.page_size else {
            return 0..self.total_size;
        };

        let page_size = page_size.get();
        let begin = self.current_index.saturating_sub(page_size - 1);
        let end = (begin + page_size).min(self.total_size);
        begin..end
    }

    pub(super) fn resize(&mut self, size: usize) {
        self.total_size = size;
        self.move_to(self.current_index);
    }

    /// Rows available for the list; 0 is treated as 1 so the cursor stays visible.
    pub(super) fn set_page_size(&mut self, page_size: usize) {
        self.page_size = NonZeroUsize::new(page_size.max(1));
    }

    fn page_step(&self) -> usize {
        self.page_size.map_or(usize::MAX, NonZeroUsize::get)
    }

    /// Moves to `index`; an index outside the list is ignored.
    pub(super) fn set_current_index(&mut self, index: usize) {
        if index < self.total_size {
            self.current_index = index;
        }
    }

    // Moves to `index`, clamped to the last item.
    fn move_to(&mut self, index: usize) {
        self.current_index = index.min(self.total_size.saturating_sub(1));
    }

    /// Wraps from the last item to the first.
    pub(super) fn next(&mut self) {
        if self.current_index + 1 < self.total_size {
            self.current_index += 1;
        } else {
            self.current_index = 0;
        }
    }

    /// Wraps from the first item to the last.
    pub(super) fn previous(&mut self) {
        if self.current_index > 0 {
            self.current_index -= 1;
        } else {
            self.end();
        }
    }

    pub(super) fn next_page(&mut self) {
        self.move_to(self.current_index.saturating_add(self.page_step()));
    }

    pub(super) fn previous_page(&mut self) {
        self.move_to(self.current_index.saturating_sub(self.page_step()));
    }

    pub(super) fn begin(&mut self) {
        self.current_index = 0;
    }

    pub(super) fn end(&mut self) {
        self.current_index = self.total_size.saturating_sub(1);
    }

    pub(super) fn is_empty(&self) -> bool {
        self.total_size == 0
    }

    pub(super) fn handle_key(&mut self, key_code: KeyCode) -> bool {
        match key_code {
            KeyCode::Up | KeyCode::Char('k') => self.previous(),
            KeyCode::Down | KeyCode::Char('j') => self.next(),
            KeyCode::Home => self.begin(),
            KeyCode::End => self.end(),
            KeyCode::PageUp => self.previous_page(),
            KeyCode::PageDown => self.next_page(),
            _ => return false,
        }
        true
    }

    pub(super) fn len(&self) -> usize {
        self.total_size
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::style::Style;

    fn cursor(total_size: usize, page_size: usize) -> ListCursor {
        let mut cursor = ListCursor::new(total_size);
        cursor.set_page_size(page_size);
        cursor
    }

    fn press(cursor: &mut ListCursor, times: usize, step: fn(&mut ListCursor)) {
        for _ in 0..times {
            step(cursor);
        }
    }

    #[test]
    fn initial_state_shows_the_whole_list() {
        let cursor = ListCursor::new(42);
        assert_eq!(cursor.current_index(), 0);
        assert_eq!(cursor.current_range(), 0..42);
    }

    #[test]
    fn next_moves_down() {
        let mut cursor = ListCursor::new(5);
        press(&mut cursor, 2, ListCursor::next);
        assert_eq!(cursor.current_index(), 2);
    }

    #[test]
    fn next_on_the_last_item_wraps_to_the_first() {
        let mut cursor = cursor(5, 3);
        cursor.set_current_index(4);

        cursor.next();

        assert_eq!(cursor.current_index(), 0);
        assert_eq!(cursor.current_range(), 0..3);
    }

    #[test]
    fn previous_on_the_first_item_wraps_to_the_last() {
        let mut cursor = cursor(10, 3);

        cursor.previous();

        assert_eq!(cursor.current_index(), 9);
        assert_eq!(cursor.current_range(), 7..10);
    }

    #[test]
    fn window_stays_on_the_first_screen() {
        let mut cursor = cursor(10, 3);
        press(&mut cursor, 2, ListCursor::next);
        assert_eq!(cursor.current_index(), 2);
        assert_eq!(cursor.current_range(), 0..3);
    }

    #[test]
    fn window_follows_the_cursor_on_its_last_row() {
        let mut cursor = cursor(10, 3);
        press(&mut cursor, 3, ListCursor::next);
        assert_eq!(cursor.current_index(), 3);
        assert_eq!(cursor.current_range(), 1..4);
    }

    #[test]
    fn previous_scrolls_the_window() {
        let mut cursor = cursor(10, 3);
        press(&mut cursor, 3, ListCursor::next);

        cursor.previous();

        assert_eq!(cursor.current_index(), 2);
        assert_eq!(cursor.current_range(), 0..3);

        cursor.set_current_index(6);
        cursor.previous();

        assert_eq!(cursor.current_index(), 5);
        assert_eq!(cursor.current_range(), 3..6);
    }

    #[test]
    fn next_page_stops_at_the_last_item() {
        let mut cursor = cursor(10, 3);

        cursor.next_page();
        assert_eq!(cursor.current_index(), 3);

        press(&mut cursor, 5, ListCursor::next_page);
        assert_eq!(cursor.current_index(), 9);
    }

    #[test]
    fn previous_page_stops_at_the_first_item() {
        let mut cursor = cursor(10, 3);
        cursor.end();

        cursor.previous_page();
        assert_eq!(cursor.current_index(), 6);
        assert_eq!(cursor.current_range(), 4..7);

        press(&mut cursor, 5, ListCursor::previous_page);
        assert_eq!(cursor.current_index(), 0);
    }

    #[test]
    fn page_moves_keep_the_offset_inside_the_page() {
        let mut cursor = cursor(42, 10);
        cursor.set_current_index(3);

        cursor.next_page();
        assert_eq!(cursor.current_index(), 13);

        cursor.previous_page();
        assert_eq!(cursor.current_index(), 3);
    }

    #[test]
    fn page_without_page_size_jumps_to_the_edges() {
        let mut cursor = ListCursor::new(42);
        cursor.set_current_index(5);

        cursor.next_page();
        assert_eq!(cursor.current_index(), 41);

        cursor.previous_page();
        assert_eq!(cursor.current_index(), 0);
    }

    #[test]
    fn end_and_begin() {
        let mut cursor = cursor(10, 3);

        cursor.end();
        assert_eq!(cursor.current_index(), 9);
        assert_eq!(cursor.current_range(), 7..10);

        cursor.begin();
        assert_eq!(cursor.current_index(), 0);
        assert_eq!(cursor.current_range(), 0..3);
    }

    #[test]
    fn set_current_index_moves_the_window() {
        let mut cursor = cursor(10, 3);
        cursor.set_current_index(8);
        assert_eq!(cursor.current_index(), 8);
        assert_eq!(cursor.current_range(), 6..9);
    }

    #[test]
    fn set_current_index_outside_the_list_is_ignored() {
        let mut cursor = cursor(10, 3);
        cursor.set_current_index(4);

        cursor.set_current_index(20);

        assert_eq!(cursor.current_index(), 4);
    }

    #[test]
    fn window_larger_than_the_list() {
        let mut cursor = cursor(3, 10);
        assert_eq!(cursor.current_range(), 0..3);
        cursor.end();
        assert_eq!(cursor.current_range(), 0..3);
    }

    #[test]
    fn shrinking_the_area_keeps_the_cursor_visible() {
        let mut cursor = cursor(10, 10);
        cursor.end();

        cursor.set_page_size(3);

        assert_eq!(cursor.current_range(), 7..10);
    }

    #[test]
    fn growing_the_area_leaves_no_empty_rows() {
        let mut cursor = cursor(10, 3);
        cursor.end();

        cursor.set_page_size(5);

        assert_eq!(cursor.current_range(), 5..10);
    }

    #[test]
    fn zero_rows_are_treated_as_one() {
        let mut cursor = cursor(10, 0);
        cursor.set_current_index(4);
        assert_eq!(cursor.current_range(), 4..5);

        cursor.next_page();
        assert_eq!(cursor.current_index(), 5);
    }

    #[test]
    fn empty_list() {
        for mut cursor in [ListCursor::new(0), cursor(0, 3)] {
            assert!(cursor.is_empty());
            cursor.next();
            cursor.previous();
            cursor.next_page();
            cursor.previous_page();
            cursor.begin();
            cursor.end();
            cursor.set_current_index(5);
            cursor.set_page_size(0);

            assert_eq!(cursor.current_index(), 0);
            assert_eq!(cursor.current_range(), 0..0);
        }
    }

    #[test]
    fn resize_to_a_smaller_list_clamps_the_cursor() {
        let mut cursor = cursor(42, 10);
        cursor.set_current_index(30);

        cursor.resize(5);

        assert_eq!(cursor.current_index(), 4);
        assert_eq!(cursor.current_range(), 0..5);
    }

    #[test]
    fn resize_to_an_empty_list() {
        let mut cursor = cursor(42, 10);
        cursor.set_current_index(30);

        cursor.resize(0);

        assert!(cursor.is_empty());
        assert_eq!(cursor.current_index(), 0);
        assert_eq!(cursor.current_range(), 0..0);
    }

    #[test]
    fn grow_an_empty_list() {
        let mut cursor = cursor(0, 10);

        cursor.resize(15);
        cursor.end();

        assert_eq!(cursor.current_index(), 14);
        assert_eq!(cursor.current_range(), 5..15);
    }

    type Step = fn(&mut ListCursor);

    #[test]
    fn handle_key_moves_like_the_matching_method() {
        let moves: [(KeyCode, Step); 8] = [
            (KeyCode::Down, ListCursor::next),
            (KeyCode::Char('j'), ListCursor::next),
            (KeyCode::Up, ListCursor::previous),
            (KeyCode::Char('k'), ListCursor::previous),
            (KeyCode::Home, ListCursor::begin),
            (KeyCode::End, ListCursor::end),
            (KeyCode::PageUp, ListCursor::previous_page),
            (KeyCode::PageDown, ListCursor::next_page),
        ];
        for (code, step) in moves {
            let mut by_key = cursor(10, 3);
            by_key.set_current_index(5);
            let mut by_method = cursor(10, 3);
            by_method.set_current_index(5);

            assert!(by_key.handle_key(code), "{code:?} not consumed");
            step(&mut by_method);

            assert_eq!(
                by_key.current_index(),
                by_method.current_index(),
                "{code:?}"
            );
            assert_eq!(
                by_key.current_range(),
                by_method.current_range(),
                "{code:?}"
            );
        }
    }

    #[test]
    fn handle_key_wraps_at_the_ends() {
        let mut cursor = cursor(5, 3);

        cursor.handle_key(KeyCode::Up);
        assert_eq!(cursor.current_index(), 4);

        cursor.handle_key(KeyCode::Down);
        assert_eq!(cursor.current_index(), 0);
    }

    #[test]
    fn handle_key_ignores_other_keys() {
        for code in [
            KeyCode::Enter,
            KeyCode::Char(' '),
            KeyCode::Char('a'),
            KeyCode::Char('x'),
            KeyCode::Tab,
        ] {
            let mut cursor = cursor(10, 3);
            cursor.set_current_index(5);

            assert!(!cursor.handle_key(code), "{code:?} consumed");
            assert_eq!(cursor.current_index(), 5, "{code:?}");
            assert_eq!(cursor.current_range(), 3..6, "{code:?}");
        }
    }

    #[test]
    fn handle_key_on_an_empty_list() {
        let mut cursor = cursor(0, 3);
        for code in [
            KeyCode::Down,
            KeyCode::Up,
            KeyCode::Home,
            KeyCode::End,
            KeyCode::PageUp,
            KeyCode::PageDown,
        ] {
            cursor.handle_key(code);
            assert_eq!(cursor.current_index(), 0, "{code:?}");
            assert_eq!(cursor.current_range(), 0..0, "{code:?}");
        }
    }

    fn item(info: &str) -> Item<()> {
        Item {
            data: (),
            title: "Claude".to_string(),
            info: info.to_string(),
            group: String::new(),
        }
    }

    fn spans(line: &Line) -> Vec<(String, Style)> {
        line.spans
            .iter()
            .map(|span| (span.content.to_string(), span.style))
            .collect()
    }

    #[test]
    fn display_under_the_cursor_shows_the_hint() {
        let item = item("agents");
        let line = item.display(true, "◼");
        assert_eq!(
            spans(&line),
            [
                (" ◼ Claude".to_string(), theme::SELECTION),
                ("  ".to_string(), Style::default()),
                ("(agents)".to_string(), theme::INFO),
            ]
        );
    }

    #[test]
    fn display_under_the_cursor_without_hint_shows_only_the_label() {
        let item = item("");
        let line = item.display(true, "◼");
        assert_eq!(spans(&line), [(" ◼ Claude".to_string(), theme::SELECTION)]);
    }

    #[test]
    fn display_away_from_the_cursor_hides_the_hint() {
        let item = item("agents");
        let line = item.display(false, "◻");
        assert_eq!(spans(&line), [(" ◻ Claude".to_string(), Style::default())]);
        assert_eq!(line.style, Style::default());
    }
}
