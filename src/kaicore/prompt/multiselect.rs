/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/

use std::io;

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, Paragraph, Wrap};

use crate::kaicore::prompt::Prompt;

use super::list::{Item, ListCursor};
use super::{Outcome, run, theme};

#[derive(PartialEq)]
pub enum SelectionPolicy {
    Single,
    Multiple,
}

pub struct MultiSelect<T>
where
    T: Clone,
{
    title: String,
    items: Vec<Item<T>>,
    cursor: ListCursor,
    selection: Vec<usize>,
    policy: SelectionPolicy,
    // Require at least one item selected
    required: bool,
    error: Option<String>,
}

impl<T> MultiSelect<T>
where
    T: Clone,
{
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            items: Vec::new(),
            cursor: ListCursor::new(0),
            selection: Vec::new(),
            policy: SelectionPolicy::Multiple,
            required: true,
            error: None,
        }
    }

    #[must_use]
    pub fn item(mut self, data: T, title: impl Into<String>, info: impl Into<String>) -> Self {
        self.items.push(Item {
            data,
            title: title.into(),
            info: info.into(),
        });
        self.cursor.resize(self.items.len());
        self
    }

    #[must_use]
    pub fn policy(mut self, policy: SelectionPolicy) -> Self {
        if self.policy == policy {
            return self;
        }

        self.selection.clear();
        self.policy = policy;
        self
    }

    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn title(&self) -> Paragraph<'_> {
        Paragraph::new(Line::styled(self.title.clone(), theme::TITLE)).wrap(Wrap { trim: false })
    }

    pub fn display(&self, index: usize) -> Line<'_> {
        match self.items.get(index) {
            None => Line::raw("<empty>"),
            Some(item) => {
                let selected = self.selection.contains(&index);
                let icon = match self.policy {
                    SelectionPolicy::Multiple => {
                        if selected {
                            "◼"
                        } else {
                            "◻"
                        }
                    }
                    SelectionPolicy::Single => {
                        if selected {
                            "●"
                        } else {
                            "○"
                        }
                    }
                };
                item.display(self.cursor.current_index() == index, icon)
            }
        }
    }

    fn help(&self) -> Line<'static> {
        match &self.error {
            Some(error) => Line::styled(error.clone(), theme::ERROR),
            None => {
                let mut help = match self.policy {
                    SelectionPolicy::Multiple => {
                        String::from("↑/↓ move · space toggle · a all · enter confirm · esc cancel")
                    }
                    SelectionPolicy::Single => {
                        String::from("↑/↓ move · space toggle · enter confirm · esc cancel")
                    }
                };
                // Tell the user there are items off screen.
                if self.cursor.current_range().len() < self.items.len() {
                    let position = self.cursor.current_index() + 1;
                    help.push_str(&format!(" · {position}/{}", self.items.len()));
                }
                if !self.selection.is_empty() {
                    help.push_str(&format!(" · {} selected", self.selection.len()));
                }
                Line::styled(help.to_string(), theme::INFO)
            }
        }
    }

    /// Fails with `InvalidInput`, without opening the prompt, when there are no items.
    pub fn interact(self) -> io::Result<Vec<T>> {
        if self.items.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "no items to select",
            ));
        }
        run(self)
    }

    fn select(&mut self, index: usize) {
        self.select_or_toggle(index, false);
    }

    fn toggle_selection(&mut self, index: usize) {
        self.select_or_toggle(index, true);
    }

    fn select_or_toggle(&mut self, index: usize, toggle: bool) {
        match self.selection.binary_search(&index) {
            Ok(pos) => {
                if toggle {
                    self.selection.remove(pos);
                }
            }
            Err(pos) => match self.policy {
                SelectionPolicy::Multiple => self.selection.insert(pos, index),
                SelectionPolicy::Single => self.selection = vec![index],
            },
        }
    }

    fn render_list(&mut self, frame: &mut Frame, area: Rect) {
        if self.cursor.is_empty() {
            return;
        }

        self.cursor.set_page_size(usize::from(area.height));

        let mut items = Vec::new();
        for index in self.cursor.current_range() {
            items.push(self.display(index));
        }
        frame.render_widget(List::new(items), area);
    }
}

impl<T> MultiSelect<T>
where
    T: Clone + PartialEq,
{
    /// Marks the items equal to any of `values`; values without an item are ignored.
    /// Call it after adding the items. With `SelectionPolicy::Single` only the last match is marked.
    #[must_use]
    pub fn initial_values(mut self, values: Vec<T>) -> Self {
        for value in values {
            let found = self.items.iter().position(|item| item.data == value);
            if let Some(index) = found {
                self.select(index);
            }
        }
        self
    }
}

impl<T> Prompt for MultiSelect<T>
where
    T: Clone,
{
    type Output = Vec<T>;

    fn height(&self, columns: u16) -> u16 {
        let title = self.title().line_count(columns.max(1)).max(1);
        // The List draws each item on exactly one line (truncated, never wrapped).
        let items = self.items.len();
        u16::try_from(title + items + 1 /*info*/).unwrap_or(u16::MAX)
    }

    fn handle_key(&mut self, key: KeyEvent) -> Outcome<Self::Output> {
        self.error = None;

        if self.cursor.handle_key(key.code) {
            return Outcome::Continue;
        }

        if self.items.is_empty() {
            return Outcome::Continue;
        }

        match key.code {
            KeyCode::Char(' ') => {
                let current = self.cursor.current_index();
                self.toggle_selection(current);
            }
            KeyCode::Char('a') => match self.policy {
                SelectionPolicy::Single => {}
                SelectionPolicy::Multiple => {
                    if self.selection.len() == self.cursor.len() {
                        self.selection = vec![];
                    } else {
                        self.selection = (0..self.cursor.len()).collect();
                    }
                }
            },
            KeyCode::Enter => {
                if self.required && self.selection.is_empty() {
                    self.error = Some(String::from("Please select at least one option."));
                } else {
                    return Outcome::Submit(
                        self.selection
                            .iter()
                            .map(|index| self.items[*index].data.clone())
                            .collect(),
                    );
                }
            }
            _ => {}
        };
        Outcome::Continue
    }

    fn render(&mut self, frame: &mut Frame) {
        let title_paragraph = self.title();
        let title_rows = title_paragraph.line_count(frame.area().width.max(1)).max(1);
        let [title, list, help] = Layout::vertical([
            Constraint::Length(title_rows as u16),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .areas(frame.area());

        frame.render_widget(title_paragraph, title);

        self.render_list(frame, list);

        frame.render_widget(self.help(), help);
    }

    fn summary(&self, answer: Option<&Self::Output>) -> Line<'static> {
        match answer {
            Some(values) => {
                let count = if values.is_empty() {
                    "none selected".to_string()
                } else {
                    format!("{} selected", values.len())
                };
                Line::from(vec![
                    Span::styled(format!("✓ {} ", self.title), theme::SUCCESS),
                    Span::raw(count),
                ])
            }
            None => Line::styled(format!("✗ {}", self.title), theme::CANCELLED),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Cell;
    use ratatui::crossterm::event::{Event, KeyModifiers};
    use ratatui::style::{Color, Modifier};

    use crate::kaicore::prompt::drive;

    const HELP: &str = "↑/↓ move · space toggle · a all · enter confirm · esc cancel";
    const SINGLE_HELP: &str = "↑/↓ move · space toggle · enter confirm · esc cancel";
    const ERROR_MESSAGE: &str = "Please select at least one option.";

    fn tools() -> MultiSelect<&'static str> {
        MultiSelect::new("Pick tools")
            .item("claude", "Claude", "agents")
            .item("copilot", "Copilot", "chat")
            .item("cursor", "Cursor", "rules")
    }

    fn numbers(count: usize) -> MultiSelect<usize> {
        let mut select = MultiSelect::new("Pick numbers");
        for index in 0..count {
            select = select.item(index, format!("item-{index}"), "");
        }
        select
    }

    fn single<T: Clone>(select: MultiSelect<T>) -> MultiSelect<T> {
        select.policy(SelectionPolicy::Single)
    }

    fn press<T: Clone>(select: &mut MultiSelect<T>, code: KeyCode) -> Outcome<Vec<T>> {
        select.handle_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn press_all<T: Clone + PartialEq + std::fmt::Debug>(
        select: &mut MultiSelect<T>,
        codes: &[KeyCode],
    ) {
        for code in codes {
            assert_eq!(press(select, *code), Outcome::Continue);
        }
    }

    /// Renders `select` in a `width` x `height` area and returns the text of each row, without styles.
    fn rendered<T: Clone>(select: &mut MultiSelect<T>, width: u16, height: u16) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| select.render(frame)).unwrap();
        let buffer = terminal.backend().buffer();
        (0..height)
            .map(|y| {
                (0..width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
                    .trim_end()
                    .to_string()
            })
            .collect()
    }

    /// Renders `select` in a `width` x `height` area and returns the buffer, with styles.
    fn rendered_cells<T: Clone>(
        select: &mut MultiSelect<T>,
        width: u16,
        height: u16,
    ) -> ratatui::buffer::Buffer {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| select.render(frame)).unwrap();
        terminal.backend().buffer().clone()
    }

    fn last_row<T: Clone>(select: &mut MultiSelect<T>) -> String {
        rendered(select, 80, 6).pop().unwrap()
    }

    #[test]
    fn enter_without_marks_shows_the_error_when_required() {
        let mut select = tools();
        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Continue);
        assert_eq!(last_row(&mut select), ERROR_MESSAGE);
    }

    #[test]
    fn error_goes_away_on_the_next_key() {
        let mut select = tools();
        press(&mut select, KeyCode::Enter);
        press(&mut select, KeyCode::Down);
        assert_eq!(last_row(&mut select), HELP);
    }

    #[test]
    fn error_goes_away_on_a_key_that_does_nothing() {
        let mut select = tools();
        press(&mut select, KeyCode::Enter);
        press(&mut select, KeyCode::Char('x'));
        assert_eq!(last_row(&mut select), HELP);
    }

    #[test]
    fn enter_without_marks_submits_nothing_when_not_required() {
        let mut select = tools().required(false);
        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Submit(vec![]));
    }

    #[test]
    fn space_marks_and_enter_submits() {
        let mut select = tools();
        press_all(&mut select, &[KeyCode::Down, KeyCode::Char(' ')]);
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit(vec!["copilot"])
        );
    }

    #[test]
    fn space_unmarks() {
        let mut select = tools().required(false);
        press_all(&mut select, &[KeyCode::Char(' '), KeyCode::Char(' ')]);
        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Submit(vec![]));
    }

    #[test]
    fn space_does_not_move_the_cursor() {
        let mut select = tools();
        press_all(
            &mut select,
            &[
                KeyCode::Char(' '),
                KeyCode::Char(' '),
                KeyCode::Char(' '),
                KeyCode::Down,
                KeyCode::Char(' '),
            ],
        );
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit(vec!["claude", "copilot"])
        );
    }

    #[test]
    fn answer_follows_the_list_order() {
        let mut select = tools();
        press_all(
            &mut select,
            &[
                KeyCode::End,
                KeyCode::Char(' '),
                KeyCode::Home,
                KeyCode::Char(' '),
            ],
        );
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit(vec!["claude", "cursor"])
        );
    }

    #[test]
    fn a_marks_all() {
        let mut select = tools();
        press(&mut select, KeyCode::Char('a'));
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit(vec!["claude", "copilot", "cursor"])
        );
    }

    #[test]
    fn a_with_all_marked_unmarks_all() {
        let mut select = tools().required(false);
        press_all(&mut select, &[KeyCode::Char('a'), KeyCode::Char('a')]);
        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Submit(vec![]));
    }

    #[test]
    fn a_with_some_marked_marks_all() {
        let mut select = tools();
        press_all(&mut select, &[KeyCode::Char(' '), KeyCode::Char('a')]);
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit(vec!["claude", "copilot", "cursor"])
        );
    }

    #[test]
    fn a_marks_all_after_marking_every_item_by_hand_and_unmarking_one() {
        let mut select = tools().required(false);
        press_all(
            &mut select,
            &[KeyCode::Char('a'), KeyCode::Char(' '), KeyCode::Char('a')],
        );
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit(vec!["claude", "copilot", "cursor"])
        );
    }

    #[test]
    fn initial_values_mark_the_matching_items() {
        let mut select = tools().initial_values(vec!["claude", "cursor"]);
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit(vec!["claude", "cursor"])
        );
    }

    #[test]
    fn initial_values_mark_the_matching_items_not_sorted() {
        let mut select = tools().initial_values(vec!["cursor", "claude"]);
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit(vec!["claude", "cursor"])
        );
    }

    #[test]
    fn initial_values_ignore_unknown_values() {
        let mut select = tools().initial_values(vec!["zed", "copilot"]);
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit(vec!["copilot"])
        );
    }

    #[test]
    fn initial_values_before_the_items_mark_nothing() {
        // `initial_values` must be called after the items.
        let mut select = MultiSelect::new("Pick tools")
            .initial_values(vec!["claude"])
            .item("claude", "Claude", "")
            .item("copilot", "Copilot", "")
            .required(false);
        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Submit(vec![]));
    }

    #[test]
    fn items_added_after_initial_values_can_be_marked() {
        let mut select = MultiSelect::new("Pick tools")
            .item("claude", "Claude", "")
            .initial_values(vec!["claude"])
            .item("copilot", "Copilot", "");
        press_all(&mut select, &[KeyCode::End, KeyCode::Char(' ')]);
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit(vec!["claude", "copilot"])
        );
    }

    #[test]
    fn end_moves_to_the_last_item() {
        let mut select = tools();
        press_all(&mut select, &[KeyCode::End, KeyCode::Char(' ')]);
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit(vec!["cursor"])
        );
    }

    #[test]
    fn up_on_the_first_item_wraps_to_the_last() {
        for key in [KeyCode::Up, KeyCode::Char('k')] {
            let mut select = tools();
            press_all(&mut select, &[key, KeyCode::Char(' ')]);
            assert_eq!(
                press(&mut select, KeyCode::Enter),
                Outcome::Submit(vec!["cursor"])
            );
        }
    }

    #[test]
    fn down_on_the_last_item_wraps_to_the_first() {
        for key in [KeyCode::Down, KeyCode::Char('j')] {
            let mut select = tools();
            press_all(&mut select, &[KeyCode::End, key, KeyCode::Char(' ')]);
            assert_eq!(
                press(&mut select, KeyCode::Enter),
                Outcome::Submit(vec!["claude"])
            );
        }
    }

    #[test]
    fn j_and_k_move_the_cursor() {
        let mut select = tools();
        press_all(
            &mut select,
            &[
                KeyCode::Char('j'),
                KeyCode::Char('j'),
                KeyCode::Char('k'),
                KeyCode::Char(' '),
            ],
        );
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit(vec!["copilot"])
        );
    }

    #[test]
    fn page_down_moves_by_the_visible_list_height() {
        let mut select = numbers(10);
        // Title, 3 list rows, help: the page size is only known after a render.
        rendered(&mut select, 80, 5);
        press_all(&mut select, &[KeyCode::PageDown, KeyCode::Char(' ')]);
        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Submit(vec![3]));
    }

    #[test]
    fn page_up_stops_at_the_first_item() {
        let mut select = numbers(10);
        rendered(&mut select, 80, 5);
        press_all(
            &mut select,
            &[KeyCode::Down, KeyCode::PageUp, KeyCode::Char(' ')],
        );
        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Submit(vec![0]));
    }

    #[test]
    fn other_keys_do_nothing() {
        let mut select = tools().required(false);
        assert_eq!(press(&mut select, KeyCode::Char('x')), Outcome::Continue);
        assert_eq!(press(&mut select, KeyCode::Tab), Outcome::Continue);
        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Submit(vec![]));
    }

    #[test]
    fn single_policy_space_moves_the_mark() {
        let mut select = single(tools());
        press_all(
            &mut select,
            &[KeyCode::Char(' '), KeyCode::Down, KeyCode::Char(' ')],
        );
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit(vec!["copilot"])
        );
    }

    #[test]
    fn single_policy_space_unmarks() {
        let mut select = single(tools()).required(false);
        press_all(&mut select, &[KeyCode::Char(' '), KeyCode::Char(' ')]);
        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Submit(vec![]));
    }

    #[test]
    fn single_policy_a_does_nothing() {
        let mut select = single(tools()).required(false);
        press(&mut select, KeyCode::Char('a'));
        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Submit(vec![]));
    }

    #[test]
    fn changing_the_policy_clears_the_marks() {
        let mut select = tools().required(false);
        press(&mut select, KeyCode::Char(' '));
        let mut select = single(select);
        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Submit(vec![]));
    }

    #[test]
    fn initial_values_after_the_policy_are_kept() {
        let mut select = single(tools()).initial_values(vec!["copilot"]);
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit(vec!["copilot"])
        );
    }

    #[test]
    fn enter_on_an_empty_list_does_nothing() {
        let mut select = numbers(0).required(false);
        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Continue);
    }

    #[test]
    fn keys_on_an_empty_list_do_not_panic() {
        let mut select = numbers(0).required(false);
        for code in [
            KeyCode::Down,
            KeyCode::Up,
            KeyCode::Home,
            KeyCode::End,
            KeyCode::PageUp,
            KeyCode::PageDown,
            KeyCode::Char(' '),
            KeyCode::Char('a'),
        ] {
            assert_eq!(press(&mut select, code), Outcome::Continue);
        }
        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Continue);
    }

    #[test]
    fn interact_without_items_fails_before_opening_the_prompt() {
        // No terminal is needed: the check happens before `run`.
        let error = numbers(0).interact().unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn height_counts_question_items_and_help() {
        assert_eq!(tools().height(80), 1 + 3 + 1);
    }

    #[test]
    fn height_grows_when_the_question_wraps() {
        let select = MultiSelect::new("a long question here").item(1, "one", "");
        // "a long" / "question" / "here"
        assert_eq!(select.height(10), 3 + 1 + 1);
    }

    #[test]
    fn height_with_zero_columns_does_not_panic() {
        assert_eq!(tools().height(0), tools().height(1));
    }

    #[test]
    fn height_does_not_change_with_the_error() {
        let mut select = tools();
        press(&mut select, KeyCode::Enter);
        assert_eq!(select.height(80), 1 + 3 + 1);
    }

    #[test]
    fn renders_question_items_and_help() {
        let mut select = tools();
        let rows = rendered(&mut select, 80, 6);
        assert_eq!(
            rows,
            [
                "Pick tools",
                " ◻ Claude  (agents)",
                " ◻ Copilot",
                " ◻ Cursor",
                "",
                HELP,
            ]
        );
    }

    #[test]
    fn render_shows_marks_and_their_count() {
        let mut select = tools();
        press(&mut select, KeyCode::Char(' '));
        let rows = rendered(&mut select, 80, 6);
        assert_eq!(rows[1], " ◼ Claude  (agents)");
        assert_eq!(rows[5], format!("{HELP} · 1 selected"));
    }

    #[test]
    fn render_counts_every_mark() {
        let mut select = tools();
        press(&mut select, KeyCode::Char('a'));
        let rows = rendered(&mut select, 80, 6);
        assert_eq!(
            rows[1..4],
            [" ◼ Claude  (agents)", " ◼ Copilot", " ◼ Cursor"]
        );
        assert_eq!(rows[5], format!("{HELP} · 3 selected"));
    }

    #[test]
    fn render_shows_initial_values_marked() {
        let mut select = tools().initial_values(vec!["copilot"]);
        let rows = rendered(&mut select, 80, 6);
        assert_eq!(
            rows[1..4],
            [" ◻ Claude  (agents)", " ◼ Copilot", " ◻ Cursor"]
        );
    }

    #[test]
    fn render_keeps_cursor_and_marks_apart() {
        let mut select = tools();
        press_all(&mut select, &[KeyCode::Char(' '), KeyCode::Down]);
        let buffer = rendered_cells(&mut select, 80, 6);

        let marked = &buffer[(1, 1)];
        assert_eq!(marked.symbol(), "◼");
        assert_eq!(marked.fg, Color::Reset);
        assert!(marked.modifier.is_empty());

        let under_cursor = &buffer[(1, 2)];
        assert_eq!(under_cursor.symbol(), "◻");
        assert_eq!(under_cursor.fg, theme::SELECTION.fg.unwrap());
        assert!(under_cursor.modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn render_single_policy_uses_circles() {
        let mut select = single(tools());
        let rows = rendered(&mut select, 80, 6);
        assert_eq!(
            rows[1..],
            [
                " ○ Claude  (agents)",
                " ○ Copilot",
                " ○ Cursor",
                "",
                SINGLE_HELP,
            ]
        );

        press(&mut select, KeyCode::Char(' '));
        let rows = rendered(&mut select, 80, 6);
        assert_eq!(
            rows[1..4],
            [" ● Claude  (agents)", " ○ Copilot", " ○ Cursor"]
        );
        assert_eq!(rows[5], format!("{SINGLE_HELP} · 1 selected"));
    }

    #[test]
    fn render_shows_the_hint_only_under_the_cursor() {
        let mut select = tools();
        press(&mut select, KeyCode::Down);
        let rows = rendered(&mut select, 80, 6);
        assert_eq!(rows[1..4], [" ◻ Claude", " ◻ Copilot  (chat)", " ◻ Cursor"]);
    }

    #[test]
    fn render_item_without_hint_shows_only_the_label() {
        let mut select = numbers(2);
        let buffer = rendered_cells(&mut select, 20, 4);
        // No "  ()" and no trailing spaces written after the label.
        assert_eq!(buffer[(8, 1)].symbol(), "0");
        assert_eq!(buffer[(9, 1)], Cell::EMPTY);
    }

    #[test]
    fn render_styles_marker_label_and_hint_under_the_cursor() {
        let mut select = tools();
        let buffer = rendered_cells(&mut select, 80, 6);

        // " ◻ Claude  (agents)": marker, space and label in SELECTION.
        for x in [1, 3, 8] {
            let cell = &buffer[(x, 1)];
            assert_eq!(cell.fg, theme::SELECTION.fg.unwrap(), "column {x}");
            assert!(cell.modifier.contains(Modifier::BOLD), "column {x}");
        }
        assert_eq!(buffer[(11, 1)].symbol(), "(");
        assert_eq!(buffer[(11, 1)].fg, theme::INFO.fg.unwrap());

        // Rows away from the cursor have no style.
        for x in [1, 3] {
            let cell = &buffer[(x, 2)];
            assert_eq!(cell.fg, Color::Reset, "column {x}");
            assert!(cell.modifier.is_empty(), "column {x}");
        }
    }

    #[test]
    fn render_shows_the_error_in_place_of_the_help() {
        let mut select = tools();
        press(&mut select, KeyCode::Enter);
        let buffer = rendered_cells(&mut select, 80, 6);
        let rows = rendered(&mut select, 80, 6);
        assert_eq!(
            rows[1..4],
            [" ◻ Claude  (agents)", " ◻ Copilot", " ◻ Cursor"]
        );
        assert_eq!(rows[5], ERROR_MESSAGE);
        assert_eq!(buffer[(0, 5)].fg, theme::ERROR.fg.unwrap());
    }

    #[test]
    fn render_scrolls_and_counts_marks_off_screen() {
        let mut select = numbers(10);
        // Title, 3 list rows, help.
        rendered(&mut select, 80, 5);
        press_all(&mut select, &[KeyCode::Char(' '), KeyCode::End]);
        let rows = rendered(&mut select, 81, 5);
        assert_eq!(
            rows[1..],
            [
                " ◻ item-7".to_string(),
                " ◻ item-8".to_string(),
                " ◻ item-9".to_string(),
                format!("{HELP} · 10/10 · 1 selected"),
            ]
        );

        let buffer = rendered_cells(&mut select, 80, 5);
        assert_eq!(buffer[(1, 3)].fg, theme::SELECTION.fg.unwrap());
        assert_eq!(buffer[(1, 2)].fg, Color::Reset);
    }

    #[test]
    fn render_without_position_when_the_list_fits() {
        let mut select = tools();
        let rows = rendered(&mut select, 80, 6);
        assert_eq!(rows[5], HELP);
    }

    #[test]
    fn render_cuts_a_long_label_at_the_edge() {
        let mut select = MultiSelect::new("Pick")
            .item(1, "a-label-much-wider-than-the-terminal", "")
            .item(2, "next", "");
        let rows = rendered(&mut select, 20, 4);
        assert_eq!(rows[1], " ◻ a-label-much-wide");
        assert_eq!(rows[2], " ◻ next");
    }

    #[test]
    fn render_wraps_a_long_question() {
        let mut select = MultiSelect::new("a long question here").item(1, "one", "");
        let rows = rendered(&mut select, 10, 5);
        assert_eq!(rows[..3], ["a long", "question", "here"]);
    }

    #[test]
    fn no_panic_for_empty_multiselect() {
        let mut select = numbers(0);
        rendered(&mut select, 40, 5);
    }

    #[test]
    fn summary_shows_the_count() {
        // Same order as `run`: the summary is built right after Enter submits.
        let mut select = tools();
        press_all(
            &mut select,
            &[KeyCode::Char(' '), KeyCode::Down, KeyCode::Char(' ')],
        );
        let Outcome::Submit(answer) = press(&mut select, KeyCode::Enter) else {
            panic!("Enter should submit");
        };
        let summary = select.summary(Some(&answer));
        assert_eq!(summary.to_string(), "✓ Pick tools 2 selected");
        assert_eq!(summary.spans[0].content, "✓ Pick tools ");
        assert_eq!(summary.spans[0].style, theme::SUCCESS);
        assert_eq!(summary.spans[1].content, "2 selected");
        assert_eq!(summary.spans[1].style, ratatui::style::Style::default());
    }

    #[test]
    fn summary_counts_the_answer_not_the_marks() {
        let select = tools();
        assert_eq!(
            select.summary(Some(&vec!["claude"])).to_string(),
            "✓ Pick tools 1 selected"
        );
    }

    #[test]
    fn summary_shows_none_selected() {
        let mut select = tools().required(false);
        let Outcome::Submit(answer) = press(&mut select, KeyCode::Enter) else {
            panic!("Enter should submit");
        };
        assert_eq!(
            select.summary(Some(&answer)).to_string(),
            "✓ Pick tools none selected"
        );
    }

    #[test]
    fn summary_marks_a_cancelled_question() {
        let select = tools();
        let summary = select.summary(None);
        assert_eq!(summary.to_string(), "✗ Pick tools");
        assert_eq!(
            summary.style.patch(summary.spans[0].style),
            theme::CANCELLED
        );
    }

    fn key(code: KeyCode) -> io::Result<Event> {
        Ok(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
    }

    #[test]
    fn drive_returns_the_marked_values() {
        let mut terminal = Terminal::new(TestBackend::new(80, 5)).unwrap();
        let answer = drive(
            &mut terminal,
            &mut tools(),
            [
                key(KeyCode::Char(' ')),
                key(KeyCode::Down),
                key(KeyCode::Char(' ')),
                key(KeyCode::Enter),
            ],
        );
        assert_eq!(answer.unwrap(), ["claude", "copilot"]);
    }

    #[test]
    fn drive_keeps_asking_after_the_error() {
        let mut terminal = Terminal::new(TestBackend::new(80, 5)).unwrap();
        let answer = drive(
            &mut terminal,
            &mut tools(),
            [
                key(KeyCode::Enter),
                key(KeyCode::Char(' ')),
                key(KeyCode::Enter),
            ],
        );
        assert_eq!(answer.unwrap(), ["claude"]);
    }

    #[test]
    fn drive_cancels_on_esc() {
        let mut terminal = Terminal::new(TestBackend::new(80, 5)).unwrap();
        let error = drive(&mut terminal, &mut tools(), [key(KeyCode::Esc)]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    }
}
