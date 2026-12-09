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
use std::io;
use std::ops::Range;

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, Paragraph, Wrap};

use super::Prompt;
use super::list::{Item, ListCursor};
use super::rows::{GroupMark, Row, append_row, build_rows, group_mark, header_of};
use super::{Outcome, run, theme};

#[derive(PartialEq)]
pub enum SelectionPolicy {
    Single,
    Multiple,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MultiSelectLayout {
    List,
    Tree,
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
    layout: MultiSelectLayout,
    collapsed: HashSet<String>,
    rows: Vec<Row>,
    // Row of the last group's header, so `item_with_group` can extend that group.
    open_header: Option<usize>,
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
            layout: MultiSelectLayout::List,
            collapsed: HashSet::new(),
            rows: Vec::new(),
            open_header: None,
        }
    }

    #[must_use]
    pub fn layout(mut self, layout: MultiSelectLayout) -> Self {
        if self.layout != layout {
            self.layout = layout;
            self.refresh();
        }
        self
    }

    #[must_use]
    pub fn item(self, data: T, title: impl Into<String>, info: impl Into<String>) -> Self {
        self.item_with_group(data, title, info, "")
    }

    #[must_use]
    pub fn item_with_group(
        mut self,
        data: T,
        title: impl Into<String>,
        info: impl Into<String>,
        group: impl Into<String>,
    ) -> Self {
        let item = Item {
            data,
            title: title.into(),
            info: info.into(),
            group: group.into(),
        };
        // Appending keeps building the list linear; a full `refresh` per item would be quadratic.
        append_row(
            &mut self.rows,
            &mut self.open_header,
            self.items.len(),
            &item.group,
            self.layout,
            &self.collapsed,
        );
        self.items.push(item);
        self.cursor.resize(self.rows.len());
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

    /// Draws the visible row at `row`, which is a row index, not an item index.
    fn display(&self, row: usize) -> Line<'_> {
        let current = self.cursor.current_index() == row;
        match self.rows.get(row) {
            None => Line::raw("<empty>"),
            Some(Row::Leaf { item }) => self.display_leaf(*item, current),
            Some(Row::Header {
                label,
                expanded,
                children,
            }) => self.display_group(label, *expanded, children, current),
        }
    }

    fn display_leaf(&self, index: usize, current: bool) -> Line<'_> {
        let Some(item) = self.items.get(index) else {
            return Line::raw("<empty>");
        };
        let selected = self.selection.binary_search(&index).is_ok();
        let icon = match (&self.policy, selected) {
            (SelectionPolicy::Multiple, true) => "◼",
            (SelectionPolicy::Multiple, false) => "◻",
            (SelectionPolicy::Single, true) => "●",
            (SelectionPolicy::Single, false) => "○",
        };
        let mut line = item.display(current, icon);
        // Leaves under a header are indented; loose leaves and the flat list are not.
        if self.layout == MultiSelectLayout::Tree && !item.group.is_empty() {
            line.spans.insert(0, Span::raw("    "));
        }
        line
    }

    fn display_group(
        &self,
        label: &str,
        expanded: bool,
        children: &Range<usize>,
        current: bool,
    ) -> Line<'static> {
        let arrow = if expanded { "▾" } else { "▸" };
        // The full and empty marks are the leaves' own, so the eye ties them together.
        let mark = match group_mark(children, &self.selection) {
            GroupMark::Full => "◼",
            GroupMark::Empty => "◻",
            GroupMark::Partial => "◧",
        };
        let style = if current {
            theme::SELECTION
        } else {
            theme::TITLE
        };
        Line::from(vec![
            Span::styled(format!(" {arrow} {mark} {label}"), style),
            Span::raw("  "),
            Span::styled(format!("({})", children.len()), theme::INFO),
        ])
    }

    fn help(&self) -> Line<'static> {
        match &self.error {
            Some(error) => Line::styled(error.clone(), theme::ERROR),
            None => {
                let fold = match self.layout {
                    MultiSelectLayout::List => "",
                    MultiSelectLayout::Tree => " · ←/→ fold",
                };
                let all = match self.policy {
                    SelectionPolicy::Multiple => " · a all",
                    SelectionPolicy::Single => "",
                };
                let mut help =
                    format!("↑/↓ move{fold} · space toggle{all} · enter confirm · esc cancel");

                if self.cursor.current_range().len() < self.cursor.len() {
                    let position = self.cursor.current_index() + 1;
                    help.push_str(&format!(" · {position}/{}", self.cursor.len()));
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

    /// Selects every child of a group, or clears them all when they already are.
    /// A group cannot be selected under `SelectionPolicy::Single`, so then it does nothing.
    fn toggle_group(&mut self, children: Range<usize>) {
        if self.policy == SelectionPolicy::Single {
            return;
        }
        if group_mark(&children, &self.selection) == GroupMark::Full {
            self.selection.retain(|index| !children.contains(index));
        } else {
            for index in children {
                self.select(index);
            }
        }
    }

    /// Folds or unfolds the group whose header is at row `header`, leaving the cursor on it.
    /// The selection is left untouched.
    fn set_expanded(&mut self, header: usize, expanded: bool) {
        let Some(Row::Header { label, .. }) = self.rows.get(header) else {
            return;
        };
        let label = label.clone();
        if expanded {
            self.collapsed.remove(&label);
        } else {
            self.collapsed.insert(label);
        }
        // Rows after the header shift, so put the cursor back on it explicitly
        // instead of trusting the clamp in `resize`.
        self.refresh();
        self.cursor.set_current_index(header);
    }

    fn refresh(&mut self) {
        let groups: Vec<&str> = self.items.iter().map(|item| item.group.as_str()).collect();
        self.rows = build_rows(&groups, self.layout, &self.collapsed);
        self.open_header = self
            .rows
            .iter()
            .rposition(|row| matches!(row, Row::Header { .. }));
        self.cursor.resize(self.rows.len());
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
        let items = self.cursor.len();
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

        let current = self.cursor.current_index();
        match key.code {
            KeyCode::Char(' ') => match self.rows.get(current).cloned() {
                Some(Row::Leaf { item }) => self.toggle_selection(item),
                Some(Row::Header { children, .. }) => self.toggle_group(children),
                None => {}
            },
            KeyCode::Left => {
                // On a leaf this folds the group it belongs to and moves the cursor up to it.
                if let Some(header) = header_of(&self.rows, current) {
                    self.set_expanded(header, false);
                }
            }
            KeyCode::Right => {
                if let Some(Row::Header { expanded, .. }) = self.rows.get(current) {
                    if *expanded {
                        // The first child is the next row.
                        self.cursor.set_current_index(current + 1);
                    } else {
                        self.set_expanded(current, true);
                    }
                }
            }
            KeyCode::Enter if matches!(self.rows.get(current), Some(Row::Header { .. })) => {
                // Enter on a header folds or unfolds it; it never submits.
                if let Some(Row::Header { expanded, .. }) = self.rows.get(current) {
                    self.set_expanded(current, !*expanded);
                }
            }
            KeyCode::Char('a') => match self.policy {
                SelectionPolicy::Single => {}
                SelectionPolicy::Multiple => {
                    if self.selection.len() == self.items.len() {
                        self.selection = vec![];
                    } else {
                        self.selection = (0..self.items.len()).collect();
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

    /// Two groups and a loose sentinel, as `select_from_list` builds them for skills.
    fn grouped(layout: MultiSelectLayout) -> MultiSelect<&'static str> {
        MultiSelect::new("Pick skills")
            .layout(layout)
            .item_with_group("a", "Alpha", "", "Build")
            .item_with_group("b", "Beta", "", "Build")
            .item_with_group("c", "Gamma", "", "Review")
            .item("all", "All of the above", "")
    }

    #[test]
    fn tree_renders_headers_and_indented_leaves() {
        let mut select = grouped(MultiSelectLayout::Tree);
        assert_eq!(
            rendered(&mut select, 40, 8)[..7],
            [
                "Pick skills",
                " ▾ ◻ Build  (2)",
                "     ◻ Alpha",
                "     ◻ Beta",
                " ▾ ◻ Review  (1)",
                "     ◻ Gamma",
                " ◻ All of the above",
            ]
        );
    }

    #[test]
    fn tree_height_counts_the_headers() {
        let select = grouped(MultiSelectLayout::Tree);
        assert_eq!(select.height(40), 1 + 6 + 1);
    }

    #[test]
    fn list_layout_ignores_the_groups() {
        let mut select = grouped(MultiSelectLayout::List);
        assert_eq!(
            rendered(&mut select, 40, 6)[..5],
            [
                "Pick skills",
                " ◻ Alpha",
                " ◻ Beta",
                " ◻ Gamma",
                " ◻ All of the above",
            ]
        );
        assert_eq!(select.height(40), 1 + 4 + 1);
    }

    #[test]
    fn tree_layout_set_after_the_items_renders_the_same() {
        let mut after = MultiSelect::new("Pick skills")
            .item_with_group("a", "Alpha", "", "Build")
            .item_with_group("b", "Beta", "", "Build")
            .item_with_group("c", "Gamma", "", "Review")
            .item("all", "All of the above", "")
            .layout(MultiSelectLayout::Tree);
        let mut before = grouped(MultiSelectLayout::Tree);
        assert_eq!(rendered(&mut after, 40, 8), rendered(&mut before, 40, 8));
    }

    #[test]
    fn items_added_after_the_tree_layout_extend_the_last_group() {
        let mut select = MultiSelect::new("Pick skills")
            .item_with_group("a", "Alpha", "", "Build")
            .layout(MultiSelectLayout::Tree)
            .item_with_group("b", "Beta", "", "Build")
            .item_with_group("c", "Gamma", "", "Review")
            .item("all", "All of the above", "");
        let mut expected = grouped(MultiSelectLayout::Tree);
        assert_eq!(rendered(&mut select, 40, 8), rendered(&mut expected, 40, 8));
    }

    #[test]
    fn tree_highlights_the_row_under_the_cursor() {
        let mut select = grouped(MultiSelectLayout::Tree);
        let buffer = rendered_cells(&mut select, 40, 8);
        assert_eq!(buffer[(5, 1)].fg, theme::SELECTION.fg.unwrap(), "header");
        assert_eq!(buffer[(5, 2)].fg, Color::Reset, "first leaf");

        // The first leaf is row 1 but item 0: the highlight must follow the row.
        press(&mut select, KeyCode::Down);
        let buffer = rendered_cells(&mut select, 40, 8);
        assert_eq!(buffer[(5, 1)].fg, theme::TITLE.fg.unwrap(), "header");
        assert_eq!(
            buffer[(5, 2)].fg,
            theme::SELECTION.fg.unwrap(),
            "first leaf"
        );
        assert_eq!(buffer[(5, 3)].fg, Color::Reset, "second leaf");
    }

    #[test]
    fn tree_header_count_is_dimmed() {
        let mut select = grouped(MultiSelectLayout::Tree);
        let buffer = rendered_cells(&mut select, 40, 8);
        // " ▾ ◻ Build  (2)": the count starts at column 12.
        assert_eq!(buffer[(12, 1)].symbol(), "(");
        assert_eq!(buffer[(12, 1)].fg, theme::INFO.fg.unwrap());
    }

    #[test]
    fn tree_header_mark_follows_the_selection_of_its_children() {
        let mut select = grouped(MultiSelectLayout::Tree);

        select.selection = vec![0];
        let rows = rendered(&mut select, 40, 8);
        assert_eq!(rows[1], " ▾ ◧ Build  (2)");
        assert_eq!(rows[2], "     ◼ Alpha");
        assert_eq!(rows[4], " ▾ ◻ Review  (1)");

        select.selection = vec![0, 1];
        let rows = rendered(&mut select, 40, 8);
        assert_eq!(rows[1], " ▾ ◼ Build  (2)");
        assert_eq!(rows[4], " ▾ ◻ Review  (1)");
    }

    #[test]
    fn collapsed_group_hides_its_leaves_and_keeps_its_mark() {
        let mut select = grouped(MultiSelectLayout::Tree);
        select.selection = vec![0];
        select.collapsed.insert("Build".to_string());
        select.refresh();

        assert_eq!(
            rendered(&mut select, 40, 6)[..5],
            [
                "Pick skills",
                " ▸ ◧ Build  (2)",
                " ▾ ◻ Review  (1)",
                "     ◻ Gamma",
                " ◻ All of the above",
            ]
        );
        assert_eq!(select.height(40), 1 + 4 + 1);
    }

    #[test]
    fn left_on_a_leaf_folds_its_group_and_moves_to_the_header() {
        let mut select = grouped(MultiSelectLayout::Tree);
        press_all(&mut select, &[KeyCode::Down, KeyCode::Down, KeyCode::Left]);
        assert_eq!(select.cursor.current_index(), 0);
        assert_eq!(
            rendered(&mut select, 40, 6)[..5],
            [
                "Pick skills",
                " ▸ ◻ Build  (2)",
                " ▾ ◻ Review  (1)",
                "     ◻ Gamma",
                " ◻ All of the above",
            ]
        );
    }

    #[test]
    fn right_unfolds_a_folded_header_and_keeps_the_cursor_on_it() {
        let mut select = grouped(MultiSelectLayout::Tree);
        press_all(&mut select, &[KeyCode::Left, KeyCode::Right]);
        assert_eq!(select.cursor.current_index(), 0);
        assert_eq!(rendered(&mut select, 40, 8)[2], "     ◻ Alpha");
    }

    #[test]
    fn right_on_an_unfolded_header_enters_its_first_child() {
        let mut select = grouped(MultiSelectLayout::Tree);
        press_all(&mut select, &[KeyCode::Down, KeyCode::Down, KeyCode::Down]);
        assert_eq!(select.cursor.current_index(), 3, "on the Review header");
        press(&mut select, KeyCode::Right);
        assert_eq!(select.cursor.current_index(), 4, "on Gamma");
    }

    #[test]
    fn folding_a_later_group_keeps_the_cursor_on_its_header() {
        let mut select = grouped(MultiSelectLayout::Tree);
        // Fold Build first so that every row after it shifts, then fold Review from its leaf.
        press_all(
            &mut select,
            &[KeyCode::Left, KeyCode::Down, KeyCode::Down, KeyCode::Left],
        );
        assert_eq!(select.cursor.current_index(), 1);
        assert_eq!(rendered(&mut select, 40, 5)[2], " ▸ ◻ Review  (1)");
    }

    #[test]
    fn left_and_right_do_nothing_on_a_loose_leaf_or_in_the_flat_list() {
        let mut select = grouped(MultiSelectLayout::Tree);
        press(&mut select, KeyCode::End);
        press_all(&mut select, &[KeyCode::Left, KeyCode::Right]);
        assert_eq!(select.cursor.current_index(), 5);
        assert_eq!(select.cursor.len(), 6);

        let mut flat = grouped(MultiSelectLayout::List);
        press(&mut flat, KeyCode::Down);
        press_all(&mut flat, &[KeyCode::Left, KeyCode::Right]);
        assert_eq!(flat.cursor.current_index(), 1);
        assert_eq!(flat.cursor.len(), 4);
    }

    #[test]
    fn enter_on_a_header_folds_it_without_submitting_or_complaining() {
        let mut select = grouped(MultiSelectLayout::Tree);
        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Continue);
        assert_eq!(select.error, None, "required must not fire on a header");
        assert_eq!(select.cursor.len(), 4);

        assert_eq!(press(&mut select, KeyCode::Enter), Outcome::Continue);
        assert_eq!(select.cursor.len(), 6);
    }

    #[test]
    fn space_on_a_leaf_toggles_its_item_not_its_row() {
        let mut select = grouped(MultiSelectLayout::Tree);
        // Row 4 is Gamma, which is item 2.
        press_all(
            &mut select,
            &[KeyCode::Down, KeyCode::Down, KeyCode::Down, KeyCode::Down],
        );
        press(&mut select, KeyCode::Char(' '));
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit(vec!["c"])
        );
    }

    #[test]
    fn space_on_a_header_selects_the_whole_group_then_clears_it() {
        let mut select = grouped(MultiSelectLayout::Tree);
        press(&mut select, KeyCode::Char(' '));
        assert_eq!(select.selection, [0, 1]);
        press(&mut select, KeyCode::Char(' '));
        assert!(select.selection.is_empty());
    }

    #[test]
    fn space_on_a_partly_selected_header_selects_the_rest() {
        let mut select = grouped(MultiSelectLayout::Tree);
        press_all(
            &mut select,
            &[KeyCode::Down, KeyCode::Char(' '), KeyCode::Up],
        );
        assert_eq!(rendered(&mut select, 40, 8)[1], " ▾ ◧ Build  (2)");
        press(&mut select, KeyCode::Char(' '));
        assert_eq!(select.selection, [0, 1]);
    }

    #[test]
    fn space_on_a_header_does_nothing_under_the_single_policy() {
        let mut select = single(grouped(MultiSelectLayout::Tree));
        press(&mut select, KeyCode::Char(' '));
        assert!(select.selection.is_empty());
    }

    #[test]
    fn submitting_with_a_folded_group_returns_its_selected_items() {
        let mut select = grouped(MultiSelectLayout::Tree);
        press_all(
            &mut select,
            &[
                KeyCode::Char(' '),
                KeyCode::Left,
                KeyCode::Down,
                KeyCode::Down,
            ],
        );
        press(&mut select, KeyCode::Char(' '));
        // Build is folded and still selected; the cursor is on Gamma.
        assert_eq!(press(&mut select, KeyCode::End), Outcome::Continue);
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit(vec!["a", "b", "c"])
        );
    }

    #[test]
    fn a_selects_every_item_even_with_a_folded_group() {
        let mut select = grouped(MultiSelectLayout::Tree);
        // Fold Build, then leave its header: enter on a header folds, it does not submit.
        press_all(
            &mut select,
            &[KeyCode::Left, KeyCode::Char('a'), KeyCode::End],
        );
        // Count what is submitted, not what is drawn: rows and items differ here.
        assert_eq!(
            press(&mut select, KeyCode::Enter),
            Outcome::Submit(vec!["a", "b", "c", "all"])
        );
    }

    #[test]
    fn both_layouts_submit_the_same_items() {
        for layout in [MultiSelectLayout::List, MultiSelectLayout::Tree] {
            let mut select = grouped(layout).initial_values(vec!["b"]);
            press(&mut select, KeyCode::Char('a'));
            press(&mut select, KeyCode::Char('a'));
            press(&mut select, KeyCode::Char('a'));
            // The last row is the sentinel, a leaf in both layouts.
            press(&mut select, KeyCode::End);
            assert_eq!(
                press(&mut select, KeyCode::Enter),
                Outcome::Submit(vec!["a", "b", "c", "all"]),
                "{layout:?}"
            );
        }
    }

    #[test]
    fn tree_help_adds_the_fold_hint() {
        let mut select = grouped(MultiSelectLayout::Tree);
        assert_eq!(
            rendered(&mut select, 100, 8)[7],
            "↑/↓ move · ←/→ fold · space toggle · a all · enter confirm · esc cancel"
        );
        let mut select = grouped(MultiSelectLayout::List);
        assert_eq!(rendered(&mut select, 100, 6)[5], HELP);
    }

    #[test]
    fn position_counts_the_visible_rows() {
        let mut select = grouped(MultiSelectLayout::Tree);
        press(&mut select, KeyCode::Left);
        // Four rows remain; a two-row list leaves two of them off screen.
        let help = rendered(&mut select, 100, 4).pop().unwrap();
        assert!(help.ends_with(" · 1/4"), "{help}");
    }

    // Captured from the flat list as it rendered before the tree existed, styles
    // included. The commands and agents selectors must keep drawing exactly this.
    const FLAT_TOOLS: &str = r#"Buffer {
    area: Rect { x: 0, y: 0, width: 80, height: 5 },
    content: [
        "Pick tools                                                                      ",
        " ◼ Claude                                                                       ",
        " ◻ Copilot  (chat)                                                              ",
        " ◻ Cursor                                                                       ",
        "↑/↓ move · space toggle · a all · enter confirm · esc cancel · 1 selected       ",
    ],
    styles: [
        x: 0, y: 0, fg: Blue, bg: Reset, underline: Reset, modifier: BOLD,
        x: 10, y: 0, fg: Reset, bg: Reset, underline: Reset, modifier: NONE,
        x: 0, y: 2, fg: Cyan, bg: Reset, underline: Reset, modifier: BOLD,
        x: 10, y: 2, fg: Reset, bg: Reset, underline: Reset, modifier: NONE,
        x: 12, y: 2, fg: DarkGray, bg: Reset, underline: Reset, modifier: NONE,
        x: 18, y: 2, fg: Reset, bg: Reset, underline: Reset, modifier: NONE,
        x: 0, y: 4, fg: DarkGray, bg: Reset, underline: Reset, modifier: NONE,
    ]
}"#;
    const FLAT_SCROLLED: &str = r#"Buffer {
    area: Rect { x: 0, y: 0, width: 80, height: 5 },
    content: [
        "Pick numbers                                                                    ",
        " ◻ item-0                                                                       ",
        " ◼ item-1                                                                       ",
        " ◻ item-2                                                                       ",
        "↑/↓ move · space toggle · a all · enter confirm · esc cancel · 2/10 · 1 selected",
    ],
    styles: [
        x: 0, y: 0, fg: Blue, bg: Reset, underline: Reset, modifier: BOLD,
        x: 12, y: 0, fg: Reset, bg: Reset, underline: Reset, modifier: NONE,
        x: 0, y: 2, fg: Cyan, bg: Reset, underline: Reset, modifier: BOLD,
        x: 9, y: 2, fg: Reset, bg: Reset, underline: Reset, modifier: NONE,
        x: 0, y: 4, fg: DarkGray, bg: Reset, underline: Reset, modifier: NONE,
    ]
}"#;

    #[test]
    fn flat_list_renders_exactly_as_before_the_tree() {
        let mut select = tools();
        press_all(&mut select, &[KeyCode::Char(' '), KeyCode::Down]);
        let buffer = rendered_cells(&mut select, 80, 5);
        assert_eq!(format!("{buffer:?}"), FLAT_TOOLS);
        assert_eq!(select.height(80), 5);
    }

    #[test]
    fn scrolled_flat_list_renders_exactly_as_before_the_tree() {
        let mut select = numbers(10);
        press_all(&mut select, &[KeyCode::Down, KeyCode::Char(' ')]);
        let buffer = rendered_cells(&mut select, 80, 5);
        assert_eq!(format!("{buffer:?}"), FLAT_SCROLLED);
        assert_eq!(select.height(80), 1 + 10 + 1);
    }
}
