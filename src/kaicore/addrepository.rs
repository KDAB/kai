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

use crate::kaicore::prompt::{spinner::Spinner, text::Input};
use crate::kaicore::{config, repo};

use git2::ErrorCode;
use nu_ansi_term::Color::{Green, Red};
use url::Url;

pub fn run(
    current_config: &config::KaiConfig,
    config_path: &Option<PathBuf>,
    url: &str,
    name: &Option<String>,
) -> std::io::Result<()> {
    let mut url = url.trim().to_owned();
    if url.is_empty() {
        let repository_url: String = Input::new("Define repository URL:").interact()?;
        let repository_url = repository_url.trim();
        if repository_url.is_empty() {
            eprintln!(
                "{}",
                Red.paint("No URL provided. Please provide a valid repository URL.")
            );
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "No URL provided",
            ));
        }
        url = repository_url.to_owned();
    }
    println!("{} {url}", Green.paint("Adding repository:"));
    let mut list_repositories = current_config.repositories().to_vec();
    let repo_type = repo::classify_url(&url);
    let mut new_url = Url::parse(&url);
    if repo_type == repo::RepoType::GitClone && new_url.is_err() {
        eprintln!("{} {}", Red.paint("Invalid URL:"), new_url.err().unwrap());
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Invalid URL",
        ));
    } else if repo::RepoType::LocalLink == repo_type && new_url.is_err() {
        match local_path_to_url(&url) {
            Ok(local_url) => new_url = Ok(local_url),
            Err(error) => {
                eprintln!("{} {url}", Red.paint(format!("{error}:")));
                return Err(error);
            }
        }
    }
    let parsed_url = new_url.unwrap();
    let displayed_url = repo::display_url(&parsed_url);
    println!("{} {displayed_url}", Green.paint("Parsed URL:"));

    if list_repositories.iter().any(|repo| repo.url == parsed_url) {
        eprintln!(
            "{} {displayed_url}",
            Red.paint("Repository already exists:")
        );
    } else {
        let existing_names: Vec<String> = list_repositories
            .iter()
            .map(|repo| repo.name.clone())
            .collect();
        let repository_name: String = match name {
            Some(name) => {
                let name = name.trim();
                if name.is_empty() {
                    eprintln!("{}", Red.paint("Repository name cannot be empty."));
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        "Repository name cannot be empty",
                    ));
                }
                if existing_names.iter().any(|existing| existing == name) {
                    eprintln!("{} {name}", Red.paint("Repository name is already used:"));
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        format!("Repository name '{name}' is already used"),
                    ));
                }
                name.to_owned()
            }
            None => Input::new("Define repository name:")
                .validate(move |name: &str| {
                    let name = name.trim();
                    if name.is_empty() {
                        Err("Repository name cannot be empty".to_string())
                    } else if existing_names.iter().any(|existing| existing == name) {
                        Err(format!("Repository name '{name}' is already used"))
                    } else {
                        Ok(())
                    }
                })
                .interact()?,
        };
        let repository_name = repository_name.trim().to_owned();
        let repo_name = repository_name.clone();
        let clone_path = if repo_type.owns_local_source_dir() {
            current_config
                .repository_folder
                .as_ref()
                .map(|folder| folder.join(&repository_name))
                .unwrap_or_else(|| PathBuf::from(&repository_name))
        } else {
            parsed_url
                .to_file_path()
                .unwrap_or_else(|()| PathBuf::from(&url))
        };
        let repo = repo::Repo {
            url: parsed_url.clone(),
            name: repository_name,
            enabled: true,
            path: clone_path,
            repo_type,
        };
        if repo.repo_type.owns_local_source_dir() {
            let mut spinner = Spinner::default();
            spinner.start(format!(
                "Cloning repository from {} to {}",
                repo.url,
                repo.path.display()
            ));
            let result = repo.clone_repository();
            if let Err(error) = result {
                spinner.error(format!(
                    "Installation failed, git2 details: code={:?}, class={:?}",
                    error.code(),
                    error.class()
                ));
                match error.code() {
                    ErrorCode::Auth => {
                        eprintln!(
                            "{}",
                            Red.paint(
                                "Authentication failed. Configure credentials (SSH agent/key or HTTPS token) and retry."
                            )
                        );
                        if error.class() == git2::ErrorClass::Ssh {
                            eprintln!(
                                "{}",
                                Red.paint(
                                    "SSH authentication failed. Make sure your SSH key is loaded in ssh-agent and the remote accepts that key."
                                )
                            );
                        }
                    }
                    ErrorCode::Certificate => {
                        eprintln!(
                            "{}",
                            Red.paint(
                                "TLS certificate validation failed. Check corporate CA/proxy settings for git/libgit2."
                            )
                        );
                    }
                    _ => {}
                }
                return Err(std::io::Error::other("Failed to clone repository"));
            }
            spinner.stop("Installation complete");
        }
        list_repositories.push(repo);
        let updated_config = config::KaiConfig {
            source_repositories: Some(list_repositories),
            ..current_config.clone()
        };
        if let Err(error) = updated_config.save(config_path) {
            eprintln!(
                "{} {}",
                Red.paint("Failed to save config:"),
                Red.paint(error.to_string())
            );
            return Err(error);
        } else {
            println!(
                "{} {parsed_url} ({repo_name})",
                Green.paint("Repository added:"),
            );
        }
    }
    Ok(())
}

/// Converts a local path, absolute or relative (".", "../foo", ...), into a `file://` URL.
/// The path is made absolute first, as `Url::from_file_path` rejects relative paths.
fn local_path_to_url(input: &str) -> std::io::Result<Url> {
    let path = std::fs::canonicalize(input).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Local path does not exist",
        )
    })?;
    Url::from_file_path(&path).map_err(|()| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Failed to convert local path to URL",
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_path_to_url_accepts_current_dir() {
        let expected =
            Url::from_file_path(std::env::current_dir().unwrap().canonicalize().unwrap()).unwrap();
        assert_eq!(local_path_to_url(".").unwrap(), expected);
    }

    #[test]
    fn local_path_to_url_accepts_relative_path() {
        let expected = Url::from_file_path(std::fs::canonicalize("src").unwrap()).unwrap();
        assert_eq!(local_path_to_url("src").unwrap(), expected);
        assert_eq!(local_path_to_url("./src/../src").unwrap(), expected);
    }

    #[test]
    fn local_path_to_url_accepts_absolute_path() {
        let temp = tempfile::tempdir().unwrap();
        let expected = Url::from_file_path(temp.path().canonicalize().unwrap()).unwrap();
        assert_eq!(
            local_path_to_url(temp.path().to_str().unwrap()).unwrap(),
            expected
        );
    }

    #[test]
    fn local_path_to_url_rejects_missing_path() {
        let temp = tempfile::tempdir().unwrap();
        let missing = temp.path().join("does-not-exist");
        let error = local_path_to_url(missing.to_str().unwrap()).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    }
}
