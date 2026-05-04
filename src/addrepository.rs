/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use std::path::PathBuf;

use crate::{config, repo};
use ansi_term::Colour::{Green, Red};
use cliclack::input;
use cliclack::spinner;
use url::Url;

pub fn run(current_config: &config::KaiConfig, config_path: &Option<PathBuf>, url: &String) {
    println!("{} {}", Green.paint("Adding repository:"), url);
    let mut list_repositories = if let Some(repositories) = &current_config.source_repositories {
        repositories.clone()
    } else {
        Vec::<repo::Repo>::new()
    };
    let url = Url::parse(url);
    if url.is_err() {
        println!("{} {}", Red.paint("Invalid URL:"), url.err().unwrap());
        return;
    }
    let parsed_url = url.unwrap();
    println!("{} {}", Green.paint("Parsed URL:"), parsed_url);

    if list_repositories.iter().any(|repo| repo.url == parsed_url) {
        println!("{} {}", Red.paint("Repository already exists:"), parsed_url);
    } else {
        let repository_name: String = input("Define repository name:")
            .interact()
            .expect("Failed to read input");
        let repo_name = repository_name.clone();
        let clone_path = current_config
            .repositories_folder
            .as_ref()
            .map(|folder| folder.join(&repository_name))
            .unwrap_or_else(|| PathBuf::from(&repository_name));
        let repo = repo::Repo {
            url: parsed_url.clone(),
            name: Some(repository_name),
            enabled: true,
            path: clone_path,
        };

        let spinner = spinner();
        spinner.start("Installing...");
        if let Err(error) = repo.clone_repository() {
            spinner.stop("Installation failed");
            println!(
                "{} {}",
                Red.paint("Failed to clone repository:"),
                Red.paint(error.to_string())
            );
            return;
        }
        spinner.stop("Installation complete");
        list_repositories.push(repo);
        let updated_config = config::KaiConfig {
            source_repositories: Some(list_repositories),
            ..current_config.clone()
        };
        if let Err(error) = updated_config.save(config_path) {
            println!(
                "{} {}",
                Red.paint("Failed to save config:"),
                Red.paint(error.to_string())
            );
        } else {
            println!(
                "{} {} ({})",
                Green.paint("Repository added:"),
                parsed_url,
                repo_name
            );
        }
    }
}
