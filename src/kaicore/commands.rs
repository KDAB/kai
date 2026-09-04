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
use crate::kaicore::repo;
use crate::kaicore::traits::{Deployable, Displayable, Selectable, SelectableItem};
use crate::kaicore::utils;
use ansi_term::Colour::{Blue, Red};
use log::debug;
use std::fs;
use toml::Table;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commands {
    pub list_commands: Vec<Command>,
}

impl Default for Commands {
    fn default() -> Self {
        Commands::new()
    }
}

impl Selectable for Commands {
    fn select(repositories: &[repo::Repo]) -> Option<Self> {
        let mut commands = Commands::new();
        if repositories.is_empty() {
            println!(
                "{}",
                Red.paint("No source repositories found in config. Aborting.")
            );
            return None;
        }

        repositories
            .iter()
            .filter(|repo| repo.enabled)
            .for_each(|repo| {
                if commands.load_commands(&repo.path).is_ok() {
                    println!(
                        "{} {} ({} commands)",
                        Blue.paint("✓ commands loaded from path"),
                        repo.path.display(),
                        commands.list_commands.len()
                    );
                }
            });

        if commands.list_commands.is_empty() {
            println!(
                "{}",
                Red.paint("No commands found in enabled repositories.")
            );
            return None;
        }

        debug!("{:?}", commands.list_commands);

        match utils::select_from_list(
            &commands.list_commands,
            "Which commands do you want to deploy:",
        ) {
            Ok(selected) => {
                utils::display_selected_items(&selected);
                Some(Commands {
                    list_commands: selected,
                })
            }
            Err(error) => {
                println!("{} {error}", Red.paint("Failed to read input:"));
                None
            }
        }
    }
}

impl Deployable for Commands {
    fn deploy(&self, destination_file_path: &std::path::Path, _: &std::path::Path) {
        debug!("Copying commands...");
        let commands = self
            .list_commands
            .iter()
            .map(|c| c.path.clone())
            .collect::<Vec<_>>();

        utils::copy_item_files(destination_file_path, &commands, "command");
    }
}
impl Commands {
    pub fn new() -> Self {
        Commands {
            list_commands: Vec::<Command>::default(),
        }
    }
    fn load_commands(&mut self, source_path: &std::path::Path) -> std::io::Result<()> {
        let mut commands_path = std::path::PathBuf::from(source_path);
        commands_path.push(DeployType::Command.path_str());

        for entry in fs::read_dir(&commands_path)? {
            let entry = entry?;
            let name = entry.file_name();
            let mut command_path = commands_path.to_path_buf();
            command_path.push(&name);
            let command = Commands::load_toml_command(command_path.as_path(), name)?;
            self.list_commands.push(command);
        }
        Ok(())
    }

    fn load_toml_command(
        command_path: &std::path::Path,
        name: std::ffi::OsString,
    ) -> std::io::Result<Command> {
        let description = Self::parse_description(command_path);
        Ok(Command {
            name: name.display().to_string(),
            description,
            path: command_path.to_path_buf(),
        })
    }
    // TODO pub fn load_md_command(...) In the future

    fn parse_description(path: &std::path::Path) -> String {
        debug!("Parsing description from: {}", path.display());

        match fs::read_to_string(path) {
            Ok(content) => match content.parse::<Table>() {
                Ok(table) => {
                    if let Some(desc_str) = table.get("description").and_then(|d| d.as_str()) {
                        debug!("Found description: {}", desc_str);
                        return desc_str.to_string();
                    }
                    debug!("No description field found in TOML");
                    String::default()
                }
                Err(e) => {
                    println!("{} {e}", Red.paint("Failed to parse TOML:"));
                    String::default()
                }
            },
            Err(e) => {
                println!("{} {e}", Red.paint("Failed to read file:"));
                String::default()
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub name: String,
    pub description: String,
    pub path: std::path::PathBuf,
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
    fn format_label(&self, name_width: usize) -> String {
        utils::format_label(&self.name, name_width, &self.description)
    }

    fn empty() -> Self {
        Command::new()
    }
}

impl Default for Command {
    fn default() -> Self {
        Command::new()
    }
}

impl Command {
    pub fn new() -> Self {
        Command {
            name: String::default(),
            description: String::default(),
            path: std::path::PathBuf::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::kaicore::commands::{Command, Commands};
    use crate::kaicore::deploytype::DeployType;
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
        let mut commands_path = std::path::PathBuf::from("src/kaicore/testdata/");
        commands_path.push(DeployType::Command.path_str());
        commands_path.push("gerrit-push.toml");
        let result =
            Commands::load_toml_command(commands_path.as_path(), "gerrit-push.toml".into())
                .expect("Failed to load commands");
        assert_eq!(result.name, "gerrit-push.toml");
        assert_eq!(result.description, "Submit the current branch for review");
        assert_eq!(result.path, commands_path);
    }
}
