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
use crate::kaicore::prompt::multiselect::MultiSelect;
use crate::kaicore::repo as repository;
use ansi_term::Colour::{Blue, Green, Red};
use std::io::ErrorKind;
use std::path::PathBuf;

pub fn run(
    current_config: &config::KaiConfig,
    config_path: &Option<PathBuf>,
) -> std::io::Result<()> {
    if current_config.repositories().is_empty() {
        eprintln!("{}", Red.paint("No repositories found. Nothing to enable."));
        return Err(std::io::Error::other(
            "No repositories found. Nothing to enable.",
        ));
    }
    let mut selector =
        MultiSelect::new("Which repositories do you want to enable:").required(false);
    let mut selected_repositories = Vec::new();
    for repo in current_config.repositories() {
        selector = selector.item(
            repo,
            repo.name.as_ref().map_or("", |name| name.as_str()),
            repository::display_url(&repo.url),
        );
        if repo.enabled {
            selected_repositories.push(repo);
        }
    }
    selector = selector.initial_values(selected_repositories);
    match selector.interact() {
        Ok(selected) => {
            if selected.is_empty() {
                println!(
                    "{}",
                    Blue.paint("No repository selected. All repositories will be disabled.")
                );
            } else {
                println!(
                    "{}",
                    Blue.paint(format!(
                        "repository enabled: {}.",
                        selected
                            .iter()
                            .fold(String::new(), |acc, s| if acc.is_empty() {
                                repository::display_url(&s.url)
                            } else {
                                format!("{acc}, {}", repository::display_url(&s.url))
                            })
                    ))
                );
            }
            let selected_repositories: Vec<String> =
                selected.iter().map(|m| m.url.to_string()).collect();
            let mut updated_repositories = current_config.repositories().to_vec();
            updated_repositories.iter_mut().for_each(|repo| {
                repo.enabled = selected_repositories.contains(&repo.url.to_string());
            });
            let updated_config = config::KaiConfig {
                source_repositories: Some(updated_repositories),
                ..current_config.clone()
            };
            if let Err(error) = updated_config.save(config_path) {
                eprintln!(
                    "{} {}",
                    Red.paint("Failed to save config:"),
                    Red.paint(error.to_string())
                );
                return Err(std::io::Error::other(format!(
                    "Failed to save config: {error}"
                )));
            } else if selected.is_empty() {
                println!("{}", Green.paint("All repositories disabled"));
            } else {
                println!("{}", Green.paint("Repositories enabled"));
            }
        }
        Err(error) if error.kind() == ErrorKind::Interrupted => {
            println!("{}", Red.paint("Aborted."));
            return Err(error);
        }
        Err(error) => {
            eprintln!("{} {error}", Red.paint("Failed to read input:"));
            return Err(std::io::Error::other(format!(
                "Failed to read input: {error}"
            )));
        }
    }
    Ok(())
}
