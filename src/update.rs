/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
****************************************************************************/
use crate::traits::Deployable;
use crate::{
    agents::Agent,
    deploytype::DeployType,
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
                let source_file = source_path_for_deployed_file(tool, file);
                let original_path = self.source_path.join(&source_file);
                // Check if the file is an agent and check skills.
                if source_file.starts_with(DeployType::Agent.path_str())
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
                    file_to_be_updated_list.push(source_file);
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
                skills.list_skills.iter().for_each(|skill: &Skill| {
                    debug!(
                        "Skill to update for tool {}: {}",
                        tool.as_str(),
                        skill.skill_folder_path.display()
                    );
                    skill.deploy(&tool_path, &self.source_path);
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
                            if utils::is_codex_agent(tool, file) {
                                utils::adapt_agents_for_codex(
                                    &dest.parent().unwrap_or(&dest).to_path_buf(),
                                );
                            }
                        }
                        Err(err) => println!("{} {err}", Red.paint("Error updating file:")),
                    };
                }
            });
        });
        println!("{}", Green.paint("Tools updated successfully."));
    }
}

fn source_path_for_deployed_file(
    tool: &tooltype::ToolType,
    deployed_file: &std::path::Path,
) -> std::path::PathBuf {
    let mut source_file = deployed_file.to_path_buf();
    if *tool == tooltype::ToolType::Codex
        && deployed_file.starts_with(DeployType::Agent.path_str())
        && deployed_file
            .extension()
            .is_some_and(|extension| extension == "toml")
    {
        source_file.set_extension("md");
    }
    source_file
}

#[cfg(test)]
mod tests {
    use crate::update::Update;
    use crate::{tooltype::ToolType, update::source_path_for_deployed_file};
    use std::{fs, path::Path};
    use tempfile::tempdir;

    #[test]
    fn test_default_context_value() {
        let context = Update::new();
        assert!(context.project_path.as_os_str().is_empty());
        assert!(context.tool_type.is_empty());
        assert!(context.source_path.as_os_str().is_empty());
    }

    #[test]
    fn codex_toml_agent_maps_to_markdown_source() {
        assert_eq!(
            source_path_for_deployed_file(&ToolType::Codex, Path::new("agents/reviewer.toml")),
            Path::new("agents/reviewer.md")
        );
        assert_eq!(
            source_path_for_deployed_file(&ToolType::Codex, Path::new("skills/reviewer.toml")),
            Path::new("skills/reviewer.toml")
        );
    }

    #[test]
    fn list_files_finds_codex_agent_markdown_source() {
        let temp = tempdir().unwrap();
        let source = temp.path().join("source");
        let project = temp.path().join("project");
        fs::create_dir_all(source.join("agents")).unwrap();
        fs::create_dir_all(project.join(".codex/agents")).unwrap();
        fs::write(
            source.join("agents/reviewer.md"),
            "---\nname: Reviewer\ndescription: Reviews code\n---\n\nReview carefully.\n",
        )
        .unwrap();
        fs::write(project.join(".codex/agents/reviewer.toml"), "").unwrap();

        let update = Update {
            source_path: source,
            project_path: project.clone(),
            tool_type: vec![ToolType::Codex],
        };
        let files = update.list_files_in_tool(false);

        assert_eq!(
            files[&ToolType::Codex].update_files,
            vec![Path::new("agents/reviewer.md").to_path_buf()]
        );

        update.update_tools(&files, false);
        let deployed = fs::read_to_string(project.join(".codex/agents/reviewer.toml")).unwrap();
        let parsed: toml::Value = toml::from_str(&deployed).unwrap();
        assert_eq!(
            parsed["developer_instructions"].as_str(),
            Some("Review carefully.")
        );
        assert!(!project.join(".codex/agents/reviewer.md").exists());
    }
}
