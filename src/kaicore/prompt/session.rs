/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/

use std::io::{self, IsTerminal, Stdout};

use ratatui::backend::{Backend, CrosstermBackend};
use ratatui::crossterm::event::{DisableBracketedPaste, EnableBracketedPaste};
use ratatui::crossterm::{execute, terminal};
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Widget, Wrap};
use ratatui::{Terminal, TerminalOptions, Viewport};

/// Whether a question can be asked here.
///
/// The viewport is drawn on stdout, so stdout has to be a terminal; stdin may be redirected,
/// since crossterm reads the keys from the controlling terminal rather than from stdin.
/// Callers use this before starting an interactive flow, so the user gets their own message
/// about the unattended alternative instead of an error from `Session::open`.
pub fn is_interactive() -> bool {
    io::stdout().is_terminal()
}

/// Raw mode, bracketed paste and an inline viewport, restored when dropped.
pub(super) struct Session {
    terminal: Terminal<CrosstermBackend<Stdout>>,
}

impl Session {
    pub(super) fn open<F>(wanted_height: F) -> io::Result<Self>
    where
        F: Fn(u16) -> u16,
    {
        if !is_interactive() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "an interactive terminal is required to answer this question",
            ));
        }
        // Read the size before raw mode, so a failure here leaves the terminal untouched.
        let (columns, rows) = terminal::size()?;
        terminal::enable_raw_mode()?;
        // Pasted text then arrives as one `Event::Paste`, so a pasted newline does not press
        // Enter. Best effort: the legacy Windows console does not support it.
        let _ = execute!(io::stdout(), EnableBracketedPaste);
        let options = TerminalOptions {
            viewport: Viewport::Inline(viewport_height(wanted_height(columns), rows)),
        };
        match Terminal::with_options(CrosstermBackend::new(io::stdout()), options) {
            Ok(terminal) => Ok(Self { terminal }),
            Err(error) => {
                // No Session yet, so Drop will not run: undo the terminal modes here.
                let _ = execute!(io::stdout(), DisableBracketedPaste);
                let _ = terminal::disable_raw_mode();
                Err(error)
            }
        }
    }

    pub(super) fn terminal(&mut self) -> &mut Terminal<CrosstermBackend<Stdout>> {
        &mut self.terminal
    }

    /// Leave `summary` in the scrollback and an empty line where the viewport was.
    pub(super) fn finish(mut self, summary: Line<'static>) -> io::Result<()> {
        let p = Paragraph::new(summary).wrap(Wrap { trim: false });
        finish_terminal(&mut self.terminal, p)
    }

    /// Give up on the prompt: clear the viewport and leave nothing in the scrollback.
    pub(super) fn discard(mut self) -> io::Result<()> {
        clear_terminal(&mut self.terminal)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // ratatui's Terminal has no Drop of its own: restore everything here.
        let _ = execute!(io::stdout(), DisableBracketedPaste);
        let _ = terminal::disable_raw_mode();
        let _ = self.terminal.show_cursor();
    }
}

/// Height of the inline viewport: what the prompt wants, at least one line, and one line
/// short of the terminal so the line above the prompt stays visible.
///
/// Only applied when the session opens: on a resize ratatui keeps this height, limited to the
/// new terminal size, so a shrunk window can cover the line above the prompt.
pub(super) fn viewport_height(wanted: u16, terminal_rows: u16) -> u16 {
    wanted.clamp(1, terminal_rows.saturating_sub(1).max(1))
}

/// Write `summary` above the viewport, clear the viewport and park the cursor at its
/// top-left corner, where the next `println!` must start.
pub(super) fn finish_terminal<B: Backend>(
    terminal: &mut Terminal<B>,
    summary: Paragraph<'static>,
) -> Result<(), B::Error> {
    terminal.autoresize()?;

    let width = terminal.get_frame().area().width.max(1);
    let lines = u16::try_from(summary.line_count(width).max(1)).unwrap_or(u16::MAX);

    terminal.insert_before(lines, |buffer| {
        let area = buffer.area;
        summary.render(area, buffer);
    })?;

    clear_terminal(terminal)
}

/// Clear the viewport and park the cursor at its top-left corner, where the next `println!`
/// must start.
pub(super) fn clear_terminal<B: Backend>(terminal: &mut Terminal<B>) -> Result<(), B::Error> {
    // clear() puts the cursor back where it was, so move it explicitly afterwards.
    terminal.clear()?;
    let area = terminal.get_frame().area();
    terminal.set_cursor_position(area.as_position())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::widgets::Paragraph;

    #[test]
    fn viewport_height_keeps_what_fits() {
        assert_eq!(viewport_height(5, 24), 5);
    }

    #[test]
    fn viewport_height_leaves_one_terminal_line() {
        assert_eq!(viewport_height(50, 24), 23);
    }

    #[test]
    fn viewport_height_is_at_least_one() {
        assert_eq!(viewport_height(0, 24), 1);
        assert_eq!(viewport_height(5, 1), 1);
        assert_eq!(viewport_height(5, 0), 1);
    }

    #[test]
    fn clear_empties_the_viewport_and_writes_no_summary() {
        let mut terminal = Terminal::with_options(
            TestBackend::new(12, 4),
            TerminalOptions {
                viewport: Viewport::Inline(2),
            },
        )
        .unwrap();
        terminal
            .draw(|frame| frame.render_widget(Paragraph::new("XXXX\nXXXX"), frame.area()))
            .unwrap();

        clear_terminal(&mut terminal).unwrap();

        // Nothing is pushed into the scrollback: the prompt failed, so it has nothing to say.
        terminal.backend().assert_buffer_lines([
            "            ",
            "            ",
            "            ",
            "            ",
        ]);
    }

    #[test]
    fn finish_leaves_summary_and_clears_viewport() {
        let mut terminal = Terminal::with_options(
            TestBackend::new(12, 4),
            TerminalOptions {
                viewport: Viewport::Inline(2),
            },
        )
        .unwrap();
        terminal
            .draw(|frame| frame.render_widget(Paragraph::new("XXXX\nXXXX"), frame.area()))
            .unwrap();

        finish_terminal(&mut terminal, Paragraph::new("done")).unwrap();

        terminal.backend().assert_buffer_lines([
            "done        ",
            "            ",
            "            ",
            "            ",
        ]);
        terminal.backend_mut().assert_cursor_position((0, 1));
    }
}
