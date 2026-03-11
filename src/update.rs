/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
****************************************************************************/
use crate::{agents::Agent, deploytype::DeployType, skills::Skills, tooltype, utils};
use ansi_term::Colour::{Green, Red};
use log::debug;
use std::{collections::HashMap, fs};

#[derive(Debug, Clone)]
pub struct UpdateContext {
    pub update_files: Vec<std::path::PathBuf>,
    pub update_skills: Vec<Skills>,
}

#[derive(Debug, Clone)]
pub struct Update {
    pub source_path: std::path::PathBuf,
    pub project_path: std::path::PathBuf,
    pub tool_type: Vec<tooltype::ToolType>,
}

impl Default for Update {
    fn default() -> Self {
        Update::new()
    }
}

impl Update {
    pub fn new() -> Self {
        Update {
            project_path: std::path::PathBuf::new(),
            tool_type: Vec::new(),
            source_path: std::path::PathBuf::new(),
        }
    }

    pub fn list_files_in_tool(&self, global: bool) -> HashMap<tooltype::ToolType, UpdateContext> {
        let mut all_files = HashMap::new();
        self.tool_type.iter().for_each(|tool| {
            debug!("Listing files for tool: {}", tool.as_str());

            let mut tool_path = self.project_path.clone();
            tool_path.push(tool.tool_path(global));

            let files = utils::get_files_in_directory(&tool_path).unwrap_or_else(|err| {
                println!("{} {}", Red.paint("Error reading tool directory:"), err);
                Vec::new()
            });
            let mut file_to_be_updated_list = Vec::new();
            let mut update_skills: Vec<Skills> = Vec::new();
            files.iter().for_each(|file| {
                let original_path = self.source_path.join(file);
                // Check if the file is an agent and check skills.
                if file.starts_with(DeployType::Agent.path_str())
                    && let Ok(agent) =
                        Agent::load_agent(&original_path, &self.source_path)
                {
                    debug!(
                        "File {} is an agent file and will be updated. {} with skills {:?}",
                        agent.name, agent.description, agent.skills
                    );
                    if let Some(skills) = agent.skills.clone() {
                        update_skills.push(skills);
                    }
                }
                if original_path.exists() {
                    file_to_be_updated_list.push(file.clone());
                }
            });
            all_files.insert(
                *tool,
                UpdateContext {
                    update_files: file_to_be_updated_list,
                    update_skills,
                },
            );
        });
        all_files
    }

    pub fn update_tools(
        &self,
        files_to_update: &HashMap<tooltype::ToolType, UpdateContext>,
        global: bool,
    ) {
        debug!("Updating tools: {:?}", self.tool_type);
        debug!("Original path {}", self.source_path.display());
        files_to_update.iter().for_each(|(tool, files)| {
            debug!("Updating tool: {}", tool.as_str());
            let mut tool_path = self.project_path.clone();
            tool_path.push(tool.tool_path(global));
            debug!("Tool path: {}", tool_path.display());
            debug!("Number of skills: {}", files.update_skills.len());
            // Install skill too
            files.update_skills.iter().for_each(|skills| {
                skills.list_skills.iter().for_each(|skill| {
                    debug!(
                        "Skill to update for tool {}: {}",
                        tool.as_str(),
                        skill.path.display()
                    );
                    let original_path = self.source_path.join(skill.path.clone());
                    debug!("original_path: {}", original_path.display());

                    let mut dest_file = tool_path.clone();
                    dest_file.push(DeployType::Skill.path_str());
                    if utils::create_folder(&dest_file).is_err() {
                        return;
                    }
                    dest_file.push(skill.sub_folder_name.clone());
                    if utils::create_folder(&dest_file).is_err() {
                        return;
                    }
                    dest_file.push(Skills::default_skill_file_name());
                    match fs::copy(original_path, &dest_file) {
                        Ok(_) => debug!("File {} updated successfully", dest_file.display()),
                        Err(err) => println!("{} {}", Red.paint("Error updating file:"), err),
                    };
                });
            });

            files.update_files.iter().for_each(|file| {
                debug!(
                    "File to update in tool {}: {}",
                    tool.as_str(),
                    file.display()
                );
                let original_path = self.source_path.join(file);
                debug!(
                    "Copying file from {} to {}",
                    original_path.display(),
                    tool_path.join(file).display()
                );
                if !original_path.exists() {
                    println!(
                        "{} {}",
                        Red.paint("This file does not exist in source:"),
                        file.display()
                    );
                    debug!(
                        "Original file does not exist: {}. It's skipped.",
                        original_path.display()
                    );
                } else {
                    match fs::copy(original_path, tool_path.join(file)) {
                        Ok(_) => debug!("File {} updated successfully", file.display()),
                        Err(err) => println!("{} {}", Red.paint("Error updating file:"), err),
                    };
                }
            });
        });
        println!("{}", Green.paint("Tools updated successfully."));
    }
}

#[cfg(test)]
mod tests {
    use crate::update::Update;

    #[test]
    fn test_default_context_value() {
        let context = Update::new();
        assert!(context.project_path.as_os_str().is_empty());
        assert!(context.tool_type.is_empty());
        assert!(context.source_path.as_os_str().is_empty());
    }
}
