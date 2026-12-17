// SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
//
// SPDX-License-Identifier: MIT

use crate::kaicore::{addrepository, config, prompt::select::Select, repo};
use anyhow::Context;
use nu_ansi_term::Color::Red;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::{fs, path::Path};
use url::Url;

/// Catalog list embedded in the binary at compile time.
const BUILTIN_CATALOGS_JSON: &str = include_str!("../../data/catalogs.json");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CatalogInfo {
    pub name: String,
    pub url: Url,
}

/// List of catalogs, stored as a JSON array:
/// `[{ "name": "...", "url": "https://..." }, ...]`
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct Catalog {
    pub infos: Vec<CatalogInfo>,
}

impl Catalog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Catalog list shipped with kai (see `data/catalogs.json`).
    pub fn builtin() -> anyhow::Result<Self> {
        Self::from_json(BUILTIN_CATALOGS_JSON).context("Invalid builtin catalog list")
    }

    pub fn from_json(json: &str) -> anyhow::Result<Self> {
        serde_json::from_str(json).context("Failed to parse catalog JSON")
    }

    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let contents = fs::read_to_string(path)
            .with_context(|| format!("Failed to read catalog file: {}", path.display()))?;
        Self::from_json(&contents)
            .with_context(|| format!("Invalid catalog file: {}", path.display()))
    }
}

pub fn run(
    current_config: &config::KaiConfig,
    config_path: &Option<PathBuf>,
    custom_path: &Option<String>,
) -> std::io::Result<()> {
    let catalog = match custom_path {
        Some(path) => Catalog::load(Path::new(path)),
        None => Catalog::builtin(),
    };
    let catalog = match catalog {
        Ok(catalog) => catalog,
        Err(error) => {
            eprintln!("{}", Red.paint(format!("{error:#}")));
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                error.to_string(),
            ));
        }
    };
    if catalog.infos.is_empty() {
        eprintln!("{}", Red.paint("Catalog is empty."));
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Catalog is empty",
        ));
    }

    let mut selector = Select::new("Which catalog do you want to add:");
    for (index, info) in catalog.infos.iter().enumerate() {
        selector = selector.item(index, &info.name, repo::display_url(&info.url));
    }
    let index = match selector.interact() {
        Ok(index) => index,
        Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {
            println!("{}", Red.paint("Aborted."));
            return Err(error);
        }
        Err(error) => {
            eprintln!("{} {error}", Red.paint("Failed to read input:"));
            return Err(error);
        }
    };
    let info = &catalog.infos[index];
    addrepository::run(
        current_config,
        config_path,
        info.url.as_str(),
        &Some(info.name.clone()),
    )
}

#[cfg(test)]
mod tests {
    use crate::kaicore::catalog::Catalog;
    use std::io::Write;

    #[test]
    fn test_default_catalog_value() {
        let command = Catalog::new();
        assert!(command.infos.is_empty());
    }

    #[test]
    fn test_builtin_catalog_is_valid() {
        let catalog = Catalog::builtin().unwrap();
        assert!(!catalog.infos.is_empty());
    }

    #[test]
    fn test_catalog_from_json() {
        let catalog = Catalog::from_json(
            r#"[
                { "name": "kdab", "url": "https://github.com/KDAB/kai-repository" },
                { "name": "other", "url": "https://example.com/catalog.git" }
            ]"#,
        )
        .unwrap();
        assert_eq!(catalog.infos.len(), 2);
        assert_eq!(catalog.infos[0].name, "kdab");
        assert_eq!(
            catalog.infos[1].url.as_str(),
            "https://example.com/catalog.git"
        );
    }

    #[test]
    fn test_catalog_from_json_empty() {
        let catalog = Catalog::from_json("[]").unwrap();
        assert!(catalog.infos.is_empty());
    }

    #[test]
    fn test_catalog_from_json_invalid() {
        assert!(Catalog::from_json("{").is_err());
        assert!(Catalog::from_json(r#"[{ "name": "x", "url": "not a url" }]"#).is_err());
        assert!(Catalog::from_json(r#"[{ "name": "x" }]"#).is_err());
    }

    #[test]
    fn test_catalog_load() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        write!(
            file,
            r#"[{{ "name": "kdab", "url": "https://kdab.com/" }}]"#
        )
        .unwrap();
        let catalog = Catalog::load(file.path()).unwrap();
        assert_eq!(catalog.infos.len(), 1);
        assert_eq!(catalog.infos[0].name, "kdab");
    }

    #[test]
    fn test_catalog_load_missing_file() {
        assert!(Catalog::load(std::path::Path::new("/nonexistent/catalog.json")).is_err());
    }
}
