/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use crate::deploytype::DeployType;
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

impl Commands {
    pub fn new() -> Self {
        Commands {
            list_commands: Vec::<Command>::default(),
        }
    }
    pub fn load_commands(
        &mut self,
        source_path: &std::path::Path,
    ) -> std::io::Result<()> {
        let mut commands_path = std::path::PathBuf::from(source_path);
        commands_path.push(DeployType::Command.path_str());

        for entry in fs::read_dir(&commands_path)? {
            let entry = entry?;
            let name = entry.file_name();
            let mut command_path = commands_path.to_path_buf();
            command_path.push(&name);
            let command = self.load_toml_command(command_path.as_path(), name)?;
            self.list_commands.push(command);
        }
        Ok(())
    }

    pub fn load_toml_command(
        &mut self,
        command_path: &std::path::Path,
        name: std::ffi::OsString,
    ) -> std::io::Result<Command> {
        let description = self.parse_description(command_path.to_string_lossy().as_ref());
        Ok(Command {
            name: name.display().to_string(),
            description,
            path: command_path.to_path_buf(),
        })
    }
    // TODO pub fn load_md_command(...) In the future

    pub fn parse_description(&self, path: &str) -> String {
        debug!("Parsing description from: {}", path);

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
                    debug!("Failed to parse TOML: {}", e);
                    String::default()
                }
            },
            Err(e) => {
                debug!("Failed to read file {}: {}", path, e);
                String::default()
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub name: String,
    pub description: String,
    #[allow(dead_code)]
    pub path: std::path::PathBuf,
}

impl Command {
    #[allow(dead_code)]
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
    use crate::commands::{Command, Commands};
    use crate::deploytype::DeployType;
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
        let mut commands = Commands::new();
        let mut commands_path = std::path::PathBuf::from("src/testdata/");
        commands_path.push(DeployType::Command.path_str());
        commands_path.push("gerrit-push.toml");
        /*
        println!(
            "Testing loading command from file: {}",
            commands_path.display()
        );
        */
        let result = commands
            .load_toml_command(commands_path.as_path(), "gerrit-push.toml".into())
            .expect("Failed to load commands");
        assert_eq!(result.name, "gerrit-push.toml");
        assert_eq!(result.description, "Submit the current branch for review");
        assert_eq!(result.path, commands_path);
    }
}
