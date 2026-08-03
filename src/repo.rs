/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
use ansi_term::Colour::Green;
use git2::Repository;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use url::Url;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum RepoType {
    External,
    Local,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Repo {
    pub path: PathBuf,
    pub url: Url,
    pub name: Option<String>,
    pub enabled: bool,
    pub repo_type: RepoType,
}

impl Repo {
    pub fn clone_repository(&self) -> std::io::Result<()> {
        println!(
            "{} {} to {}",
            Green.paint("Cloning repository from"),
            self.url,
            self.path.display()
        );
        match Repository::clone(self.url.as_str(), &self.path) {
            Ok(_) => Ok(()),
            Err(e) => Err(std::io::Error::other(format!(
                "Failed to clone repository: {e}"
            ))),
        }
    }

    #[allow(dead_code)]
    pub fn update_repository(&self) -> std::io::Result<()> {
        let repo = Repository::open(&self.path)
            .map_err(|e| std::io::Error::other(format!("Failed to open repository: {}", e)))?;
        let mut remote = repo
            .find_remote("origin")
            .map_err(|e| std::io::Error::other(format!("Failed to find remote: {}", e)))?;
        // Make sure that "main" branch exists before fetching
        let branches = repo
            .branches(None)
            .map_err(|e| std::io::Error::other(format!("Failed to list branches: {}", e)))?;
        let main_branch_exists = branches
            .filter_map(|b| b.ok())
            .any(|(branch, _)| branch.name().unwrap_or(None) == Some("main"));
        if !main_branch_exists {
            println!(
                "{} {} does not have a 'main' branch. Skipping update.",
                Green.paint("Repository"),
                self.path.display()
            );
            return Ok(());
        }
        remote
            .fetch(&["main"], None, None)
            .map_err(|e| std::io::Error::other(format!("Failed to fetch: {}", e)))?;
        Ok(())
    }
}
