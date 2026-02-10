/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use std::{fmt, fs};

use log::debug;

use crate::agents::Agents;
use crate::commands::Commands;
use crate::skills::Skills;
use crate::utils;
use crate::{importtype::ImportType, modeltype::ModelType};
#[derive(Debug, Clone)]
pub struct Items {
    pub agents: Option<Agents>,
    pub commands: Option<Commands>,
    pub skills: Option<Skills>,
}

impl Default for Items {
    fn default() -> Self {
        Items::new()
    }
}

impl fmt::Display for Items {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let mut parts = Vec::new();

        if let Some(agents) = &self.agents {
            let names = agents
                .list_agents
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            parts.push(format!("Agents: {}", names));
        }

        if let Some(commands) = &self.commands {
            let names = commands
                .list_commands
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            parts.push(format!("Commands: {}", names));
        }

        if let Some(skills) = &self.skills {
            let names = skills
                .list_skills
                .iter()
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            parts.push(format!("Skills: {}", names));
        }

        if parts.is_empty() {
            write!(f, "No items selected")
        } else {
            for part in parts {
                writeln!(f, "{}", part)?;
            }
            Ok(())
        }
    }
}

impl Items {
    pub fn new() -> Self {
        Items {
            agents: None,
            commands: None,
            skills: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Context {
    pub source_path: std::path::PathBuf,
    pub project_path: std::path::PathBuf,
    pub element_selected: Items,
    pub import_type: ImportType,
    pub model_type: ModelType,
}

impl Default for Context {
    fn default() -> Self {
        Context::new()
    }
}

impl Context {
    pub fn new() -> Self {
        Context {
            source_path: std::path::PathBuf::default(),
            element_selected: Items::default(),
            import_type: ImportType::Agent,
            model_type: ModelType::Claude,
            project_path: std::path::PathBuf::default(),
        }
    }
    pub fn is_valid(&self) -> bool {
        !self.source_path.as_os_str().is_empty()
            && !self.project_path.as_os_str().is_empty()
            && (self.element_selected.agents.is_some()
                || self.element_selected.commands.is_some()
                || self.element_selected.skills.is_some())
    }

    fn copy_file(
        &self,
        path: &std::path::PathBuf,
        destination_path: &std::path::PathBuf,
        type_name: &str,
    ) -> std::io::Result<()> {
        match fs::copy(path, destination_path) {
            Ok(_f) => {
                debug!("Copy of {} {}", type_name, destination_path.display());
                Ok(())
            }
            Err(err) => {
                println!(
                    "Impossible to copy {} {:?} to {}",
                    type_name,
                    err,
                    destination_path.display()
                );
                Err(err)
            }
        }
    }

    fn get_destination_folder(
        &self,
        destination_path: &std::path::Path,
    ) -> Option<std::path::PathBuf> {
        let mut dest_file = std::path::PathBuf::from(destination_path);
        dest_file.push(self.import_type.path_str());

        if utils::create_folder(&dest_file).is_err() {
            return None;
        }
        Some(dest_file)
    }

    fn copy_item_files(
        &self,
        dest_file: &std::path::Path,
        items: &[(std::path::PathBuf, String)],
        item_type: &str,
    ) {
        let dest_file_clone = dest_file.to_path_buf();
        items.iter().for_each(|(path, _name)| {
            debug!("Copying {}: {}", item_type, path.display());
            let mut item_dest_file = dest_file_clone.clone();
            item_dest_file.push(path.file_name().unwrap());
            self.copy_file(path, &item_dest_file, item_type)
                .unwrap_or_else(|err| {
                    debug!("Impossible to copy {} {:?}", item_type, err);
                });
        });
    }

    fn copy_item_files_with_subfolder(
        &self,
        dest_file: &std::path::Path,
        items: &[(std::path::PathBuf, String)],
        item_type: &str,
    ) {
        let dest_file_clone = dest_file.to_path_buf();
        items.iter().for_each(|(path, subfolder)| {
            debug!("Copying {}: {}", item_type, path.display());
            let mut item_dest_file = dest_file_clone.clone();
            item_dest_file.push(subfolder);

            if utils::create_folder(&item_dest_file).is_err() {
                return;
            }

            item_dest_file.push(path.file_name().unwrap());
            self.copy_file(path, &item_dest_file, item_type)
                .unwrap_or_else(|err| {
                    debug!("Impossible to copy {} {:?}", item_type, err);
                });
        });
    }

    fn copy_agents(&self, destination_path: &std::path::Path, dest_file: &std::path::Path) {
        debug!("Copying agents...");
        let agents = self
            .element_selected
            .agents
            .as_ref()
            .unwrap()
            .list_agents
            .iter()
            .map(|a| (a.path.clone(), a.name.clone()))
            .collect::<Vec<_>>();

        self.copy_item_files(dest_file, &agents, "agent");

        // Check if agents have skills to copy them as well.
        self.element_selected
            .agents
            .as_ref()
            .unwrap()
            .list_agents
            .iter()
            .for_each(|agent| {
                if agent.skills.is_some() {
                    self.copy_agent_skills(destination_path, agent);
                }
            });
    }

    fn copy_agent_skills(&self, destination_path: &std::path::Path, agent: &crate::agents::Agent) {
        let skills = agent
            .skills
            .as_ref()
            .unwrap()
            .list_skills
            .iter()
            .map(|s| (s.path.clone(), s.sub_folder_name.clone()))
            .collect::<Vec<_>>();

        let mut dest_file = std::path::PathBuf::from(destination_path);
        dest_file.push(ImportType::Skill.path_str());

        self.copy_item_files_with_subfolder(&dest_file, &skills, "skill");
    }

    fn copy_commands(&self, dest_file: &std::path::Path) {
        debug!("Copying commands...");
        let commands = self
            .element_selected
            .commands
            .as_ref()
            .unwrap()
            .list_commands
            .iter()
            .map(|c| (c.path.clone(), c.name.clone()))
            .collect::<Vec<_>>();

        self.copy_item_files(dest_file, &commands, "command");
    }

    fn copy_skills(&self, dest_file: &std::path::Path) {
        debug!("Copying skills...");
        let skills = self
            .element_selected
            .skills
            .as_ref()
            .unwrap()
            .list_skills
            .iter()
            .map(|s| (s.path.clone(), s.sub_folder_name.clone()))
            .collect::<Vec<_>>();

        self.copy_item_files_with_subfolder(dest_file, &skills, "skill");
    }

    pub fn copy_files(&self, destination_path: &std::path::Path) {
        debug!(
            "Copying files from {} to {}",
            self.source_path.display(),
            destination_path.display()
        );
        if utils::create_folder(destination_path).is_err() {
            return;
        }

        if let Some(dest_file) = self.get_destination_folder(destination_path) {
            if self.element_selected.agents.is_some() {
                self.copy_agents(destination_path, &dest_file);
            }
            if self.element_selected.commands.is_some() {
                self.copy_commands(&dest_file);
            }
            if self.element_selected.skills.is_some() {
                self.copy_skills(&dest_file);
            }
        }
    }

    pub fn import_elements_from_model(&self) {
        if self.is_valid() {
            let mut destination_path = self.project_path.clone();
            destination_path.push(self.model_type.model_path());
            self.copy_files(&destination_path);
        } else {
            println!("Context is not valid for import.");
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        import::{Context, Items},
        importtype::ImportType,
        modeltype::ModelType,
    };

    #[test]
    fn test_default_context_value() {
        let context = Context::new();
        assert!(context.source_path.as_os_str().is_empty());
        assert!(context.project_path.as_os_str().is_empty());
        assert_eq!(context.import_type, ImportType::Agent);
        assert_eq!(context.model_type, ModelType::Claude);
        assert!(context.element_selected.agents.is_none());
        assert!(context.element_selected.commands.is_none());
        assert!(context.element_selected.skills.is_none());
        assert!(!context.is_valid());
    }

    #[test]
    fn test_default_items_value() {
        let items = Items::new();
        assert!(items.agents.is_none());
        assert!(items.commands.is_none());
        assert!(items.skills.is_none());
    }
}
