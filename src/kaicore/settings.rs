/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
use crate::kaicore::config;
use crate::kaicore::repo;
use ansi_term::Colour::{Blue, Green, Purple};
use std::process::ExitCode;

pub fn run(current_config: &config::KaiConfig) -> ExitCode {
    println!("{}", Green.paint("Current settings:"));
    println!(
        "{} {}",
        Blue.paint("Last project path:"),
        Purple.italic().paint(
            current_config
                .last_project_path
                .as_ref()
                .map(|p| p.to_string_lossy())
                .unwrap_or_else(|| std::borrow::Cow::Borrowed("None"))
        )
    );
    println!(
        "{}\n {}",
        Blue.paint("Project history paths:"),
        Purple.italic().paint(
            current_config
                .project_history_paths
                .as_ref()
                .map(|path| path.iter().fold(String::new(), |acc, r| {
                    let entry = format!(" - {}", r.to_string_lossy());
                    if acc.is_empty() {
                        entry
                    } else {
                        format!("{acc}\n {entry}")
                    }
                }))
                .unwrap_or_else(|| "None".to_string())
        )
    );
    println!(
        "{}\n {}",
        Blue.paint("Source repositories:"),
        Purple.italic().paint(
            current_config
                .source_repositories
                .as_ref()
                .map(|repos| if repos.is_empty() {
                    "None".to_string()
                } else {
                    repos.iter().fold(String::new(), |acc, r| {
                        let entry = format!(
                            " - {} ({})",
                            repo::display_url(&r.url),
                            r.name.as_deref().unwrap_or("Unnamed")
                        );
                        if acc.is_empty() {
                            entry
                        } else {
                            format!("{acc}\n {entry}")
                        }
                    })
                })
                .unwrap_or_else(|| "None".to_string())
        )
    );
    println!(
        "{} {}",
        Blue.paint("Repositories folders:"),
        Purple.italic().paint(
            current_config
                .repository_folder
                .as_ref()
                .map(|p| p.to_string_lossy())
                .unwrap_or_else(|| std::borrow::Cow::Borrowed("None"))
        )
    );
    ExitCode::SUCCESS
}
