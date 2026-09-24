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

#[derive(Debug, Clone, Default)]
pub struct Update {
    pub repositories: Vec<repo::Repo>,
    pub project_path: std::path::PathBuf,
    pub tool_type: Vec<tooltype::ToolType>,
}

#[derive(Debug, Default)]
pub struct ToolFilesListing {
    pub files: HashMap<tooltype::ToolType, UpdateContext>,
    pub failed_tools: Vec<tooltype::ToolType>,
}

impl Update {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn list_files_in_tool(&self, global: bool) -> ToolFilesListing {
        let mut listing = ToolFilesListing::default();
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
                    listing.files.insert(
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
                    listing.failed_tools.push(*tool);
                }
            }
        });
        listing
    }

    pub fn update_tools(
        &self,
        files_to_update: &HashMap<tooltype::ToolType, UpdateContext>,
        global: bool,
    ) -> bool {
        debug!("Updating tools: {:?}", self.tool_type);
        let mut success = true;
        for (tool, files) in files_to_update {
            debug!("Updating tool: {}", tool.as_str());
            let mut tool_path = self.project_path.clone();
            tool_path.push(tool.tool_path(global));
            debug!("Tool path: {}", tool_path.display());
            debug!("Number of skills: {}", files.update_skills.len());
            // Install skill too. Skills live in the tool's `skills` sub-folder, not at
            // the root of the tool folder.
            if !files.update_skills.is_empty()
                && let Some(skills_path) =
                    utils::deploy_destination_folder(&tool_path, DeployType::Skill)
            {
                files.update_skills.iter().for_each(|skills| {
                    skills.list_skills.iter().for_each(|skill: &Skill| {
                        debug!(
                            "Skill to update for tool {}: {}",
                            tool.as_str(),
                            skill.skill_folder_path.display()
                        );
                        skill.deploy(&skills_path, std::path::Path::new(""));
                    });
                });
            }

            for file in &files.update_files {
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
                            Err(err) => {
                                println!("{} {err}", Red.paint("Error updating file:"));
                                success = false;
                            }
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
            }
        }
        if success {
            println!("{}", Green.paint("Tools updated successfully."));
        }
        success
    }
}

#[cfg(test)]
mod tests {
    use crate::kaicore::skills::{Skill, Skills};
    use crate::kaicore::tooltype::ToolType;
    use crate::kaicore::update::{Update, UpdateContext};
    use std::collections::HashMap;

    #[test]
    fn test_default_context_value() {
        let context = Update::new();
        assert!(context.project_path.as_os_str().is_empty());
        assert!(context.tool_type.is_empty());
        assert!(context.repositories.is_empty());
    }

    #[test]
    fn update_deploys_agent_skills_in_the_skills_sub_folder() {
        let temp = tempfile::tempdir().unwrap();
        let project_path = temp.path().join("project");
        let skill_path = temp.path().join("source/skills/example");
        std::fs::create_dir_all(&skill_path).unwrap();
        std::fs::write(skill_path.join("SKILL.md"), "---\nname: example\n---\n").unwrap();

        let update = Update {
            project_path: project_path.clone(),
            tool_type: vec![ToolType::Claude],
            repositories: Vec::new(),
        };

        let mut files_to_update = HashMap::new();
        files_to_update.insert(
            ToolType::Claude,
            UpdateContext {
                update_files: Vec::new(),
                update_skills: vec![Skills {
                    list_skills: vec![Skill {
                        name: "example".to_string(),
                        sub_folder_name: "example".to_string(),
                        description: "Example".to_string(),
                        skill_folder_path: skill_path,
                    }],
                }],
            },
        );

        update.update_tools(&files_to_update, false);

        assert!(
            project_path
                .join(".claude/skills/example/SKILL.md")
                .exists()
        );
        assert!(!project_path.join(".claude/example").exists());
    }

    #[test]
    fn list_files_in_tool_reports_unreadable_tool_directory() {
        let temp = tempfile::tempdir().unwrap();
        let update = Update {
            project_path: temp.path().to_path_buf(),
            tool_type: vec![ToolType::Claude],
            repositories: Vec::new(),
        };

        let listing = update.list_files_in_tool(false);

        assert!(listing.files.is_empty());
        assert_eq!(listing.failed_tools, vec![ToolType::Claude]);
    }

    #[test]
    fn list_files_in_tool_keeps_readable_tools_when_another_fails() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(temp.path().join(".claude")).unwrap();
        let update = Update {
            project_path: temp.path().to_path_buf(),
            tool_type: vec![ToolType::Claude, ToolType::Gemini],
            repositories: Vec::new(),
        };

        let listing = update.list_files_in_tool(false);

        assert!(listing.files.contains_key(&ToolType::Claude));
        assert!(!listing.files.contains_key(&ToolType::Gemini));
        assert_eq!(listing.failed_tools, vec![ToolType::Gemini]);
    }
}
