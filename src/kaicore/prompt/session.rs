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
use ratatui::crossterm::terminal;
use ratatui::text::Line;
use ratatui::widgets::Widget;
use ratatui::{Terminal, TerminalOptions, Viewport};

/// Raw mode plus an inline viewport, restored when dropped.
pub(super) struct Session {
    terminal: Terminal<CrosstermBackend<Stdout>>,
}

impl Session {
    pub(super) fn open(wanted_height: u16) -> io::Result<Self> {
        if !io::stdout().is_terminal() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "an interactive terminal is required to answer this question",
            ));
        }
        // Read the size before raw mode, so a failure here leaves the terminal untouched.
        let (_, rows) = terminal::size()?;
        terminal::enable_raw_mode()?;
        let options = TerminalOptions {
            viewport: Viewport::Inline(viewport_height(wanted_height, rows)),
        };
        match Terminal::with_options(CrosstermBackend::new(io::stdout()), options) {
            Ok(terminal) => Ok(Self { terminal }),
            Err(error) => {
                // No Session yet, so Drop will not run: undo raw mode here.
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
        finish_terminal(&mut self.terminal, summary)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // ratatui's Terminal has no Drop of its own: restore everything here.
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
    summary: Line<'static>,
) -> Result<(), B::Error> {
    terminal.insert_before(1, |buffer| {
        let area = buffer.area;
        summary.render(area, buffer);
    })?;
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

        finish_terminal(&mut terminal, Line::from("done")).unwrap();

        terminal.backend().assert_buffer_lines([
            "done        ",
            "            ",
            "            ",
            "            ",
        ]);
        terminal.backend_mut().assert_cursor_position((0, 1));
    }
}
