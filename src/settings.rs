/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
use crate::config;
use ansi_term::Colour::{Blue, Green, Purple};

pub fn run(source_path: &std::path::Path, current_config: &config::KaiConfig) {
    println!("{}", Green.paint("Current settings:"));
    println!(
        "{} {}",
        Blue.paint("KAI_SOURCE_PATH:"),
        Purple
            .italic()
            .paint(format!("{}", source_path.display()))
    );
    println!(
        "{} {}",
        Blue.paint("Last project path:"),
        Purple.italic().paint(
            current_config
                .last_project_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "None".to_string())
                .to_string()
        )
    );
    println!(
        "{}\n {}",
        Blue.paint("Source repositories:"),
        Purple.italic().paint(
            current_config
                .source_repositories
                .as_ref()
                .map(|repos| repos.iter().fold(String::new(), |acc, r| {
                    let entry =
                        format!(" - {} ({})", r.url, r.name.as_deref().unwrap_or("Unnamed"));
                    if acc.is_empty() {
                        entry
                    } else {
                        format!("{}\n {}", acc, entry)
                    }
                }))
                .unwrap_or_else(|| "None".to_string())
                .to_string()
        )
    );
    println!(
        "{} {}",
        Blue.paint("Repositories folders:"),
        Purple.italic().paint(
            current_config
                .repositories_folder
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "None".to_string())
        )
    );
}
