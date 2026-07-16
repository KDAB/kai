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
use ansi_term::Colour::{Blue, Green, Red};
use cliclack::{confirm, multiselect};
use std::path::PathBuf;

pub fn run(current_config: &config::KaiConfig, config_path: &Option<PathBuf>) {
    let list_repositories = &current_config.source_repositories;
    if list_repositories.is_none() || list_repositories.as_ref().unwrap().is_empty() {
        println!("{}", Red.paint("No repositories found. Nothing to remove."));
        return;
    }
    let mut selector = multiselect("Which repositories do you want to remove:");
    let should_remove_source = confirm(Blue.paint("Do you want to remove sources?").to_string())
        .interact()
        .unwrap_or(false);

    for repo in list_repositories.as_ref().unwrap() {
        selector = selector.item(
            repo,
            repo.name.as_ref().map_or("", |name| name.as_str()),
            repo.url.as_str(),
        );
        if should_remove_source {
            std::fs::remove_dir_all(&repo.path).unwrap_or_else(|err| {
                println!(
                    "{} {}",
                    Red.paint("Failed to remove repository source directory:"),
                    Red.paint(err.to_string())
                );
            });
        }
    }

    match selector.interact() {
        Ok(selected) => {
            println!(
                "{}",
                Blue.paint(format!(
                    "repository selected: {}.",
                    selected
                        .iter()
                        .fold(String::new(), |acc, s| if acc.is_empty() {
                            s.url.as_str().to_string()
                        } else {
                            format!("{acc}, {}", s.url.as_str())
                        })
                ))
            );

            let selected_repositories: Vec<String> =
                selected.iter().map(|m| m.url.to_string()).collect();
            let mut new_list_repositories = list_repositories.clone().unwrap_or_default();
            new_list_repositories
                .retain(|repository| !selected_repositories.contains(&repository.url.to_string()));

            let updated_config = config::KaiConfig {
                source_repositories: if new_list_repositories.is_empty() {
                    None
                } else {
                    Some(new_list_repositories)
                },
                ..current_config.clone()
            };
            if let Err(error) = updated_config.save(config_path) {
                println!(
                    "{} {}",
                    Red.paint("Failed to save config:"),
                    Red.paint(error.to_string())
                );
            } else {
                println!("{}", Green.paint("Repositories removed"));
            }
        }
        Err(error) => {
            println!("{} {error}", Red.paint("Failed to read input:"));
        }
    }
}
