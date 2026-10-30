/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/

use super::{Outcome, Prompt, run, theme};

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use std::io;

pub struct Confirm {
    question: String,
    accept: bool,
}

impl Confirm {
    pub fn new(question: impl Into<String>) -> Self {
        Confirm {
            question: question.into(),
            accept: false,
        }
    }

    pub fn interact(self) -> io::Result<bool> {
        run(self)
    }

    fn title(&self) -> Paragraph<'_> {
        Paragraph::new(Line::styled(self.question.as_str(), theme::TITLE))
            .wrap(Wrap { trim: false })
    }
}

impl Prompt for Confirm {
    type Output = bool;

    fn height(&self, columns: u16) -> u16 {
        let lines = self.title().line_count(columns.max(1)).max(1);
        u16::try_from(lines).unwrap_or(u16::MAX).saturating_add(2)
    }

    fn handle_key(&mut self, key: KeyEvent) -> Outcome<Self::Output> {
        match key.code {
            KeyCode::Enter => Outcome::Submit(self.accept),
            KeyCode::Char('n') | KeyCode::Char('N') => {
                self.accept = false;
                Outcome::Submit(self.accept)
            }
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                self.accept = true;
                Outcome::Submit(self.accept)
            }
            KeyCode::Left | KeyCode::Right | KeyCode::Down | KeyCode::Up => {
                self.accept = !self.accept;
                Outcome::Continue
            }
            _ => Outcome::Continue,
        }
    }

    fn render(&mut self, frame: &mut Frame) {
        let [title, options, help] = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(frame.area());

        let option = |label: &'static str, selected: bool| {
            if selected {
                Span::styled(format!("● {label}"), theme::SELECTION)
            } else {
                Span::raw(format!("○ {label}"))
            }
        };

        frame.render_widget(self.title(), title);
        frame.render_widget(
            Line::from(vec![
                Span::raw(" "),
                option("Yes", self.accept),
                Span::raw(" / "),
                option("No", !self.accept),
            ]),
            options,
        );
        frame.render_widget(
            Line::styled("y/n · ←/→ change · enter confirm · esc cancel", theme::INFO),
            help,
        );
    }

    fn summary(&self, answer: Option<&Self::Output>) -> Line<'static> {
        match answer {
            Some(opt) => Line::from(vec![
                Span::styled(format!("✓ {}: ", self.question), theme::SUCCESS),
                Span::raw(if *opt { "Yes" } else { "No" }),
            ]),
            None => Line::styled(format!("✗ {}", self.question), theme::CANCELLED),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    #[test]
    fn pressing_enter_continue() {
        let mut confirm = Confirm::new("title");
        let awnser = confirm.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(awnser, Outcome::Submit(false));
    }

    #[test]
    fn pressing_toggle_and_enter_continue() {
        let mut confirm = Confirm::new("title");
        let awnser = confirm.handle_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
        assert_eq!(awnser, Outcome::Continue);

        let awnser = confirm.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(awnser, Outcome::Submit(true));
    }

    #[test]
    fn pressing_n_return_false() {
        let mut confirm = Confirm::new("title");
        let awnser = confirm.handle_key(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE));
        assert_eq!(awnser, Outcome::Submit(false));
    }

    #[test]
    fn pressing_y_return_true() {
        let mut confirm = Confirm::new("title");
        let awnser = confirm.handle_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE));
        assert_eq!(awnser, Outcome::Submit(true));
    }

    #[test]
    fn pressing_toggle_keys() {
        let mut confirm = Confirm::new("title");
        assert!(!confirm.accept);

        for key in [KeyCode::Left, KeyCode::Right, KeyCode::Up, KeyCode::Down] {
            let before = confirm.accept;
            let awnser = confirm.handle_key(KeyEvent::new(key, KeyModifiers::NONE));
            assert_eq!(awnser, Outcome::Continue);
            assert_ne!(confirm.accept, before);
        }
    }

    #[test]
    fn heigh_with_small_question() {
        let confirm = Confirm::new("Continue?");
        assert_eq!(confirm.height(40), 3);
    }

    #[test]
    fn heigh_with_large_question() {
        let confirm = Confirm::new("This is a large question, that will need two lines?");
        assert_eq!(confirm.height(10), 8);
    }
}
