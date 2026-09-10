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
use crate::kaicore::repo as repository;
use crate::kaicore::repo::Repo;
use ansi_term::Colour::{Blue, Green, Red};
use cliclack::{confirm, multiselect};
use std::io::ErrorKind;
use std::path::PathBuf;
use std::process::ExitCode;

fn remove_source_dir_if_kai_owns_it(repo: &Repo, should_remove_source: bool) {
    if should_remove_source && repo.repo_type.owns_local_source_dir() {
        std::fs::remove_dir_all(&repo.path).unwrap_or_else(|err| {
            println!(
                "{} {}",
                Red.paint("Failed to remove repository source directory:"),
                Red.paint(err.to_string())
            );
        });
    }
}

pub fn run(current_config: &config::KaiConfig, config_path: &Option<PathBuf>) -> ExitCode {
    if current_config.repositories().is_empty() {
        println!("{}", Red.paint("No repositories found. Nothing to remove."));
        return ExitCode::from(1);
    }
    let mut selector = multiselect("Which repositories do you want to remove:");

    let should_remove_source =
        match confirm(Blue.paint("Do you want to remove sources?")).interact() {
            Ok(value) => value,
            Err(err) if err.kind() == ErrorKind::Interrupted => {
                cliclack::outro_cancel(Red.paint("Aborted.")).unwrap_or_default();
                return ExitCode::from(1);
            }
            Err(err) => {
                println!(
                    "{} {}",
                    Red.paint("Prompt failed:"),
                    Red.paint(err.to_string())
                );
                return ExitCode::from(1);
            }
        };

    for repo in current_config.repositories() {
        selector = selector.item(
            repo,
            repo.name.as_ref().map_or("", |name| name.as_str()),
            repository::display_url(&repo.url),
        );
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
                            repository::display_url(&s.url)
                        } else {
                            format!("{acc}, {}", repository::display_url(&s.url))
                        })
                ))
            );

            for repo in &selected {
                remove_source_dir_if_kai_owns_it(repo, should_remove_source);
            }

            let selected_repositories: Vec<String> =
                selected.iter().map(|m| m.url.to_string()).collect();
            let mut new_list_repositories = current_config.repositories().to_vec();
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
            return ExitCode::from(1);
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kaicore::repo::RepoType;

    fn repo_at(path: &std::path::Path, repo_type: RepoType) -> Repo {
        Repo {
            path: path.to_path_buf(),
            url: url::Url::from_file_path(path).unwrap(),
            name: None,
            enabled: true,
            repo_type,
        }
    }

    #[test]
    fn local_repo_source_is_never_deleted() {
        let temp = tempfile::tempdir().unwrap();
        let local_path = temp.path().join("local");
        std::fs::create_dir_all(&local_path).unwrap();
        let local = repo_at(&local_path, RepoType::LocalLink);

        remove_source_dir_if_kai_owns_it(&local, true);

        assert!(
            local_path.exists(),
            "a Local repo's own directory must never be deleted"
        );
    }

    #[test]
    fn external_repo_clone_is_deleted_when_confirmed() {
        let temp = tempfile::tempdir().unwrap();
        let external_path = temp.path().join("external");
        std::fs::create_dir_all(&external_path).unwrap();
        let external = repo_at(&external_path, RepoType::GitClone);

        remove_source_dir_if_kai_owns_it(&external, true);

        assert!(!external_path.exists());
    }

    #[test]
    fn nothing_is_deleted_when_source_removal_not_confirmed() {
        let temp = tempfile::tempdir().unwrap();
        let external_path = temp.path().join("external");
        std::fs::create_dir_all(&external_path).unwrap();
        let external = repo_at(&external_path, RepoType::GitClone);

        remove_source_dir_if_kai_owns_it(&external, false);

        assert!(external_path.exists());
    }
}
