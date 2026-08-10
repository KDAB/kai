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
use ansi_term::Colour::{Blue, Green, Red};
use cliclack::multiselect;
use std::path::PathBuf;

pub fn run(current_config: &config::KaiConfig, config_path: &Option<PathBuf>) {
    let list_repositories = &current_config.source_repositories;
    if list_repositories.is_none() || list_repositories.as_ref().unwrap().is_empty() {
        println!("{}", Red.paint("No repositories found. Nothing to enable."));
        return;
    }
    let mut selector = multiselect("Which repositories do you want to enable:").required(false);
    let mut selected_repositories = Vec::new();
    for repo in list_repositories.as_ref().unwrap() {
        selector = selector.item(repo, repo.url.as_str(), "");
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
                                s.url.as_str().to_string()
                            } else {
                                format!("{acc}, {}", s.url.as_str())
                            })
                    ))
                );
            }
            let selected_repositories: Vec<String> =
                selected.iter().map(|m| m.url.to_string()).collect();
            let mut updated_repositories = list_repositories.clone().unwrap_or_default();
            updated_repositories.iter_mut().for_each(|repo| {
                repo.enabled = selected_repositories.contains(&repo.url.to_string());
            });
            let updated_config = config::KaiConfig {
                source_repositories: Some(updated_repositories),
                ..current_config.clone()
            };
            if let Err(error) = updated_config.save(config_path) {
                println!(
                    "{} {}",
                    Red.paint("Failed to save config:"),
                    Red.paint(error.to_string())
                );
            } else if selected.is_empty() {
                println!("{}", Green.paint("All repositories disabled"));
            } else {
                println!("{}", Green.paint("Repositories enabled"));
            }
        }
        Err(error) => {
            println!("{} {error}", Red.paint("Failed to read input:"));
        }
    }
}
