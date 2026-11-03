/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use crate::kaicore::deploytype::DeployType;
use crate::kaicore::manifest::ManifestEntry;
use crate::kaicore::repo;
use crate::kaicore::tooltype::ToolType;
use crate::kaicore::traits::{Deployable, Displayable, Loadable, Selectable, SelectableItem};
use crate::kaicore::utils;
use log::debug;
use std::fs;
use std::path::{Path, PathBuf};
use toml::Table;
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Commands {
    pub list_commands: Vec<Command>,
}

impl Selectable for Commands {
    fn select(repositories: &[repo::Repo]) -> Option<Self> {
        utils::select_items(repositories).map(|list_commands| Commands { list_commands })
    }
}
impl Deployable for Commands {
    fn deploy(
        &self,
        destination_file_path: &Path,
        _: &Path,
        tool_type: ToolType,
    ) -> Vec<ManifestEntry> {
        debug!("Copying commands...");
        let commands = self
            .list_commands
            .iter()
            .map(|c| (c.path.as_path(), c.repo_name.as_str()))
            .collect::<Vec<_>>();

        utils::copy_item_files(
            destination_file_path,
            &commands,
            DeployType::Command,
            tool_type,
        )
    }
}
impl Commands {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn load_from_repositories(repositories: &[repo::Repo]) -> Self {
        Commands {
            list_commands: utils::load_enabled_items(repositories),
        }
    }
    fn load_toml_command(
        command_path: &Path,
        name: std::ffi::OsString,
        repo_name: String,
    ) -> std::io::Result<Command> {
        Ok(Command {
            name: name.display().to_string(),
            description: Self::parse_description(command_path)?,
            path: command_path.to_path_buf(),
            repo_name,
        })
    }
    // TODO pub fn load_md_command(...) In the future

    fn parse_description(path: &Path) -> std::io::Result<String> {
        debug!("Parsing description from: {}", path.display());

        let content = fs::read_to_string(path)?;
        let table = content
            .parse::<Table>()
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err.to_string()))?;

        match table.get("description").and_then(|d| d.as_str()) {
            Some(description) => {
                debug!("Found description: {description}");
                Ok(description.to_string())
            }
            None => {
                debug!("No description field found in TOML");
                Ok(String::default())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Command {
    pub name: String,
    pub description: String,
    pub path: PathBuf,
    pub repo_name: String,
}

impl Displayable for Command {
    fn name(&self) -> &str {
        &self.name
    }

    fn type_name() -> &'static str {
        "commands"
    }
}

impl SelectableItem for Command {
    fn format_label(&self, name_width: usize, term_width: usize) -> String {
        utils::format_label(&self.name, name_width, &self.description, term_width)
    }

    fn empty() -> Self {
        Command::new()
    }
}

impl Loadable for Command {
    fn deploy_type() -> DeployType {
        DeployType::Command
    }

    fn load(
        item_path: &Path,
        name: std::ffi::OsString,
        repo: &repo::Repo,
    ) -> std::io::Result<Self> {
        Commands::load_toml_command(item_path, name, repo.name.clone())
    }
}

impl Command {
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::{Command, Commands};
    use crate::kaicore::deploytype::DeployType;
    use std::path::PathBuf;
    #[test]
    fn test_default_command_value() {
        let command = Command::new();
        assert!(command.name.is_empty());
        assert!(command.description.is_empty());
        assert!(command.path.as_os_str().is_empty());
    }

    #[test]
    fn test_default_commands_value() {
        let commands = Commands::new();
        assert!(commands.list_commands.is_empty());
    }

    #[test]
    fn test_load_command_from_file() {
        let mut commands_path = PathBuf::from("src/kaicore/testdata/");
        commands_path.push(DeployType::Command.path_str());
        commands_path.push("gerrit-push.toml");
        let result = Commands::load_toml_command(
            commands_path.as_path(),
            "gerrit-push.toml".into(),
            String::new(),
        )
        .expect("Failed to load command");
        assert_eq!(result.name, "gerrit-push.toml");
        assert_eq!(result.description, "Submit the current branch for review");
        assert_eq!(result.path, commands_path);
    }
}
