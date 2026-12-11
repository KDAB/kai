/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use crate::kaicore::{repo::Repo, utils};
use nu_ansi_term::Color::Red;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct KaiConfig {
    // Last project path.
    pub last_project_path: Option<PathBuf>,
    // Project history paths.
    pub project_history_paths: Option<Vec<PathBuf>>,
    // Source repositories.
    pub source_repositories: Option<Vec<Repo>>,
    // Folder where repositiories are cloned.
    pub repository_folder: Option<PathBuf>,
}

impl KaiConfig {
    pub fn repositories(&self) -> &[Repo] {
        self.source_repositories.as_deref().unwrap_or(&[])
    }

    pub fn load(config_file_path: &Option<PathBuf>) -> Self {
        let Some(config_path) = config_file_path else {
            eprintln!("{}", Red.paint("Unable to determine config file path."));
            return Self::default();
        };

        if !config_path.exists() {
            return Self::default();
        }

        let Ok(contents) = fs::read_to_string(config_path) else {
            eprintln!(
                "{} {}",
                Red.paint("Failed to read config file:"),
                Red.paint(config_path.to_string_lossy())
            );
            return Self::default();
        };
        match toml::from_str(&contents) {
            Ok(config) => config,
            Err(err) => {
                eprintln!(
                    "{} {}: {err}",
                    Red.paint("Failed to parse config file, using defaults:"),
                    Red.paint(config_path.to_string_lossy())
                );
                Self::default()
            }
        }
    }

    pub fn save(&self, config_file_path: &Option<PathBuf>) -> io::Result<()> {
        let Some(config_path) = config_file_path else {
            return Err(io::Error::other("Unable to determine config file path."));
        };

        if let Some(parent) = config_path.parent() {
            utils::create_folder(parent)?;
        }

        let content = toml::to_string_pretty(&self)
            .map_err(|error| io::Error::other(format!("toml serialization error: {error}")))?;

        fs::write(config_path, content)
    }

    pub fn config_file_path() -> Option<PathBuf> {
        if let Some(config_dir) = dirs::config_dir() {
            let mut config_path = config_dir;
            config_path.push("kai");
            config_path.push("config.toml");
            Some(config_path)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use tempfile::{TempDir, tempdir};
    use url::Url;

    use super::KaiConfig;
    use crate::kaicore::repo::{Repo, RepoType};

    fn test_path(root: &TempDir, name: &str) -> PathBuf {
        root.path().join(name)
    }

    #[test]
    fn test_load_default_config() {
        let temp_dir = tempdir().unwrap();
        let config = KaiConfig::load(&Some(test_path(&temp_dir, "config.toml")));
        assert!(config.last_project_path.is_none());
        assert!(config.project_history_paths.is_none());
        assert!(config.source_repositories.is_none());
    }

    #[test]
    fn test_save_and_load_config_repository_none() {
        let temp_dir = tempdir().unwrap();
        let config = KaiConfig {
            last_project_path: Some(test_path(&temp_dir, "bar")),
            project_history_paths: Some(vec![
                test_path(&temp_dir, "bar"),
                test_path(&temp_dir, "baz"),
            ]),
            source_repositories: None,
            repository_folder: None,
        };

        let config_file_path = test_path(&temp_dir, "config.toml");

        config.save(&Some(config_file_path.clone())).unwrap();

        let loaded_config = KaiConfig::load(&Some(config_file_path));
        assert_eq!(config.last_project_path, loaded_config.last_project_path);
        assert_eq!(
            config.project_history_paths,
            loaded_config.project_history_paths
        );
        assert_eq!(
            config.source_repositories,
            loaded_config.source_repositories
        );
    }

    #[test]
    fn test_save_and_load_config_repository() {
        let temp_dir = tempdir().unwrap();
        let repo_path = test_path(&temp_dir, "kdab");
        let config = KaiConfig {
            last_project_path: Some(test_path(&temp_dir, "bar")),
            project_history_paths: Some(vec![
                test_path(&temp_dir, "bar"),
                test_path(&temp_dir, "baz"),
            ]),
            source_repositories: Some(vec![Repo {
                url: Url::from_file_path(&repo_path).unwrap(),
                enabled: false,
                name: "KDAB repo".into(),
                path: repo_path.clone(),
                repo_type: RepoType::GitClone,
            }]),
            repository_folder: Some(test_path(&temp_dir, "kdab2")),
        };

        let config_file_path = test_path(&temp_dir, "config.toml");

        config.save(&Some(config_file_path.clone())).unwrap();

        let loaded_config = KaiConfig::load(&Some(config_file_path));
        assert_eq!(config.last_project_path, loaded_config.last_project_path);
        assert_eq!(
            config.project_history_paths,
            loaded_config.project_history_paths
        );
        assert!(loaded_config.source_repositories.as_ref().is_some());
        assert_eq!(loaded_config.source_repositories.as_ref().unwrap().len(), 1);

        assert_eq!(
            config.source_repositories.unwrap()[0],
            loaded_config.source_repositories.as_ref().unwrap()[0]
        );
        assert_eq!(
            loaded_config.source_repositories.as_ref().unwrap()[0].url,
            Url::from_file_path(repo_path).unwrap()
        );
    }
}
