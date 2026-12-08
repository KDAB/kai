/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/

use std::io::{self, Stdout};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use ratatui::backend::{Backend, CrosstermBackend};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::{Terminal, TerminalOptions, Viewport};

use super::session::{clear_terminal, finish_terminal};
use super::theme;

static ACTIVE_SPINNER: Mutex<Option<Arc<SpinnerData>>> = Mutex::new(None);
const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const TICK: std::time::Duration = std::time::Duration::from_millis(80);

pub(super) struct SpinnerData {
    terminal: Mutex<Option<Terminal<CrosstermBackend<Stdout>>>>,
    paused: AtomicBool,
    running: AtomicBool,
}

impl SpinnerData {
    /// Erase the animation line and park the cursor where the next output must start.
    /// The terminal is taken, so nothing draws over the cleared line afterwards.
    fn clear(&self) {
        if let Some(mut terminal) = self.take_terminal() {
            let _ = clear_terminal(&mut terminal);
            let _ = terminal.show_cursor();
        }
    }

    fn pause(&self) {
        self.paused.store(true, Ordering::SeqCst);
        self.clear();
    }

    fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    fn resume(&self) {
        if !self.running.load(Ordering::SeqCst) {
            return;
        }

        let mut guard = self.lock_terminal();

        if let Ok(new_term) = Terminal::with_options(
            CrosstermBackend::new(io::stdout()),
            TerminalOptions {
                viewport: Viewport::Inline(1),
            },
        ) {
            guard.replace(new_term);
            self.paused.store(false, Ordering::SeqCst);
        }
    }

    fn lock_terminal(&self) -> MutexGuard<'_, Option<Terminal<CrosstermBackend<Stdout>>>> {
        self.terminal.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn take_terminal(&self) -> Option<Terminal<CrosstermBackend<Stdout>>> {
        self.lock_terminal().take()
    }
}

#[derive(Default)]
pub struct Spinner {
    data: Option<Arc<SpinnerData>>,
    handle: Option<JoinHandle<()>>,
}

impl Spinner {
    pub fn start(&mut self, message: impl Into<String>) {
        let message = message.into();

        // destroy any active spinner, we can only have one spinner active
        self.discard();

        // Plain mode: no TTY (piped output) or the terminal could not be opened.
        // The spinner only prints the message and animates nothing, so the
        // surrounding operation (the clone) keeps working instead of aborting.
        if !super::is_interactive() {
            println!("{message}");
            return;
        }

        let options = TerminalOptions {
            viewport: Viewport::Inline(1),
        };
        let terminal = match Terminal::with_options(CrosstermBackend::new(io::stdout()), options) {
            Ok(terminal) => terminal,
            Err(_) => {
                println!("{message}");
                return;
            }
        };

        let shared = Arc::new(SpinnerData {
            terminal: Mutex::new(Some(terminal)),
            paused: AtomicBool::new(false),
            running: AtomicBool::new(true),
        });
        self.data = Some(shared.clone());

        ACTIVE_SPINNER
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .replace(shared.clone());

        self.handle
            .replace(thread::spawn(move || run(shared, message)));
    }

    pub fn stop(&mut self, message: impl Into<String>) {
        let message = format!("✓ {}", message.into());

        self.finish(message.as_str(), theme::SUCCESS);
    }

    pub fn error(&mut self, message: impl Into<String>) {
        let message = format!("✗ {}", message.into());

        self.finish(message.as_str(), theme::ERROR);
    }

    fn finish(&mut self, message: &str, style: Style) {
        let Some(data) = self.stop_thread() else {
            println!("{message}");
            return;
        };

        if let Some(mut term) = data.take_terminal() {
            let line = Line::from(String::from(message)).style(style);
            let _ = finish_terminal(&mut term, Paragraph::new(line));
            let _ = term.show_cursor();
        } else {
            println!("{message}");
        }
    }

    /// Stop the animation and leave no trace: used when there is no final message to show.
    fn discard(&mut self) {
        if let Some(data) = self.stop_thread() {
            data.clear();
        }
    }

    fn stop_thread(&mut self) -> Option<Arc<SpinnerData>> {
        let data = self.data.take()?;

        data.stop();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }

        ACTIVE_SPINNER
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take_if(|current| Arc::ptr_eq(current, &data));

        Some(data)
    }
}

impl Drop for Spinner {
    fn drop(&mut self) {
        self.discard();
    }
}

fn spinner_glyph(frame: usize) -> &'static str {
    FRAMES[frame % FRAMES.len()]
}

fn draw_frame<B: Backend>(
    terminal: &mut Terminal<B>,
    glyph: &str,
    message: &str,
) -> Result<(), B::Error> {
    let line = Line::from(vec![
        Span::styled(glyph, theme::INFO),
        Span::raw(format!(" {message}")),
    ]);

    let result = terminal.draw(move |f| {
        f.render_widget(Paragraph::new(line), f.area());
    });
    result.map(|_| ())
}

fn run(shared: Arc<SpinnerData>, message: String) {
    let mut frame: usize = 0;

    while shared.running.load(Ordering::SeqCst) {
        if !shared.paused.load(Ordering::SeqCst) {
            let glyph = spinner_glyph(frame);
            // Borrow the terminal for the draw: taking it would leave the spinner, and
            // everything that finishes it, without a viewport. The guard is released
            // before the sleep below.
            if let Some(term) = shared.lock_terminal().as_mut() {
                let _ = draw_frame(term, glyph, &message);
            }

            frame += 1;
        }
        std::thread::sleep(TICK);
    }
}

pub struct ResumeGuard {
    guard: Option<Arc<SpinnerData>>,
}

pub fn pause_active() -> ResumeGuard {
    let active = ACTIVE_SPINNER
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();

    if let Some(spinner) = &active {
        spinner.pause();
    }
    ResumeGuard { guard: active }
}

impl Drop for ResumeGuard {
    fn drop(&mut self) {
        if let Some(guard) = self.guard.as_ref() {
            guard.resume();
        }
    }
}

#[cfg(test)]
mod tests {
    //! Tests derived from the requirements in `docs/ratatui-port/fase-6.md`
    //! (section "Testes automatizados"), not from the current implementation.
    //!
    //! Only the pure pieces are covered here. The plan deliberately leaves the
    //! animation thread, the global registry and `pause_active`/`resume_active`
    //! to the manual `prompt_demo` example (concurrent + global + real terminal),
    //! so no test touches `ACTIVE_SPINNER`, `start`, `stop`, `error` or the thread.

    use super::*;

    use ratatui::backend::TestBackend;
    use ratatui::{Terminal, TerminalOptions, Viewport};

    /// A one-line inline viewport over a `TestBackend`, like the real spinner uses.
    fn inline_terminal(width: u16) -> Terminal<TestBackend> {
        Terminal::with_options(
            TestBackend::new(width, 1),
            TerminalOptions {
                viewport: Viewport::Inline(1),
            },
        )
        .unwrap()
    }

    // --- Glifo por índice ---------------------------------------------------
    //
    // Plano: `spinner_glyph(0)` é o primeiro braille; `spinner_glyph(10)` volta
    // a ele; `spinner_glyph(13)` == `spinner_glyph(3)`.

    #[test]
    fn glyph_starts_at_the_first_braille_frame() {
        assert_eq!(spinner_glyph(0), "⠋");
    }

    #[test]
    fn glyph_wraps_every_ten_frames() {
        assert_eq!(spinner_glyph(10), spinner_glyph(0));
        assert_eq!(spinner_glyph(13), spinner_glyph(3));
    }

    // --- Desenho de um frame ------------------------------------------------
    //
    // Plano: com um `TestBackend` inline de 1 linha, desenhar com o glifo e
    // "Installing..." deixa o buffer `⠋ Installing...`.

    #[test]
    fn draw_frame_renders_glyph_then_message() {
        let mut terminal = inline_terminal(20);

        let result = draw_frame(&mut terminal, "⠋", "Installing...");

        // `draw_frame` returns `io::Result<()>`: a successful draw is `Ok`.
        assert!(result.is_ok());
        // Per the plan, only the glyph carries `theme::INFO`; the message is plain.
        let expected = Line::from(vec![
            Span::styled("⠋", theme::INFO),
            Span::raw(" Installing...     "),
        ]);
        terminal.backend().assert_buffer_lines([expected]);
    }

    // --- Mensagem que não cabe ----------------------------------------------
    //
    // Plano: numa largura pequena, a linha é cortada na borda (o ratatui corta
    // na célula, sem quebra) e nada entra em pânico.

    #[test]
    fn draw_frame_clips_a_message_that_does_not_fit() {
        let mut terminal = inline_terminal(8);

        // Reaching the assertion at all proves it did not panic.
        let _ = draw_frame(&mut terminal, "⠋", "Installing...");

        // 8 columns hold "⠋ Instal"; the rest of the message is clipped away.
        // The glyph keeps `theme::INFO`, the rest is plain.
        let expected = Line::from(vec![Span::styled("⠋", theme::INFO), Span::raw(" Instal")]);
        terminal.backend().assert_buffer_lines([expected]);
    }
}
