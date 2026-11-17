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
use std::thread;
use std::time::Duration;

use kai::kaicore::prompt::confirm::Confirm;
use kai::kaicore::prompt::multiselect::{MultiSelect, MultiSelectLayout};
use kai::kaicore::prompt::run;
use kai::kaicore::prompt::select::Select;
use kai::kaicore::prompt::spinner::Spinner;
use kai::kaicore::prompt::text::{Input, Password};
use kai::kaicore::utils::{format_label, term_width};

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

/// Same items as `select`, imitating `utils::select_multi_tool`.
fn multiselect_tools() -> MultiSelect<&'static str> {
    MultiSelect::new("Pick a deployment type:")
        .item("claude", "Claude Code", "agents, skills and commands")
        .item("copilot", "GitHub Copilot", "agents only")
        .item("cursor", "Cursor", "rules")
}

/// Imitates `utils::select_from_list`: more items than a small terminal shows, with labels
/// built by `format_label` and the "All of the above" sentinel at the end.
fn multiselect_long() -> MultiSelect<usize> {
    // Names of different lengths, so `format_label` has to align them.
    let names: Vec<String> = (1..=40)
        .map(|index| {
            let topic = ["git", "review", "documentation", "test"][index % 4];
            format!("{topic}-skill-{index:02}")
        })
        .collect();
    let name_width = names.iter().map(|name| name.len()).max().unwrap_or(0);
    let term_width = term_width();
    let mut select = MultiSelect::new("Select skills to install:");
    for (index, name) in names.iter().enumerate() {
        let description = format!(
            "description of skill {} that is long enough to reach the edge of most terminals",
            index + 1
        );
        select = select.item(
            index + 1,
            format_label(name, name_width, &description, term_width),
            "",
        );
    }
    select.item(0, "All of the above", "")
}

/// Imitates `utils::select_from_list` for skills: items sorted by category and then by
/// name, labels built by `format_label`, one group per category, and the "All of the
/// above" sentinel without a group so that it stays a loose leaf at the end. Enough
/// rows to scroll in a small terminal; fold a group with ← to watch the viewport shrink.
fn multiselect_tree() -> MultiSelect<usize> {
    let skills = [
        (
            "architecture",
            "adr-writer",
            "write an architecture decision record",
        ),
        (
            "architecture",
            "dependency-map",
            "map the module dependencies",
        ),
        (
            "architecture",
            "layering-check",
            "flag calls that skip a layer",
        ),
        (
            "coding-standards",
            "cpp-style",
            "apply the C++ coding conventions",
        ),
        (
            "coding-standards",
            "naming",
            "check identifiers against the guidelines",
        ),
        (
            "coding-standards",
            "qt-style",
            "apply the Qt coding conventions",
        ),
        (
            "git",
            "commit-message",
            "write a commit message for the staged change",
        ),
        (
            "git",
            "rebase-helper",
            "split and reorder commits before review",
        ),
        (
            "gui-automation",
            "squish-test",
            "write a Squish test for a dialog",
        ),
        ("review", "review-cpp", "review C++ changes"),
        (
            "review",
            "review-critical",
            "look only for crashes and data loss",
        ),
        ("review", "review-qml", "review QML changes"),
        ("review", "review-qt", "review Qt usage"),
        (
            "workflow",
            "plan-phase",
            "write the plan for the next phase",
        ),
        (
            "workflow",
            "status-report",
            "summarize the work done this week",
        ),
        ("Uncategorized", "scratch", "a skill without a category"),
    ];
    let name_width = skills
        .iter()
        .map(|(_, name, _)| name.len())
        .max()
        .unwrap_or(0);
    let term_width = term_width();
    let mut select =
        MultiSelect::new("Which skills do you want to deploy:").layout(MultiSelectLayout::Tree);
    for (index, (category, name, description)) in skills.iter().enumerate() {
        select = select.item_with_group(
            index + 1,
            format_label(name, name_width, description, term_width),
            "",
            *category,
        );
    }
    select.item(0, "All of the above", "")
}

/// Imitates `enablerepository.rs`: nothing is required and some items start marked.
fn multiselect_optional() -> MultiSelect<&'static str> {
    MultiSelect::new("Which repositories do you want to enable:")
        .required(false)
        .item("kdab", "kdab", "github.com/KDAB/kai-repository")
        .item("personal", "personal", "github.com/someone/kai-items")
        .item("work", "work", "gitlab.example.com/team/kai-items")
        .item("local", "local", "/home/user/kai-items")
        .initial_values(vec!["kdab", "local"])
}

/// Imitates the name question of `addrepository.rs`, with two names already in use.
fn input_validate() -> Input {
    let existing_names = ["kdab", "personal"];
    Input::new("Define repository name:").validate(move |name: &str| {
        let name = name.trim();
        if name.is_empty() {
            Err("Repository name cannot be empty".to_string())
        } else if existing_names.contains(&name) {
            Err(format!("Repository name '{name}' is already used"))
        } else {
            Ok(())
        }
    })
}

/// Plain animation: start, spin for a bit, succeed. `✓ Installation complete` stays behind.
fn spinner_demo() -> ExitCode {
    let mut spinner = Spinner::default();
    spinner.start("Installing...");
    thread::sleep(Duration::from_secs(2));
    spinner.stop("Installation complete");
    ExitCode::SUCCESS
}

/// Same, ending in failure: `✗ Installation failed` in red.
fn spinner_error_demo() -> ExitCode {
    let mut spinner = Spinner::default();
    spinner.start("Installing...");
    thread::sleep(Duration::from_secs(2));
    spinner.error("Installation failed");
    ExitCode::FAILURE
}

/// A prompt opens while the spinner is active: `run` pauses the spinner (clearing its
/// line), draws the prompt alone, and the guard resumes it on the way out. Imitates the
/// credential questions that `repo.rs` asks from inside the clone.
fn spinner_pause_demo() -> ExitCode {
    let mut spinner = Spinner::default();
    spinner.start("Installing...");
    thread::sleep(Duration::from_secs(1));

    let answer = run(Input::new("Git username:").default_input("git"));

    thread::sleep(Duration::from_secs(1));
    spinner.stop("Installation complete");
    report(answer)
}

fn main() -> ExitCode {
    let prompt = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "input".to_string());
    println!("before the prompt");
    let code = match prompt.as_str() {
        "input" => report(run(Input::new("Define repository URL:"))),
        "input-default" => report(run(Input::new("Git username:").default_input("git"))),
        "input-validate" => report(run(input_validate())),
        // Long enough to wrap in a narrow terminal; paste a long URL to check the scrolling.
        "input-long" => report(run(Input::new(
            "Define repository URL (HTTPS or SSH, for example https://github.com/KDAB/kai-repository.git):",
        ))),
        "password" => report(run(Password::new("Git password or token:"))),
        "password-optional" => report(run(Password::new(
            "SSH key passphrase (leave empty if none):",
        )
        .required(false))),
        "confirm" => report(run(Confirm::new("Do you want to continue?"))),
        // Wider than most terminals, to check that the question and the summary wrap.
        "confirm-long" => report(run(Confirm::new(format!(
            "{} does not exist. Do you want to create it?",
            "/home/user/projects/some-company/a-rather-long-project-name/with/many/nested/folders/.claude/agents"
        )))),
        "select" => report(run(select_tool())),
        "select-long" => report(run(select_long())),
        "multiselect" => report(run(multiselect_tools())),
        "multiselect-long" => report(run(multiselect_long())),
        "multiselect-tree" => report(run(multiselect_tree())),
        "multiselect-optional" => report(run(multiselect_optional())),
        "spinner" => spinner_demo(),
        "spinner-error" => spinner_error_demo(),
        "spinner-pause" => spinner_pause_demo(),
        other => {
            println!(
                "unknown prompt '{other}'; available: input, input-default, input-validate, input-long, password, password-optional, confirm, confirm-long, select, select-long, multiselect, multiselect-long, multiselect-tree, multiselect-optional, spinner, spinner-error, spinner-pause"
            );
            ExitCode::FAILURE
        }
    };
    println!("after the prompt");
    code
}
