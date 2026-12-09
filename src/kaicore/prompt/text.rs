/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/

use super::{Outcome, Prompt, theme};

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use unicode_segmentation::UnicodeSegmentation;

const REQUIRED: &str = "Please enter a value.";
const INFO: &str = "enter confirm · esc cancel";
const PREFIX: &str = "> ";

/// One line of text and the cursor in it. The cursor is a character index and always sits on a
/// grapheme boundary.
struct LineEditor {
    text: String,
    cursor: usize,
}

impl LineEditor {
    fn new() -> Self {
        Self {
            text: String::new(),
            cursor: 0,
        }
    }

    fn len(&self) -> usize {
        self.text.chars().count()
    }

    /// Byte offset of the character at `index`, or the end of the text.
    fn byte_at(&self, index: usize) -> usize {
        self.text
            .char_indices()
            .nth(index)
            .map_or(self.text.len(), |(i, _)| i)
    }

    /// Character index of the grapheme start before the cursor, so a base character and its
    /// combining marks are moved over and deleted together.
    fn previous_boundary(&self) -> usize {
        let at = self.byte_at(self.cursor);
        self.text[..at]
            .graphemes(true)
            .next_back()
            .map_or(0, |g| self.cursor - g.chars().count())
    }

    /// Character index of the grapheme end after the cursor.
    fn next_boundary(&self) -> usize {
        let at = self.byte_at(self.cursor);
        self.text[at..]
            .graphemes(true)
            .next()
            .map_or(self.cursor, |g| self.cursor + g.chars().count())
    }

    /// Inserts pasted text in one go. The field holds a single line, so newlines and other
    /// control characters are dropped.
    fn insert_str(&mut self, text: &str) {
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        let at = self.byte_at(self.cursor);
        self.text.insert_str(at, &text);
        self.cursor += text.chars().count();
    }

    fn insert(&mut self, c: char) {
        let at = self.byte_at(self.cursor);
        self.text.insert(at, c);
        self.cursor += 1;
    }

    fn delete_before(&mut self) {
        let start = self.previous_boundary();
        let range = self.byte_at(start)..self.byte_at(self.cursor);
        self.text.replace_range(range, "");
        self.cursor = start;
    }

    fn delete_after(&mut self) {
        let range = self.byte_at(self.cursor)..self.byte_at(self.next_boundary());
        self.text.replace_range(range, "");
    }

    fn delete_to_start(&mut self) {
        let end = self.byte_at(self.cursor);
        self.text.replace_range(..end, "");
        self.cursor = 0;
    }

    fn move_left(&mut self) {
        self.cursor = self.previous_boundary();
    }

    fn move_right(&mut self) {
        self.cursor = self.next_boundary();
    }

    fn move_home(&mut self) {
        self.cursor = 0;
    }

    fn move_end(&mut self) {
        self.cursor = self.len();
    }

    fn delete_word(&mut self) {
        let end = self.byte_at(self.cursor);
        let new_cursor = self.text[..end]
            .chars()
            .rev()
            .skip_while(|c| c.is_whitespace())
            .skip_while(|c| !c.is_whitespace())
            .count();
        let start = self.byte_at(new_cursor);
        self.text.replace_range(start..end, "");
        self.cursor = new_cursor;
    }

    /// The part of `text` that fits in `columns` with the cursor visible, and the column of the
    /// cursor inside it. `text` has one character per character of the edited text, so it can be
    /// the text itself or a mask of it.
    fn window(&self, text: &str, columns: usize) -> (String, usize) {
        let chars: Vec<char> = text.chars().collect();
        // The character under the cursor has to be visible too. At the end of the text the
        // cursor takes the column reserved after `columns`.
        let under = chars.get(self.cursor).copied().map_or(0, char_width);
        let mut width = chars[..self.cursor]
            .iter()
            .copied()
            .map(char_width)
            .sum::<usize>()
            + under;
        let mut start = 0;
        while width > columns && start < self.cursor {
            width -= char_width(chars[start]);
            start += 1;
        }

        let mut used = 0;
        let visible: String = chars[start..]
            .iter()
            .copied()
            .take_while(|&c| {
                used += char_width(c);
                used <= columns
            })
            .collect();
        (visible, width - under)
    }
}

fn char_width(c: char) -> usize {
    Span::raw(c.encode_utf8(&mut [0; 4]) as &str).width()
}

fn title_paragraph(title: &str) -> Paragraph<'_> {
    Paragraph::new(Line::styled(title, theme::TITLE)).wrap(Wrap { trim: false })
}

type ValidateFn = Box<dyn Fn(&str) -> Result<(), String> + 'static>;

/// What `Input` and `Password` share: the question, the editor and the Enter checks.
struct TextField {
    title: String,
    required: bool,
    editor: LineEditor,
    default_input: Option<String>,
    validate: Option<ValidateFn>,
    /// Draw each character as `•`.
    masked: bool,
    error: Option<String>,
}

impl TextField {
    fn new(title: String, masked: bool) -> Self {
        Self {
            title,
            required: true,
            editor: LineEditor::new(),
            default_input: None,
            validate: None,
            masked,
            error: None,
        }
    }

    /// The line left after the prompt closes; a masked answer is never shown.
    fn summary(&self, answer: Option<&String>) -> Line<'static> {
        let title = &self.title;
        match answer {
            Some(_) if self.masked => Line::styled(format!("✓ {title}"), theme::SUCCESS),
            Some(answer) => Line::from(vec![
                Span::styled(format!("✓ {title} "), theme::SUCCESS),
                Span::raw(answer.clone()),
            ]),
            None => Line::styled(format!("✗ {title}"), theme::CANCELLED),
        }
    }

    /// What Enter submits: the text, or the default while the text is empty.
    fn answer(&self) -> &str {
        match &self.default_input {
            Some(default) if self.editor.text.is_empty() => default,
            _ => &self.editor.text,
        }
    }

    fn height(&self, columns: u16) -> u16 {
        let lines = title_paragraph(&self.title)
            .line_count(columns.max(1))
            .max(1);
        u16::try_from(lines).unwrap_or(u16::MAX).saturating_add(2)
    }

    fn handle_key(&mut self, key: KeyEvent) -> Outcome<String> {
        self.error = None; // any key clears the "Please enter a value." message
        if key.code == KeyCode::Enter {
            return self.submit();
        }

        let ctrl = key.modifiers == KeyModifiers::CONTROL;
        // On Windows crossterm reports AltGr as CONTROL | ALT, and it types characters such as
        // '@' or '\\' on many layouts.
        let altgr = key
            .modifiers
            .contains(KeyModifiers::CONTROL | KeyModifiers::ALT);
        let typing = altgr
            || !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);

        let editor = &mut self.editor;
        match key.code {
            KeyCode::Char(c) if typing => editor.insert(c),
            KeyCode::Char('a') if ctrl => editor.move_home(),
            KeyCode::Char('e') if ctrl => editor.move_end(),
            KeyCode::Char('u') if ctrl => editor.delete_to_start(),
            KeyCode::Char('w') if ctrl => editor.delete_word(),
            KeyCode::Backspace => editor.delete_before(),
            KeyCode::Delete => editor.delete_after(),
            KeyCode::Left => editor.move_left(),
            KeyCode::Right => editor.move_right(),
            KeyCode::Home => editor.move_home(),
            KeyCode::End => editor.move_end(),
            _ => {}
        }
        Outcome::Continue
    }

    /// Enter: the answer if it passes the required check and the validator, otherwise the
    /// error to show.
    fn submit(&mut self) -> Outcome<String> {
        let answer = self.answer();
        if self.required && answer.is_empty() {
            self.error = Some(REQUIRED.into());
            return Outcome::Continue;
        }

        if let Some(validate_fn) = &self.validate
            && let Err(err) = validate_fn(answer)
        {
            self.error = Some(err);
            return Outcome::Continue;
        }
        Outcome::Submit(answer.to_string())
    }

    fn paste(&mut self, text: &str) {
        self.error = None;
        self.editor.insert_str(text);
    }

    fn render(&self, frame: &mut Frame) {
        let [title_area, input_area, help_area] = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(frame.area());

        // The mask has one character per character of the text, so `window` works on either.
        let mask;
        let text = if self.masked {
            mask = "•".repeat(self.editor.len());
            &mask
        } else {
            &self.editor.text
        };

        // The `> ` prefix and one column for the cursor after the last character.
        let columns = usize::from(input_area.width).saturating_sub(PREFIX.len() + 1);
        let (visible, cursor) = self.editor.window(text, columns);
        let input = if text.is_empty() {
            Span::styled(self.default_input.as_deref().unwrap_or(""), theme::INFO)
        } else {
            Span::raw(visible)
        };
        let help = match &self.error {
            Some(error) => Line::styled(error.as_str(), theme::ERROR),
            None => Line::styled(INFO, theme::INFO),
        };

        frame.render_widget(title_paragraph(&self.title), title_area);
        frame.render_widget(Line::from(vec![Span::raw(PREFIX), input]), input_area);
        frame.render_widget(help, help_area);

        let x = u16::try_from(PREFIX.len() + cursor).unwrap_or(u16::MAX);
        frame.set_cursor_position((input_area.x.saturating_add(x), input_area.y));
    }
}

pub struct Input {
    field: TextField,
}

impl Input {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            field: TextField::new(title.into(), false),
        }
    }

    #[must_use]
    pub fn default_input(mut self, value: impl Into<String>) -> Self {
        self.field.default_input = Some(value.into());
        self
    }

    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.field.required = required;
        self
    }

    /// Starts the editor with `text` and the cursor at its end.
    #[cfg(test)]
    #[must_use]
    fn text(mut self, text: impl Into<String>) -> Self {
        let editor = &mut self.field.editor;
        editor.text = text.into();
        editor.cursor = editor.len();
        self
    }

    #[must_use]
    pub fn validate(mut self, validate: impl Fn(&str) -> Result<(), String> + 'static) -> Self {
        self.field.validate = Some(Box::new(validate));
        self
    }

    pub fn interact(self) -> std::io::Result<String> {
        super::run(self)
    }
}

impl Prompt for Input {
    type Output = String;

    fn height(&self, columns: u16) -> u16 {
        self.field.height(columns)
    }

    fn handle_key(&mut self, key: KeyEvent) -> Outcome<Self::Output> {
        self.field.handle_key(key)
    }

    fn paste(&mut self, text: &str) {
        self.field.paste(text);
    }

    fn render(&mut self, frame: &mut Frame) {
        self.field.render(frame);
    }

    fn summary(&self, answer: Option<&Self::Output>) -> Line<'static> {
        self.field.summary(answer)
    }
}

pub struct Password {
    field: TextField,
}

impl Password {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            field: TextField::new(title.into(), true),
        }
    }

    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.field.required = required;
        self
    }

    pub fn interact(self) -> std::io::Result<String> {
        super::run(self)
    }
}

impl Prompt for Password {
    type Output = String;

    fn height(&self, columns: u16) -> u16 {
        self.field.height(columns)
    }

    fn handle_key(&mut self, key: KeyEvent) -> Outcome<Self::Output> {
        self.field.handle_key(key)
    }

    fn paste(&mut self, text: &str) {
        self.field.paste(text);
    }

    fn render(&mut self, frame: &mut Frame) {
        self.field.render(frame);
    }

    /// The answer is never shown.
    fn summary(&self, answer: Option<&Self::Output>) -> Line<'static> {
        self.field.summary(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::io;
    use std::rc::Rc;

    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{Event, KeyModifiers};

    use crate::kaicore::prompt::drive;

    fn press<P: Prompt>(prompt: &mut P, code: KeyCode) -> Outcome<P::Output> {
        prompt.handle_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn press_with<P: Prompt>(
        prompt: &mut P,
        code: KeyCode,
        modifiers: KeyModifiers,
    ) -> Outcome<P::Output> {
        prompt.handle_key(KeyEvent::new(code, modifiers))
    }

    fn type_text<P: Prompt<Output = String>>(prompt: &mut P, text: &str) {
        for c in text.chars() {
            assert_eq!(press(prompt, KeyCode::Char(c)), Outcome::Continue);
        }
    }

    // The editor is checked through the widget, so these are the only places that know how
    // `Input` stores it.
    fn text(input: &Input) -> &str {
        &input.field.editor.text
    }

    fn position(input: &Input) -> usize {
        input.field.editor.cursor
    }

    /// Draws `prompt` in a `width`-column area as tall as the prompt asks for.
    fn draw<P: Prompt>(prompt: &mut P, width: u16) -> Terminal<TestBackend> {
        let height = prompt.height(width);
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| prompt.render(frame)).unwrap();
        terminal
    }

    /// Text of each row, without styles.
    fn rows(terminal: &Terminal<TestBackend>) -> Vec<String> {
        let buffer = terminal.backend().buffer();
        (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
                    .trim_end()
                    .to_string()
            })
            .collect()
    }

    fn last_row(terminal: &Terminal<TestBackend>) -> String {
        rows(terminal).pop().unwrap()
    }

    fn key(code: KeyCode) -> io::Result<Event> {
        Ok(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
    }

    // Line editor

    #[test]
    fn typing_appends_and_moves_the_cursor() {
        let mut input = Input::new("Name?");
        type_text(&mut input, "abc");
        assert_eq!(text(&input), "abc");
        assert_eq!(position(&input), 3);
    }

    #[test]
    fn typing_inserts_at_the_cursor() {
        let mut input = Input::new("Name?");
        type_text(&mut input, "ac");
        press(&mut input, KeyCode::Left);
        type_text(&mut input, "b");
        assert_eq!(text(&input), "abc");
        assert_eq!(position(&input), 2);
    }

    #[test]
    fn backspace_removes_before_the_cursor() {
        let mut input = Input::new("Name?").text("abc");
        assert_eq!(press(&mut input, KeyCode::Backspace), Outcome::Continue);
        assert_eq!(text(&input), "ab");
        assert_eq!(position(&input), 2);

        press(&mut input, KeyCode::Home);
        press(&mut input, KeyCode::Backspace);
        assert_eq!(text(&input), "ab");
        assert_eq!(position(&input), 0);
    }

    #[test]
    fn backspace_in_the_middle() {
        let mut input = Input::new("Name?").text("abc");
        press(&mut input, KeyCode::Left);
        press(&mut input, KeyCode::Backspace);
        assert_eq!(text(&input), "ac");
        assert_eq!(position(&input), 1);
    }

    #[test]
    fn delete_removes_under_the_cursor() {
        let mut input = Input::new("Name?").text("abc");
        press(&mut input, KeyCode::Delete);
        assert_eq!(text(&input), "abc");
        assert_eq!(position(&input), 3);

        press(&mut input, KeyCode::Home);
        assert_eq!(press(&mut input, KeyCode::Delete), Outcome::Continue);
        assert_eq!(text(&input), "bc");
        assert_eq!(position(&input), 0);
    }

    #[test]
    fn arrows_stop_at_the_ends() {
        let mut input = Input::new("Name?").text("ab");
        press(&mut input, KeyCode::Right);
        assert_eq!(position(&input), 2);

        press(&mut input, KeyCode::Left);
        press(&mut input, KeyCode::Left);
        press(&mut input, KeyCode::Left);
        assert_eq!(position(&input), 0);

        press(&mut input, KeyCode::Right);
        assert_eq!(position(&input), 1);
    }

    #[test]
    fn home_and_end_jump_to_the_ends() {
        let mut input = Input::new("Name?").text("this is a test");
        press(&mut input, KeyCode::Home);
        assert_eq!(position(&input), 0);
        press(&mut input, KeyCode::End);
        assert_eq!(position(&input), 14);
    }

    #[test]
    fn ctrl_a_and_ctrl_e_jump_to_the_ends() {
        let mut input = Input::new("Name?").text("this is a test");
        press_with(&mut input, KeyCode::Char('a'), KeyModifiers::CONTROL);
        assert_eq!(position(&input), 0);
        press_with(&mut input, KeyCode::Char('e'), KeyModifiers::CONTROL);
        assert_eq!(position(&input), 14);
        assert_eq!(text(&input), "this is a test");
    }

    #[test]
    fn ctrl_u_removes_up_to_the_cursor() {
        let mut input = Input::new("Name?").text("abcd");
        press(&mut input, KeyCode::Left);
        press(&mut input, KeyCode::Left);
        press_with(&mut input, KeyCode::Char('u'), KeyModifiers::CONTROL);
        assert_eq!(text(&input), "cd");
        assert_eq!(position(&input), 0);
    }

    #[test]
    fn paste_inserts_at_the_cursor_without_newlines() {
        let mut input = Input::new("Name?").text("ad");
        press(&mut input, KeyCode::Left);
        input.paste("b\r\n\tc\n");
        assert_eq!(text(&input), "abcd");
        assert_eq!(position(&input), 3);
    }

    #[test]
    fn ctrl_w_removes_the_word_before_the_cursor() {
        let mut input = Input::new("Name?").text("foo bar  ");
        press_with(&mut input, KeyCode::Char('w'), KeyModifiers::CONTROL);
        assert_eq!(text(&input), "foo ");
        assert_eq!(position(&input), 4);

        press_with(&mut input, KeyCode::Char('w'), KeyModifiers::CONTROL);
        assert_eq!(text(&input), "");
        assert_eq!(position(&input), 0);
    }

    #[test]
    fn accented_characters_are_edited_as_one_character() {
        let mut input = Input::new("Name?");
        type_text(&mut input, "çã");
        assert_eq!(position(&input), 2);

        press(&mut input, KeyCode::Left);
        type_text(&mut input, "x");
        assert_eq!(text(&input), "çxã");

        press(&mut input, KeyCode::Backspace);
        press(&mut input, KeyCode::Delete);
        assert_eq!(text(&input), "ç");
        assert_eq!(position(&input), 1);
    }

    #[test]
    fn combining_marks_are_edited_with_their_base_character() {
        // "é" written as 'e' followed by U+0301 COMBINING ACUTE ACCENT.
        let decomposed = "e\u{301}";
        let mut input = Input::new("Name?");
        type_text(&mut input, decomposed);

        press(&mut input, KeyCode::Left);
        type_text(&mut input, "x");
        assert_eq!(text(&input), format!("x{decomposed}"));

        press(&mut input, KeyCode::Delete);
        assert_eq!(text(&input), "x");

        type_text(&mut input, decomposed);
        press(&mut input, KeyCode::Backspace);
        assert_eq!(text(&input), "x");
    }

    #[test]
    fn shift_letters_are_typed() {
        let mut input = Input::new("Name?");
        press_with(&mut input, KeyCode::Char('A'), KeyModifiers::SHIFT);
        assert_eq!(text(&input), "A");
    }

    #[test]
    fn ctrl_letters_are_not_typed() {
        let mut input = Input::new("Name?").text("abc");
        for c in ['b', 'k'] {
            assert_eq!(
                press_with(&mut input, KeyCode::Char(c), KeyModifiers::CONTROL),
                Outcome::Continue
            );
        }
        assert_eq!(text(&input), "abc");
        assert_eq!(position(&input), 3);
    }

    #[test]
    fn alt_letters_are_not_typed() {
        let mut input = Input::new("Name?").text("abc");
        press_with(&mut input, KeyCode::Char('x'), KeyModifiers::ALT);
        assert_eq!(text(&input), "abc");
    }

    #[test]
    fn altgr_characters_are_typed() {
        // On Windows crossterm reports AltGr as CONTROL | ALT, e.g. AltGr+Q gives '@' on a
        // German layout.
        let altgr = KeyModifiers::CONTROL | KeyModifiers::ALT;
        let mut input = Input::new("Name?");
        type_text(&mut input, "git");
        for c in ['@', '\\', '{', '[', '~', '|'] {
            press_with(&mut input, KeyCode::Char(c), altgr);
        }
        assert_eq!(text(&input), "git@\\{[~|");
    }

    #[test]
    fn other_keys_are_ignored() {
        let mut input = Input::new("Name?").text("abc");
        for code in [KeyCode::Up, KeyCode::Down, KeyCode::Tab, KeyCode::PageUp] {
            assert_eq!(press(&mut input, code), Outcome::Continue);
        }
        assert_eq!(text(&input), "abc");
        assert_eq!(position(&input), 3);
    }

    // Visible window. The text gets the area width minus the `> ` prefix and one column for the
    // cursor after the last character, so a 13-column area leaves 10 columns of text.

    #[test]
    fn window_shows_a_short_text_whole() {
        let mut input = Input::new("Name?").text("abcde");
        let mut terminal = draw(&mut input, 13);
        assert_eq!(rows(&terminal)[1], "> abcde");
        terminal.backend_mut().assert_cursor_position((7, 1));
    }

    #[test]
    fn window_ends_at_the_cursor_of_a_long_text() {
        let mut input = Input::new("Name?").text("abcdefghijklmnopqrst");
        let mut terminal = draw(&mut input, 13);
        assert_eq!(rows(&terminal)[1], "> klmnopqrst");
        terminal.backend_mut().assert_cursor_position((12, 1));
    }

    #[test]
    fn window_starts_at_the_beginning_when_the_cursor_fits() {
        let mut input = Input::new("Name?").text("abcdefghijklmnopqrst");
        press(&mut input, KeyCode::Home);
        let mut terminal = draw(&mut input, 13);
        assert_eq!(rows(&terminal)[1], "> abcdefghij");
        terminal.backend_mut().assert_cursor_position((2, 1));
    }

    #[test]
    fn window_shows_the_character_under_the_cursor() {
        let value = "abcdefghijklmnopqrst";
        let mut input = Input::new("Name?").text(value);
        for expected in value.chars().rev() {
            press(&mut input, KeyCode::Left);
            let mut terminal = draw(&mut input, 13);
            let cursor = terminal.get_cursor_position().unwrap();
            let buffer = terminal.backend().buffer();
            assert_eq!(
                buffer[(cursor.x, cursor.y)].symbol(),
                expected.to_string(),
                "cursor at {} shows {:?}",
                position(&input),
                rows(&terminal)[1],
            );
        }
    }

    #[test]
    fn window_counts_wide_characters_as_two_columns() {
        let mut input = Input::new("Name?").text("日");
        let mut terminal = draw(&mut input, 13);
        terminal.backend_mut().assert_cursor_position((4, 1));
    }

    // Input

    #[test]
    fn input_enter_submits_the_text_untrimmed() {
        let mut input = Input::new("Name?");
        type_text(&mut input, "  x ");
        assert_eq!(
            press(&mut input, KeyCode::Enter),
            Outcome::Submit("  x ".to_string())
        );
    }

    #[test]
    fn input_is_required_by_default() {
        let mut input = Input::new("Name?");
        assert_eq!(press(&mut input, KeyCode::Enter), Outcome::Continue);
        assert_eq!(last_row(&draw(&mut input, 40)), REQUIRED);
    }

    #[test]
    fn input_not_required_submits_empty() {
        let mut input = Input::new("Name?").required(false);
        assert_eq!(
            press(&mut input, KeyCode::Enter),
            Outcome::Submit(String::new())
        );
    }

    #[test]
    fn input_enter_on_empty_submits_the_default() {
        let mut input = Input::new("User?").default_input("git");
        assert_eq!(
            press(&mut input, KeyCode::Enter),
            Outcome::Submit("git".to_string())
        );
    }

    #[test]
    fn input_typing_replaces_the_default() {
        let mut input = Input::new("User?").default_input("git");
        type_text(&mut input, "x");
        assert_eq!(text(&input), "x");
        assert_eq!(
            press(&mut input, KeyCode::Enter),
            Outcome::Submit("x".to_string())
        );
    }

    #[test]
    fn input_default_is_not_editable_text() {
        let mut input = Input::new("User?").default_input("git");
        press(&mut input, KeyCode::End);
        press(&mut input, KeyCode::Backspace);
        assert_eq!(text(&input), "");
        assert_eq!(position(&input), 0);
    }

    #[test]
    fn input_error_clears_on_the_next_key() {
        let mut input = Input::new("Name?");
        press(&mut input, KeyCode::Enter);
        assert_eq!(last_row(&draw(&mut input, 40)), REQUIRED);

        press(&mut input, KeyCode::Left);
        assert_eq!(last_row(&draw(&mut input, 40)), INFO);
    }

    #[test]
    fn input_error_clears_when_typing() {
        let mut input = Input::new("Name?");
        press(&mut input, KeyCode::Enter);
        assert_eq!(last_row(&draw(&mut input, 40)), REQUIRED);

        type_text(&mut input, "a");
        assert_eq!(last_row(&draw(&mut input, 40)), INFO);
        assert_eq!(text(&input), "a");
    }

    #[test]
    fn input_error_clears_when_pasting() {
        let mut input = Input::new("Name?");
        press(&mut input, KeyCode::Enter);
        assert_eq!(last_row(&draw(&mut input, 40)), REQUIRED);

        input.paste("a");
        assert_eq!(last_row(&draw(&mut input, 40)), INFO);
    }

    fn reject_bad(text: &str) -> Result<(), String> {
        if text == "bad" {
            Err("bad is not allowed".to_string())
        } else {
            Ok(())
        }
    }

    #[test]
    fn input_validator_rejects() {
        let mut input = Input::new("Name?").validate(reject_bad);
        type_text(&mut input, "bad");
        assert_eq!(press(&mut input, KeyCode::Enter), Outcome::Continue);
        assert_eq!(last_row(&draw(&mut input, 40)), "bad is not allowed");
    }

    #[test]
    fn input_validator_accepts() {
        let mut input = Input::new("Name?").validate(reject_bad);
        type_text(&mut input, "ok");
        assert_eq!(
            press(&mut input, KeyCode::Enter),
            Outcome::Submit("ok".to_string())
        );
    }

    #[test]
    fn input_validator_sees_the_default() {
        let mut input = Input::new("Name?")
            .default_input("bad")
            .validate(reject_bad);
        assert_eq!(press(&mut input, KeyCode::Enter), Outcome::Continue);
        assert_eq!(last_row(&draw(&mut input, 40)), "bad is not allowed");
    }

    #[test]
    fn input_required_is_checked_before_the_validator() {
        let calls = Rc::new(Cell::new(0));
        let counter = Rc::clone(&calls);
        let mut input = Input::new("Name?").validate(move |_| {
            counter.set(counter.get() + 1);
            Ok(())
        });
        assert_eq!(press(&mut input, KeyCode::Enter), Outcome::Continue);
        assert_eq!(last_row(&draw(&mut input, 40)), REQUIRED);
        assert_eq!(calls.get(), 0);
    }

    // Password

    #[test]
    fn password_enter_submits_the_text() {
        let mut password = Password::new("PIN");
        type_text(&mut password, "xyz");
        assert_eq!(
            press(&mut password, KeyCode::Enter),
            Outcome::Submit("xyz".to_string())
        );
    }

    #[test]
    fn password_is_required_by_default() {
        let mut password = Password::new("PIN");
        assert_eq!(press(&mut password, KeyCode::Enter), Outcome::Continue);
        assert_eq!(last_row(&draw(&mut password, 40)), REQUIRED);
    }

    #[test]
    fn password_not_required_submits_empty() {
        let mut password = Password::new("PIN").required(false);
        assert_eq!(
            press(&mut password, KeyCode::Enter),
            Outcome::Submit(String::new())
        );
    }

    #[test]
    fn password_inserts_in_the_middle() {
        let mut password = Password::new("PIN");
        type_text(&mut password, "xz");
        press(&mut password, KeyCode::Left);
        type_text(&mut password, "y");
        assert_eq!(
            press(&mut password, KeyCode::Enter),
            Outcome::Submit("xyz".to_string())
        );
    }

    #[test]
    fn password_paste_is_not_submitted() {
        let mut password = Password::new("PIN");
        password.paste("secret\n");
        assert_eq!(
            press(&mut password, KeyCode::Enter),
            Outcome::Submit("secret".to_string())
        );
    }

    // Height

    #[test]
    fn height_of_a_short_question() {
        assert_eq!(Input::new("Name?").height(80), 1 + 1 + 1);
        assert_eq!(Password::new("PIN").height(80), 1 + 1 + 1);
    }

    #[test]
    fn height_grows_when_the_question_wraps() {
        // "a long" / "question" / "here"
        assert_eq!(Input::new("a long question here").height(10), 3 + 1 + 1);
        assert_eq!(Password::new("a long question here").height(10), 3 + 1 + 1);
    }

    #[test]
    fn height_with_zero_columns_does_not_panic() {
        let input = Input::new("a long question here");
        assert_eq!(input.height(0), input.height(1));
        let password = Password::new("a long question here");
        assert_eq!(password.height(0), password.height(1));
    }

    // Rendering

    #[test]
    fn render_initial_state() {
        let mut input = Input::new("Name?");
        let mut terminal = draw(&mut input, 40);
        assert_eq!(rows(&terminal), ["Name?", ">", INFO]);
        terminal.backend_mut().assert_cursor_position((2, 1));

        let buffer = terminal.backend().buffer();
        assert_eq!(buffer[(0, 0)].fg, theme::TITLE.fg.unwrap());
        assert_eq!(buffer[(0, 2)].fg, theme::INFO.fg.unwrap());
    }

    #[test]
    fn render_shows_the_default_as_a_placeholder() {
        let mut input = Input::new("User?").default_input("git");
        let mut terminal = draw(&mut input, 40);
        assert_eq!(rows(&terminal)[1], "> git");
        terminal.backend_mut().assert_cursor_position((2, 1));

        let buffer = terminal.backend().buffer();
        for x in 2..5 {
            assert_eq!(buffer[(x, 1)].fg, theme::INFO.fg.unwrap());
        }
    }

    #[test]
    fn render_shows_typed_text_unstyled() {
        let mut input = Input::new("Name?");
        type_text(&mut input, "abc");
        let mut terminal = draw(&mut input, 40);
        assert_eq!(rows(&terminal)[1], "> abc");
        terminal.backend_mut().assert_cursor_position((5, 1));

        let buffer = terminal.backend().buffer();
        for x in 0..5 {
            assert_eq!(buffer[(x, 1)].style(), ratatui::buffer::Cell::EMPTY.style());
        }
    }

    #[test]
    fn render_places_the_cursor_in_the_middle() {
        let mut input = Input::new("Name?");
        type_text(&mut input, "abc");
        press(&mut input, KeyCode::Left);
        let mut terminal = draw(&mut input, 40);
        terminal.backend_mut().assert_cursor_position((4, 1));
    }

    #[test]
    fn render_scrolls_a_long_text() {
        let mut input = Input::new("Name?");
        type_text(&mut input, "abcdefghijklmnopqrst");
        let mut terminal = draw(&mut input, 12);
        assert_eq!(rows(&terminal)[1], "> lmnopqrst");
        terminal.backend_mut().assert_cursor_position((11, 1));
    }

    #[test]
    fn render_shows_the_error_instead_of_the_help() {
        let mut input = Input::new("Name?");
        press(&mut input, KeyCode::Enter);
        let terminal = draw(&mut input, 40);
        assert_eq!(last_row(&terminal), REQUIRED);
        assert_eq!(
            terminal.backend().buffer()[(0, 2)].fg,
            theme::ERROR.fg.unwrap()
        );
    }

    #[test]
    fn render_masks_the_password() {
        let mut password = Password::new("PIN");
        type_text(&mut password, "xyz");
        let mut terminal = draw(&mut password, 40);
        let rows = rows(&terminal);
        assert_eq!(rows[1], "> •••");
        assert!(rows.iter().all(|row| !row.contains(['x', 'y', 'z'])));
        terminal.backend_mut().assert_cursor_position((5, 1));
    }

    #[test]
    fn render_password_error() {
        let mut password = Password::new("PIN");
        press(&mut password, KeyCode::Enter);
        let terminal = draw(&mut password, 40);
        assert_eq!(rows(&terminal), ["PIN", ">", REQUIRED]);
    }

    // Summary

    #[test]
    fn summary_of_an_answered_input() {
        let input = Input::new("Name?");
        let summary = input.summary(Some(&"kai".to_string()));
        assert_eq!(summary.to_string(), "✓ Name? kai");
        assert_eq!(summary.spans[0].style, theme::SUCCESS);
        assert_eq!(summary.spans[1].style, ratatui::style::Style::default());
    }

    #[test]
    fn summary_of_a_cancelled_input() {
        assert_eq!(Input::new("Name?").summary(None).to_string(), "✗ Name?");
    }

    #[test]
    fn summary_of_an_answered_password_hides_the_value() {
        let password = Password::new("PIN");
        let summary = password.summary(Some(&"xyz".to_string())).to_string();
        assert_eq!(summary, "✓ PIN");
        assert!(!summary.contains("xyz"));
        assert!(!summary.contains('•'));
    }

    #[test]
    fn summary_of_a_cancelled_password() {
        assert_eq!(Password::new("PIN").summary(None).to_string(), "✗ PIN");
    }

    // End to end

    #[test]
    fn drive_input_returns_the_typed_text() {
        let mut terminal = Terminal::new(TestBackend::new(40, 3)).unwrap();
        let events = [
            key(KeyCode::Char('a')),
            key(KeyCode::Char('b')),
            key(KeyCode::Enter),
        ];
        let answer = drive(&mut terminal, &mut Input::new("Name?"), events);
        assert_eq!(answer.unwrap(), "ab");
    }

    #[test]
    fn drive_input_keeps_asking_after_an_error() {
        let mut terminal = Terminal::new(TestBackend::new(40, 3)).unwrap();
        let events = [
            key(KeyCode::Enter),
            key(KeyCode::Char('x')),
            key(KeyCode::Enter),
        ];
        let answer = drive(&mut terminal, &mut Input::new("Name?"), events);
        assert_eq!(answer.unwrap(), "x");
    }

    #[test]
    fn drive_input_cancels_on_esc() {
        let mut terminal = Terminal::new(TestBackend::new(40, 3)).unwrap();
        let error = drive(&mut terminal, &mut Input::new("Name?"), [key(KeyCode::Esc)]);
        assert_eq!(error.unwrap_err().kind(), io::ErrorKind::Interrupted);
    }

    #[test]
    fn drive_password_returns_the_typed_text() {
        let mut terminal = Terminal::new(TestBackend::new(40, 3)).unwrap();
        let events = [
            key(KeyCode::Char('a')),
            key(KeyCode::Char('b')),
            key(KeyCode::Enter),
        ];
        let answer = drive(&mut terminal, &mut Password::new("PIN"), events);
        assert_eq!(answer.unwrap(), "ab");
    }

    #[test]
    fn drive_password_keeps_asking_after_an_error() {
        let mut terminal = Terminal::new(TestBackend::new(40, 3)).unwrap();
        let events = [
            key(KeyCode::Enter),
            key(KeyCode::Char('x')),
            key(KeyCode::Enter),
        ];
        let answer = drive(&mut terminal, &mut Password::new("PIN"), events);
        assert_eq!(answer.unwrap(), "x");
    }

    #[test]
    fn drive_password_cancels_on_esc() {
        let mut terminal = Terminal::new(TestBackend::new(40, 3)).unwrap();
        let error = drive(
            &mut terminal,
            &mut Password::new("PIN"),
            [key(KeyCode::Esc)],
        );
        assert_eq!(error.unwrap_err().kind(), io::ErrorKind::Interrupted);
    }
}
