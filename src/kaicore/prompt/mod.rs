// SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
//
// SPDX-License-Identifier: MIT

//! Interactive prompts drawn with ratatui in an inline viewport.

mod list;
mod rows;
mod session;

pub mod confirm;
pub mod multiselect;
pub mod runner;
pub mod select;
pub mod spinner;
pub mod text;
pub mod theme;

pub use runner::{Outcome, Prompt, drive, run};
pub use session::is_interactive;

use nu_ansi_term::Color::Red;
use std::io;

/// What to tell the user when a prompt returned `error`: "Aborted." if they cancelled it.
fn error_message(error: &io::Error) -> String {
    if error.kind() == io::ErrorKind::Interrupted {
        "Aborted.".to_string()
    } else {
        format!("Failed to read input: {error}")
    }
}

/// Tells the user on stderr that a prompt failed, or "Aborted." if they cancelled it.
pub fn report_error(error: &io::Error) {
    eprintln!("{}", Red.paint(error_message(error)));
}

#[cfg(test)]
mod tests {
    use super::error_message;
    use std::io;

    #[test]
    fn cancelled_prompt_is_reported_as_aborted() {
        // GIVEN
        let error = io::Error::from(io::ErrorKind::Interrupted);
        // WHEN
        let message = error_message(&error);
        // THEN
        assert_eq!(message, "Aborted.");
    }

    #[test]
    fn other_prompt_errors_are_reported_with_their_text() {
        // GIVEN
        let error = io::Error::other("no terminal");
        // WHEN
        let message = error_message(&error);
        // THEN
        assert_eq!(message, "Failed to read input: no terminal");
    }
}
