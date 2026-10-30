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

use super::list::ListCursor;
use super::{Outcome, run, theme};

#[derive(Clone)]
struct Item<T>
where
    T: Clone,
{
    data: T,
    title: String,
    info: String,
}

pub struct Select<T>
where
    T: Clone,
{
    title: String,
    items: Vec<Item<T>>,
    cursor: ListCursor,
}

impl<T> Select<T>
where
    T: Clone,
{
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            items: Vec::new(),
            cursor: ListCursor::new(0),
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

    fn current_item(&self) -> Option<&Item<T>> {
        if self.items.is_empty() {
            None
        } else {
            Some(&self.items[self.cursor.current_index()])
        }
    }

    pub fn title(&self) -> Paragraph<'_> {
        Paragraph::new(Line::styled(self.title.clone(), theme::TITLE)).wrap(Wrap { trim: false })
    }

    pub fn display(&self, index: usize) -> Line<'_> {
        let item = self.items.get(index);
        if item.is_none() {
            return Line::raw("<empty>");
        }

        let item = item.unwrap();

        // Only the item under the cursor shows its hint, as cliclack does.
        if self.cursor.current_index() != index {
            return Line::raw(format!("○ {}", item.title));
        }

        let mut spans = vec![Span::styled(format!("● {}", item.title), theme::SELECTION)];
        if !item.info.is_empty() {
            spans.push(Span::raw("  "));
            spans.push(Span::styled(format!("({})", item.info), theme::INFO));
        }
        Line::from(spans)
    }

    fn help(&self) -> String {
        let help = "↑/↓ move · enter select · esc cancel";
        // Tell the user there are items off screen.
        if self.cursor.current_range().len() < self.items.len() {
            let position = self.cursor.current_index() + 1;
            format!("{help} · {position}/{}", self.items.len())
        } else {
            help.to_string()
        }
    }

    /// Fails with `InvalidInput`, without opening the prompt, when there are no items.
    pub fn interact(self) -> io::Result<T> {
        if self.items.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "no items to select",
            ));
        }
        run(self)
    }

    pub fn move_next(&mut self) {
        self.cursor.next();
    }

    pub fn move_previous(&mut self) {
        self.cursor.previous();
    }

    pub fn move_begin(&mut self) {
        self.cursor.begin();
    }

    pub fn move_end(&mut self) {
        self.cursor.end();
    }

    pub fn move_previous_page(&mut self) {
        self.cursor.previous_page();
    }

    pub fn move_next_page(&mut self) {
        self.cursor.next_page();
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

impl<T> Select<T>
where
    T: Clone + PartialEq,
{
    /// Puts the cursor on the first item equal to `value`, or on the first item if none is.
    /// Call it after adding the items.
    #[must_use]
    pub fn initial_value(mut self, value: T) -> Self {
        let index = self
            .items
            .iter()
            .position(|item| item.data == value)
            .unwrap_or(0);
        self.cursor.set_current_index(index);
        self
    }
}

impl<T> Prompt for Select<T>
where
    T: Clone,
{
    type Output = T;

    fn height(&self, columns: u16) -> u16 {
        let title = self.title().line_count(columns.max(1)).max(1);
        // The List draws each item on exactly one line (truncated, never wrapped).
        let items = self.items.len();
        u16::try_from(title + items + 1 /*info*/).unwrap_or(u16::MAX)
    }

    fn handle_key(&mut self, key: KeyEvent) -> Outcome<Self::Output> {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => self.move_previous(),
            KeyCode::Down | KeyCode::Char('j') => self.move_next(),
            KeyCode::Home => self.move_begin(),
            KeyCode::End => self.move_end(),
            KeyCode::PageUp => self.move_previous_page(),
            KeyCode::PageDown => self.move_next_page(),
            KeyCode::Enter => {
                if let Some(value) = self.current_item() {
                    return Outcome::Submit(value.data.clone());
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

        frame.render_widget(Line::styled(self.help(), theme::INFO), help);
    }

    fn summary(&self, answer: Option<&Self::Output>) -> Line<'static> {
        match answer {
            Some(_) => {
                let current_title = self.current_item().map_or("<empty>", |v| v.title.as_str());

                Line::from(vec![
                    Span::styled(format!("✓ {} ", self.title), theme::SUCCESS),
                    Span::raw(String::from(current_title)),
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
    use ratatui::crossterm::event::{Event, KeyModifiers};
    use ratatui::style::Modifier;

    use crate::kaicore::prompt::drive;

    fn tools() -> Select<&'static str> {
        let select = Select::new("Pick a tool");
        select
            .item("claude", "Claude", "agents")
            .item("copilot", "Copilot", "chat")
            .item("cursor", "Cursor", "rules")
    }

    fn numbers(count: usize) -> Select<usize> {
        let mut select = Select::new("Pick a number");
        for index in 0..count {
            select = select.item(index, format!("item-{index}"), "");
        }
        select
    }

    fn press<T: Clone>(select: &mut Select<T>, code: KeyCode) -> Outcome<T> {
        select.handle_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    /// Renders `select` in a `width` x `height` area and returns the text of each row, without styles.
    fn rendered<T: Clone>(select: &mut Select<T>, width: u16, height: u16) -> Vec<String> {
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

    #[test]
    fn enter_submits_the_first_item_by_default() {
        let mut select = tools();
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit("claude")
        );
    }

    #[test]
    fn down_and_up_move_the_cursor() {
        let mut select = tools();
        assert_eq!(press(&mut select, KeyCode::Down), Outcome::Continue);
        assert_eq!(press(&mut select, KeyCode::Down), Outcome::Continue);
        assert_eq!(press(&mut select, KeyCode::Up), Outcome::Continue);
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit("copilot")
        );
    }

    #[test]
    fn j_and_k_move_the_cursor() {
        let mut select = tools();
        press(&mut select, KeyCode::Char('j'));
        press(&mut select, KeyCode::Char('j'));
        press(&mut select, KeyCode::Char('k'));
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit("copilot")
        );
    }

    #[test]
    fn up_on_the_first_item_wraps_to_the_last() {
        for key in [KeyCode::Up, KeyCode::Char('k')] {
            let mut select = tools();
            press(&mut select, key);
            assert_eq!(
                press(&mut select, KeyCode::Enter),
                Outcome::Submit("cursor")
            );
        }
    }

    #[test]
    fn down_on_the_last_item_wraps_to_the_first() {
        for key in [KeyCode::Down, KeyCode::Char('j')] {
            let mut select = tools();
            press(&mut select, KeyCode::End);
            press(&mut select, key);
            assert_eq!(
                press(&mut select, KeyCode::Enter),
                Outcome::Submit("claude")
            );
        }
    }

    #[test]
    fn end_and_home_jump_to_the_edges() {
        let mut select = tools();
        press(&mut select, KeyCode::End);
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit("cursor")
        );
        press(&mut select, KeyCode::Home);
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit("claude")
        );
    }

    #[test]
    fn other_keys_are_ignored() {
        let mut select = tools();
        assert_eq!(press(&mut select, KeyCode::Char('x')), Outcome::Continue);
        assert_eq!(press(&mut select, KeyCode::Char(' ')), Outcome::Continue);
        assert_eq!(press(&mut select, KeyCode::Tab), Outcome::Continue);
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit("claude")
        );
    }

    #[test]
    fn initial_value_moves_the_cursor_to_its_item() {
        let mut select = tools().initial_value("cursor");
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit("cursor")
        );
    }

    #[test]
    fn unknown_initial_value_keeps_the_first_item() {
        let mut select = tools().initial_value("zed");
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit("claude")
        );
    }

    #[test]
    fn enter_on_an_empty_list_does_nothing() {
        let mut select = numbers(0);
        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Continue);
    }

    #[test]
    fn interact_without_items_fails_before_opening_the_prompt() {
        // No terminal is needed: the check happens before `run`.
        let error = numbers(0).interact().unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn page_down_moves_by_the_visible_list_height() {
        let mut select = numbers(10);
        // Title, 3 list rows, help: the page size is only known after a render.
        rendered(&mut select, 40, 5);
        press(&mut select, KeyCode::PageDown);
        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Submit(3));
        press(&mut select, KeyCode::PageUp);
        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Submit(0));
    }

    #[test]
    fn height_counts_question_items_and_help() {
        assert_eq!(tools().height(80), 1 + 3 + 1);
    }

    #[test]
    fn height_of_an_empty_list_keeps_question_and_help() {
        assert_eq!(numbers(0).height(80), 1 + 1);
    }

    #[test]
    fn height_grows_when_the_question_wraps() {
        let select = Select::new("a long question here").item(1, "one", "");
        // "a long" / "question" / "here"
        assert_eq!(select.height(10), 3 + 1 + 1);
    }

    #[test]
    fn height_with_zero_columns_does_not_panic() {
        assert_eq!(tools().height(0), tools().height(1));
    }

    #[test]
    fn renders_question_items_and_help() {
        let mut select = tools();
        let rows = rendered(&mut select, 40, 6);
        assert_eq!(
            rows,
            [
                "Pick a tool",
                "● Claude  (agents)",
                "○ Copilot",
                "○ Cursor",
                "",
                "↑/↓ move · enter select · esc cancel",
            ]
        );
    }

    #[test]
    fn render_shows_the_hint_only_under_the_cursor() {
        let mut select = tools();
        press(&mut select, KeyCode::Down);
        let rows = rendered(&mut select, 40, 6);
        assert_eq!(rows[1..4], ["○ Claude", "● Copilot  (chat)", "○ Cursor"]);
    }

    #[test]
    fn render_item_without_hint_shows_only_the_label() {
        let mut select = numbers(2);
        let mut terminal = Terminal::new(TestBackend::new(20, 4)).unwrap();
        terminal.draw(|frame| select.render(frame)).unwrap();
        // No "  ()" and no trailing spaces written after the label.
        let buffer = terminal.backend().buffer();
        assert_eq!(buffer[(7, 1)].symbol(), "0");
        assert_eq!(buffer[(8, 1)], ratatui::buffer::Cell::EMPTY);
    }

    #[test]
    fn render_styles_the_cursor_marker() {
        let mut select = tools();
        let mut terminal = Terminal::new(TestBackend::new(40, 5)).unwrap();
        terminal.draw(|frame| select.render(frame)).unwrap();
        let cell = &terminal.backend().buffer()[(0, 1)];
        assert_eq!(cell.symbol(), "●");
        assert_eq!(cell.fg, theme::SELECTION.fg.unwrap());
        assert!(cell.modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn render_wraps_a_long_question() {
        let mut select = Select::new("a long question here").item(1, "one", "");
        let rows = rendered(&mut select, 10, 5);
        assert_eq!(rows[..3], ["a long", "question", "here"]);
    }

    #[test]
    fn render_scrolls_with_the_cursor() {
        let mut select = numbers(10);
        // Title, 3 list rows, help.
        for _ in 0..4 {
            press(&mut select, KeyCode::Down);
        }
        let rows = rendered(&mut select, 50, 5);
        assert_eq!(
            rows[1..],
            [
                "○ item-2",
                "○ item-3",
                "● item-4",
                "↑/↓ move · enter select · esc cancel · 5/10",
            ]
        );
    }

    #[test]
    fn render_scrolls_to_the_end() {
        let mut select = numbers(10);
        rendered(&mut select, 40, 5);
        press(&mut select, KeyCode::End);
        let rows = rendered(&mut select, 40, 5);
        assert_eq!(rows[1..4], ["○ item-7", "○ item-8", "● item-9"]);
    }

    #[test]
    fn render_cuts_a_long_label_at_the_edge() {
        let mut select = Select::new("Pick")
            .item(1, "a-label-much-wider-than-the-terminal", "")
            .item(2, "next", "");
        let rows = rendered(&mut select, 20, 4);
        assert_eq!(rows[1], "● a-label-much-wider");
        assert_eq!(rows[2], "○ next");
    }

    #[test]
    fn no_panic_for_empty_select() {
        let mut select = numbers(0);
        rendered(&mut select, 40, 5);
    }

    #[test]
    fn summary_shows_the_chosen_item() {
        // Same order as `run`: the summary is built right after Enter submits the cursor's item.
        let mut select = tools();
        press(&mut select, KeyCode::Down);
        let Outcome::Submit(answer) = press(&mut select, KeyCode::Enter) else {
            panic!("Enter should submit");
        };
        assert_eq!(
            select.summary(Some(&answer)).to_string(),
            "✓ Pick a tool Copilot"
        );
    }

    #[test]
    fn summary_marks_a_cancelled_question() {
        let select = tools();
        assert_eq!(select.summary(None).to_string(), "✗ Pick a tool");
    }

    fn key(code: KeyCode) -> io::Result<Event> {
        Ok(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
    }

    #[test]
    fn drive_returns_the_chosen_value() {
        let mut terminal = Terminal::new(TestBackend::new(40, 5)).unwrap();
        let answer = drive(
            &mut terminal,
            &mut tools(),
            [key(KeyCode::Down), key(KeyCode::Enter)],
        );
        assert_eq!(answer.unwrap(), "copilot");
    }

    #[test]
    fn drive_cancels_on_esc() {
        let mut terminal = Terminal::new(TestBackend::new(40, 5)).unwrap();
        let error = drive(&mut terminal, &mut tools(), [key(KeyCode::Esc)]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    }
}
