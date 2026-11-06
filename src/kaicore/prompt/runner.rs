/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/

use ratatui::backend::Backend;
use ratatui::crossterm::event;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::text::Line;
use ratatui::{Frame, Terminal};

use std::io;

use super::session::Session;
use super::spinner;

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome<T> {
    Continue,
    Submit(T),
    Cancel,
}

/// A question asked in an inline viewport.
///
/// Implementations hold only state: `run` and `drive` do all terminal I/O,
/// so a prompt can be tested by feeding it keys and checking what it renders.
pub trait Prompt {
    type Output;

    /// Lines the prompt needs for the available width at `width`; the viewport is limited to the terminal height.
    fn height(&self, width: u16) -> u16;

    /// Esc and Ctrl-C never reach this: they always cancel.
    fn handle_key(&mut self, key: KeyEvent) -> Outcome<Self::Output>;

    /// Text pasted in one piece (bracketed paste). Ignored unless the prompt takes text, so a
    /// paste never answers a question.
    fn paste(&mut self, _text: &str) {}

    fn render(&mut self, frame: &mut Frame);

    /// Line left in the scrollback once the prompt is gone; `answer` is `None` when cancelled.
    fn summary(&self, answer: Option<&Self::Output>) -> Line<'static>;
}

/// Draw `prompt` and feed it `events` until it submits or is cancelled.
pub fn drive<B, P, E>(
    terminal: &mut Terminal<B>,
    prompt: &mut P,
    events: E,
) -> io::Result<P::Output>
where
    B: Backend,
    B::Error: Send + Sync + 'static,
    P: Prompt,
    E: IntoIterator<Item = io::Result<Event>>,
{
    let mut events = events.into_iter();
    loop {
        terminal
            .draw(|frame| prompt.render(frame))
            .map_err(io::Error::other)?;
        let Some(event) = events.next() else {
            return Err(io::ErrorKind::UnexpectedEof.into());
        };
        // Anything but a key press or a paste (resize, focus, key release on Windows) only
        // redraws.
        let key = match event? {
            Event::Key(key) => key,
            Event::Paste(text) => {
                prompt.paste(&text);
                continue;
            }
            _ => continue,
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        if is_cancel_key(&key) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        match prompt.handle_key(key) {
            Outcome::Continue => {}
            Outcome::Submit(answer) => return Ok(answer),
            Outcome::Cancel => return Err(io::ErrorKind::Interrupted.into()),
        }
    }
}

/// Ask `prompt` in an inline viewport. Cancelling (Esc, Ctrl-C) returns `ErrorKind::Interrupted`.
pub fn run<P: Prompt>(mut prompt: P) -> io::Result<P::Output> {
    let _resume: spinner::ResumeGuard = spinner::pause_active();
    let mut session = Session::open(|columns| prompt.height(columns))?;
    let events = std::iter::from_fn(|| Some(event::read()));
    let result = drive(session.terminal(), &mut prompt, events);

    let cancelled = result
        .as_ref()
        .is_err_and(|e| e.kind() == io::ErrorKind::Interrupted);

    if !(result.is_ok() || cancelled) {
        let _ = session.discard();
        return result;
    }

    let finished = session.finish(prompt.summary(result.as_ref().ok()));
    // A drive error or cancel wins over a failed summary; otherwise the summary error is reported.
    let answer = result?;
    finished.map(|()| answer)
}

/// Raw mode turns Ctrl-C into a key event instead of SIGINT, so it is handled here.
fn is_cancel_key(key: &KeyEvent) -> bool {
    key.code == KeyCode::Esc
        || ((key.code == KeyCode::Char('c') || key.code == KeyCode::Char('C'))
            && key.modifiers.contains(KeyModifiers::CONTROL))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::{Terminal, TerminalOptions, Viewport};

    /// Minimal prompt for exercising `drive`: collects typed and pasted characters, Enter
    /// submits them, `!` cancels.
    #[derive(Default)]
    struct ScriptedPrompt {
        typed: String,
    }

    impl Prompt for ScriptedPrompt {
        type Output = String;

        fn height(&self, _: u16) -> u16 {
            1
        }

        fn handle_key(&mut self, key: KeyEvent) -> Outcome<String> {
            match key.code {
                KeyCode::Enter => Outcome::Submit(self.typed.clone()),
                KeyCode::Char('!') => Outcome::Cancel,
                KeyCode::Char(c) => {
                    self.typed.push(c);
                    Outcome::Continue
                }
                _ => Outcome::Continue,
            }
        }

        fn paste(&mut self, text: &str) {
            self.typed.push_str(text);
        }

        fn render(&mut self, frame: &mut Frame) {
            frame.render_widget(Line::from(format!("> {}", self.typed)), frame.area());
        }

        fn summary(&self, answer: Option<&String>) -> Line<'static> {
            Line::from(answer.map_or("cancelled".to_string(), |a| format!("done: {a}")))
        }
    }

    fn inline_terminal() -> Terminal<TestBackend> {
        Terminal::with_options(
            TestBackend::new(12, 4),
            TerminalOptions {
                viewport: Viewport::Inline(1),
            },
        )
        .unwrap()
    }

    fn press(code: KeyCode) -> io::Result<Event> {
        Ok(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
    }

    fn ask(events: Vec<io::Result<Event>>) -> io::Result<String> {
        drive(
            &mut inline_terminal(),
            &mut ScriptedPrompt::default(),
            events,
        )
    }

    #[test]
    fn enter_submits_the_answer() {
        let answer = ask(vec![
            press(KeyCode::Char('a')),
            press(KeyCode::Char('b')),
            press(KeyCode::Enter),
        ]);
        assert_eq!(answer.unwrap(), "ab");
    }

    #[test]
    fn esc_cancels() {
        let error = ask(vec![press(KeyCode::Char('a')), press(KeyCode::Esc)]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    }

    #[test]
    fn ctrl_c_cancels() {
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        let error = ask(vec![Ok(Event::Key(ctrl_c))]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    }

    #[test]
    fn plain_c_is_typed() {
        let answer = ask(vec![press(KeyCode::Char('c')), press(KeyCode::Enter)]);
        assert_eq!(answer.unwrap(), "c");
    }

    #[test]
    fn prompt_can_cancel() {
        let error = ask(vec![press(KeyCode::Char('!'))]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    }

    #[test]
    fn key_releases_are_ignored() {
        let release = KeyEvent::new_with_kind(
            KeyCode::Char('x'),
            KeyModifiers::NONE,
            KeyEventKind::Release,
        );
        let answer = ask(vec![Ok(Event::Key(release)), press(KeyCode::Enter)]);
        assert_eq!(answer.unwrap(), "");
    }

    #[test]
    fn non_key_events_only_redraw() {
        let answer = ask(vec![
            Ok(Event::Resize(12, 4)),
            Ok(Event::FocusGained),
            press(KeyCode::Enter),
        ]);
        assert_eq!(answer.unwrap(), "");
    }

    #[test]
    fn pasted_newlines_do_not_submit() {
        let answer = ask(vec![
            Ok(Event::Paste("ab\ncd".into())),
            press(KeyCode::Char('e')),
            press(KeyCode::Enter),
        ]);
        assert_eq!(answer.unwrap(), "ab\ncde");
    }

    #[test]
    fn running_out_of_events_is_an_error() {
        let error = ask(vec![press(KeyCode::Char('a'))]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn read_errors_are_returned() {
        let error = ask(vec![Err(io::Error::other("boom"))]).unwrap_err();
        assert_eq!(error.to_string(), "boom");
    }

    #[test]
    fn renders_the_prompt_state() {
        let mut terminal = inline_terminal();
        let events = vec![
            press(KeyCode::Char('a')),
            press(KeyCode::Char('b')),
            press(KeyCode::Enter),
        ];

        drive(&mut terminal, &mut ScriptedPrompt::default(), events).unwrap();

        // The last frame is drawn before Enter is read, so it shows the typed text.
        terminal.backend().assert_buffer_lines([
            "> ab        ",
            "            ",
            "            ",
            "            ",
        ]);
    }
}
