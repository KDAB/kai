/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
****************************************************************************/
use crate::kaicore::traits::Deployable;
use crate::kaicore::{
    agents::Agent,
    deploytype::DeployType,
    repo,
    skills::{Skill, Skills},
    tooltype, utils,
};
use ansi_term::Colour::{Green, Red};
use log::debug;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct UpdateContext {
    pub update_files: Vec<std::path::PathBuf>,
    pub update_skills: Vec<Skills>,
}

#[derive(Debug, Clone)]
pub struct Update {
    pub repositories: Vec<repo::Repo>,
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
            repositories: Vec::new(),
        }
    }

    pub fn list_files_in_tool(&self, global: bool) -> HashMap<tooltype::ToolType, UpdateContext> {
        let mut all_files = HashMap::new();
        self.tool_type.iter().for_each(|tool| {
            debug!("Listing files for tool: {}", tool.as_str());

            let mut tool_path = self.project_path.clone();
            tool_path.push(tool.tool_path(global));

            match utils::get_deploy_files_in_directory(&tool_path) {
                Ok(files) => {
                    let mut file_to_be_updated_list = Vec::new();
                    let mut update_skills: Vec<Skills> = Vec::new();
                    for file in &files {
                        let source_file = file.to_path_buf();
                        for repo in self.repositories.iter().filter(|r| r.enabled) {
                            let original_path = repo.path.join(&source_file);
                            // Check if the file is an agent and collect associated skills.
                            if source_file.starts_with(DeployType::Agent.path_str())
                                && let Ok(agent) = Agent::load_agent(&original_path, &repo.path)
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
                                file_to_be_updated_list.push(source_file.clone());
                                break;
                            }
                        }
                    }
                    all_files.insert(
                        *tool,
                        UpdateContext {
                            update_files: file_to_be_updated_list,
                            update_skills,
                        },
                    );
                }
                Err(err) => {
                    println!(
                        "{} {}: {}",
                        Red.paint("Error reading tool directory"),
                        tool_path.display(),
                        err
                    );
                }
            }
        });
        all_files
    }

    pub fn update_tools(
        &self,
        files_to_update: &HashMap<tooltype::ToolType, UpdateContext>,
        global: bool,
    ) {
        debug!("Updating tools: {:?}", self.tool_type);
        files_to_update.iter().for_each(|(tool, files)| {
            debug!("Updating tool: {}", tool.as_str());
            let mut tool_path = self.project_path.clone();
            tool_path.push(tool.tool_path(global));
            debug!("Tool path: {}", tool_path.display());
            debug!("Number of skills: {}", files.update_skills.len());
            // Install skill too
            files.update_skills.iter().for_each(|skills| {
                skills.list_skills.iter().for_each(|skill: &Skill| {
                    debug!(
                        "Skill to update for tool {}: {}",
                        tool.as_str(),
                        skill.skill_folder_path.display()
                    );
                    skill.deploy(&tool_path, std::path::Path::new(""));
                });
            });

            files.update_files.iter().for_each(|file| {
                debug!(
                    "File to update in tool {}: {}",
                    tool.as_str(),
                    file.display()
                );
                for repo in self.repositories.iter().filter(|r| r.enabled) {
                    let original_path = repo.path.join(file);
                    debug!(
                        "Checking if file exists in repository {}: {}",
                        repo.path.display(),
                        original_path.display()
                    );
                    if original_path.exists() {
                        let dest = tool_path.join(file);
                        let transform: Option<&dyn Fn(&str) -> String> =
                            if utils::is_gemini_agent(tool, file) {
                                Some(&utils::transform_frontmatter_for_gemini)
                            } else {
                                None
                            };
                        match utils::copy_file_with_transform(
                            &original_path,
                            &dest,
                            "file",
                            transform,
                        ) {
                            Ok(_) => {
                                debug!("File {} updated successfully", file.display());
                            }
                            Err(err) => println!("{} {err}", Red.paint("Error updating file:")),
                        };

                        debug!(
                            "File {} exists in repository {}. It will be updated.",
                            file.display(),
                            repo.path.display()
                        );
                        break;
                    } else {
                        debug!(
                            "File {} does not exist in repository {}.",
                            file.display(),
                            repo.path.display()
                        );
                    }
                }
            });
        });
        println!("{}", Green.paint("Tools updated successfully."));
    }
}

#[cfg(test)]
mod tests {
    use crate::kaicore::update::Update;

    #[test]
    fn test_default_context_value() {
        let context = Update::new();
        assert!(context.project_path.as_os_str().is_empty());
        assert!(context.tool_type.is_empty());
        assert!(context.repositories.is_empty());
    }
}
