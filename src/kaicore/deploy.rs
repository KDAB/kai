/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use std::fmt;

use crate::kaicore::agents::Agents;
use crate::kaicore::commands::Commands;
use crate::kaicore::instructions::Instructions;
use crate::kaicore::skills::Skills;
use crate::kaicore::traits::Deployable;
use crate::kaicore::utils;
use crate::kaicore::{deploytype::DeployType, tooltype::ToolType};
use ansi_term::Colour::{Red, Yellow};
use log::debug;
use std::path::{Path, PathBuf};
#[derive(Debug, Clone, Default)]
pub struct Items {
    pub agents: Option<Agents>,
    pub commands: Option<Commands>,
    pub skills: Option<Skills>,
    pub instructions: Option<Instructions>,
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
            parts.push(format!("Agents: {names}"));
        }

        if let Some(commands) = &self.commands {
            let names = commands
                .list_commands
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            parts.push(format!("Commands: {names}"));
        }

        if let Some(skills) = &self.skills {
            let names = skills
                .list_skills
                .iter()
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            parts.push(format!("Skills: {names}"));
        }

        if let Some(instructions) = &self.instructions {
            let names = instructions
                .list_instructions
                .iter()
                .map(|i| i.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            parts.push(format!("Instructions: {names}"));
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
        Self::default()
    }
    pub fn is_empty(&self) -> bool {
        self.agents.is_none()
            && self.commands.is_none()
            && self.skills.is_none()
            && self.instructions.is_none()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Context {
    pub project_path: PathBuf,
    pub element_selected: Items,
    pub tool_type: ToolType,
}

impl Context {
    pub fn new() -> Self {
        Self::default()
    }
    fn is_valid(&self) -> bool {
        !self.project_path.as_os_str().is_empty()
            && (self.element_selected.agents.is_some()
                || self.element_selected.commands.is_some()
                || self.element_selected.skills.is_some()
                || self.element_selected.instructions.is_some())
    }

    fn has_deployable_items_for_tool(&self, global: bool) -> bool {
        if self.tool_type == ToolType::Codex {
            return self.element_selected.skills.is_some()
                || self.element_selected.instructions.is_some();
        }
        if self.tool_type == ToolType::Copilot && global {
            return self.element_selected.agents.is_some()
                || self.element_selected.commands.is_some()
                || self.element_selected.skills.is_some();
        }
        true
    }

    fn warn_about_unsupported_codex_items(&self) {
        if self.tool_type != ToolType::Codex {
            return;
        }

        if self.element_selected.agents.is_some() {
            println!(
                "{}",
                Yellow.paint(
                    "Codex does not load deployed agent files; deploy agents to Claude and import them in Codex with /import."
                )
            );
        }
        if self.element_selected.commands.is_some() {
            println!(
                "{}",
                Yellow.paint("Codex does not support deployed slash commands; skipping commands.")
            );
        }
    }

    fn copy_files(&self, destination_path: &Path, global: bool) -> std::io::Result<()> {
        debug!(
            "Copying files from {} to {}",
            self.project_path.display(),
            destination_path.display()
        );
        let has_directory_items = self.element_selected.agents.is_some()
            || self.element_selected.commands.is_some()
            || self.element_selected.skills.is_some();

        if has_directory_items {
            utils::create_folder(destination_path)?;
        }

        // Codex CLI does not load agent definition files; custom agents are brought
        // in via its `/import` command from a Claude Code setup. Skip agent
        // deployment for Codex and deploy agents to the Claude target instead.
        if self.element_selected.agents.is_some()
            && self.tool_type != ToolType::Codex
            && let Some(dest_file) =
                utils::deploy_destination_folder(destination_path, DeployType::Agent)
        {
            self.element_selected
                .agents
                .as_ref()
                .unwrap()
                .deploy(&dest_file, destination_path);
            if self.tool_type == ToolType::Gemini {
                utils::adapt_agents_for_gemini(&dest_file);
            }
        }
        // Codex CLI does not support custom slash commands — skip command deployment.
        if self.element_selected.commands.is_some()
            && self.tool_type != ToolType::Codex
            && let Some(dest_file) =
                utils::deploy_destination_folder(destination_path, DeployType::Command)
        {
            self.element_selected
                .commands
                .as_ref()
                .unwrap()
                .deploy(&dest_file, destination_path);
        }
        if self.element_selected.skills.is_some()
            && let Some(dest_file) =
                utils::deploy_destination_folder(destination_path, DeployType::Skill)
        {
            self.element_selected
                .skills
                .as_ref()
                .unwrap()
                .deploy(&dest_file, destination_path);
        }
        if let Some(instructions) = &self.element_selected.instructions {
            if let Some(target_file) = self
                .tool_type
                .instruction_file_path(&self.project_path, global)
            {
                instructions.deploy_to_file(&target_file).map_err(|err| {
                    std::io::Error::new(err.kind(), format!("{}: {err}", target_file.display()))
                })?;
            } else {
                println!(
                    "{}",
                    Yellow.paint(format!(
                        "Instructions are not supported for {}.",
                        self.tool_type.description()
                    ))
                );
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn deploy_elements_from_tool(&self, global: bool) -> bool {
        self.try_deploy_elements_from_tool(global)
            .unwrap_or_else(|error| {
                eprintln!("Failed to deploy: {error}");
                false
            })
    }

    pub fn try_deploy_elements_from_tool(&self, global: bool) -> std::io::Result<bool> {
        if self.is_valid() {
            self.warn_about_unsupported_codex_items();
            if !self.has_deployable_items_for_tool(global) {
                println!(
                    "{}",
                    Yellow.paint(format!(
                        "Nothing deployable selected for {}.",
                        self.tool_type.description()
                    ))
                );
                return Ok(false);
            }
            let destination_path = self.tool_type.tool_dir(&self.project_path, global);
            self.copy_files(&destination_path, global)?;
            Ok(true)
        } else {
            eprintln!("{}", Red.paint("Context is not valid for deploying."));
            Err(std::io::Error::other("Context is not valid for deploying."))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Context, Items};
    use crate::kaicore::{
        agents::Agents,
        instructions::{Instruction, Instructions},
        skills::{Skill, Skills},
        tooltype::ToolType,
    };
    use std::path::PathBuf;

    #[test]
    fn test_default_context_value() {
        let context = Context::new();
        assert!(context.project_path.as_os_str().is_empty());
        assert_eq!(context.tool_type, ToolType::Claude);
        assert!(context.element_selected.agents.is_none());
        assert!(context.element_selected.commands.is_none());
        assert!(context.element_selected.skills.is_none());
        assert!(context.element_selected.instructions.is_none());
        assert!(!context.is_valid());
    }

    #[test]
    fn test_default_items_value() {
        let items = Items::new();
        assert!(items.agents.is_none());
        assert!(items.commands.is_none());
        assert!(items.skills.is_none());
        assert!(items.instructions.is_none());
    }

    #[test]
    fn codex_agents_only_does_not_create_empty_deployment_folder() {
        let temp = tempfile::tempdir().unwrap();
        let project_path = temp.path().join("project");
        std::fs::create_dir_all(&project_path).unwrap();
        let context = Context {
            project_path: project_path.clone(),
            element_selected: Items {
                agents: Some(Agents::new()),
                commands: None,
                skills: None,
                instructions: None,
            },
            tool_type: ToolType::Codex,
        };

        assert!(!context.deploy_elements_from_tool(false));
        assert!(!project_path.join(".codex").exists());
    }

    #[test]
    fn codex_mixed_selection_still_deploys_skills() {
        let temp = tempfile::tempdir().unwrap();
        let project_path = temp.path().join("project");
        let skill_path = temp.path().join("source/skills/example");
        std::fs::create_dir_all(&skill_path).unwrap();
        std::fs::write(skill_path.join("SKILL.md"), "---\nname: example\n---\n").unwrap();

        let context = Context {
            project_path: project_path.clone(),
            element_selected: Items {
                agents: Some(Agents::new()),
                commands: None,
                skills: Some(Skills {
                    list_skills: vec![Skill {
                        name: "example".to_string(),
                        sub_folder_name: "example".to_string(),
                        description: "Example".to_string(),
                        skill_folder_path: skill_path,
                        category: String::new(),
                    }],
                }),
                instructions: None,
            },
            tool_type: ToolType::Codex,
        };

        assert!(context.deploy_elements_from_tool(false));
        assert!(project_path.join(".codex/skills/example/SKILL.md").exists());
        assert!(!project_path.join(".codex/agents").exists());
    }

    #[test]
    fn codex_instructions_deploys_to_agents_md() {
        let temp = tempfile::tempdir().unwrap();
        let project_path = temp.path().join("project");
        std::fs::create_dir_all(&project_path).unwrap();

        let context = Context {
            project_path: project_path.clone(),
            element_selected: Items {
                agents: None,
                commands: None,
                skills: None,
                instructions: Some(Instructions {
                    list_instructions: vec![Instruction {
                        name: "test-rules".to_string(),
                        description: "Test rules".to_string(),
                        content: "## Test Rules\nFollow them.".to_string(),
                        path: PathBuf::new(),
                    }],
                }),
            },
            tool_type: ToolType::Codex,
        };

        assert!(context.deploy_elements_from_tool(false));
        let agents_md = project_path.join("AGENTS.md");
        assert!(agents_md.exists());
        let content = std::fs::read_to_string(agents_md).unwrap();
        assert!(content.contains("<!-- kai:start:test-rules -->"));
        assert!(content.contains("## Test Rules"));
    }

    #[test]
    fn claude_global_instructions_deploys_to_claude_md() {
        let temp = tempfile::tempdir().unwrap();
        let home_path = temp.path().join("home");
        std::fs::create_dir_all(&home_path).unwrap();

        let context = Context {
            project_path: home_path.clone(),
            element_selected: Items {
                agents: None,
                commands: None,
                skills: None,
                instructions: Some(Instructions {
                    list_instructions: vec![Instruction {
                        name: "global-rules".to_string(),
                        description: "Global rules".to_string(),
                        content: "## Global Rules\nAlways verify.".to_string(),
                        path: PathBuf::new(),
                    }],
                }),
            },
            tool_type: ToolType::Claude,
        };

        assert!(context.deploy_elements_from_tool(true));
        let claude_md = home_path.join(".claude/CLAUDE.md");
        assert!(claude_md.exists());
        let content = std::fs::read_to_string(claude_md).unwrap();
        assert!(content.contains("<!-- kai:start:global-rules -->"));
        assert!(content.contains("## Global Rules"));
    }
}
