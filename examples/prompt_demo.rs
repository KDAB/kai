/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/

//! Manual test bench for the ratatui prompts, in a real terminal.
//!
//! Run with `cargo run --example prompt_demo -- [prompt]`. Each prompt prints a line
//! before and after itself, to check that the scrollback stays clean.

use std::io;
use std::process::ExitCode;

use kai::kaicore::prompt::confirm::Confirm;
use kai::kaicore::prompt::select::Select;
use kai::kaicore::prompt::{Outcome, Prompt, run, theme};
use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Position;
use ratatui::text::{Line, Span, Text};

// Placeholder until prompt::text::Input exists.
/// Collects typed characters; Enter submits them.
#[derive(Default)]
struct Echo {
    typed: String,
}

impl Prompt for Echo {
    type Output = String;

    fn height(&self, _: u16) -> u16 {
        3
    }

    fn handle_key(&mut self, key: KeyEvent) -> Outcome<String> {
        match key.code {
            KeyCode::Enter => Outcome::Submit(self.typed.clone()),
            KeyCode::Backspace => {
                self.typed.pop();
                Outcome::Continue
            }
            KeyCode::Char(c) => {
                self.typed.push(c);
                Outcome::Continue
            }
            _ => Outcome::Continue,
        }
    }

    fn render(&mut self, frame: &mut Frame) {
        let area = frame.area();
        let text = Text::from(vec![
            Line::styled("Type something:", theme::TITLE),
            Line::from(format!("> {}", self.typed)),
            Line::styled("enter submit · esc/ctrl-c cancel", theme::INFO),
        ]);
        frame.render_widget(text, area);
        // Show the real cursor at the end of the typed text.
        let column = 2 + self.typed.chars().count() as u16;
        frame.set_cursor_position(Position::new(area.x + column, area.y + 1));
    }

    fn summary(&self, answer: Option<&String>) -> Line<'static> {
        match answer {
            Some(answer) => Line::from(vec![
                Span::styled("✓ Type something: ", theme::SUCCESS),
                Span::raw(answer.clone()),
            ]),
            None => Line::styled("✗ Type something", theme::CANCELLED),
        }
    }
}

fn report<T: std::fmt::Debug>(result: io::Result<T>) -> ExitCode {
    match result {
        Ok(answer) => {
            println!("answer: {answer:?}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            println!("error: {error} ({:?})", error.kind());
            ExitCode::FAILURE
        }
    }
}

fn select_tool() -> Select<&'static str> {
    Select::new("Pick a tool type:")
        .item("claude", "Claude Code", "agents, skills and commands")
        .item("copilot", "GitHub Copilot", "agents only")
        .item("cursor", "Cursor", "rules")
}

/// More items than a small terminal shows, to check scrolling and PageUp/PageDown.
fn select_long() -> Select<usize> {
    let mut select = Select::new("Pick a skill:");
    for index in 1..=40 {
        select = select.item(
            index,
            format!("skill-{index:02}"),
            format!("description of skill {index}"),
        );
    }
    select
}

fn main() -> ExitCode {
    let prompt = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "echo".to_string());
    println!("before the prompt");
    let code = match prompt.as_str() {
        "echo" => report(run(Echo::default())),
        "confirm" => report(run(Confirm::new("Do you want to continue?"))),
        // Wider than most terminals, to check that the question and the summary wrap.
        "confirm-long" => report(run(Confirm::new(format!(
            "{} does not exist. Do you want to create it?",
            "/home/user/projects/some-company/a-rather-long-project-name/with/many/nested/folders/.claude/agents"
        )))),
        "select" => report(run(select_tool())),
        "select-long" => report(run(select_long())),
        other => {
            println!(
                "unknown prompt '{other}'; available: echo, confirm, confirm-long, select, select-long"
            );
            ExitCode::FAILURE
        }
    };
    println!("after the prompt");
    code
}
