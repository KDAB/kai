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

use crate::agents::Agents;
use crate::commands::Commands;
use crate::skills::Skills;
use crate::traits::Deployable;
use crate::utils;
use crate::{deploytype::DeployType, tooltype::ToolType};
use ansi_term::Colour::{Red, Yellow};
use log::debug;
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
    pub tool_type: ToolType,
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
            tool_type: ToolType::Claude,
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

    fn has_deployable_items_for_tool(&self) -> bool {
        self.tool_type != ToolType::Codex || self.element_selected.skills.is_some()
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

    fn get_destination_folder(
        destination_path: &std::path::Path,
        deploy_type: DeployType,
    ) -> Option<std::path::PathBuf> {
        let mut dest_file = std::path::PathBuf::from(destination_path);
        dest_file.push(deploy_type.path_str());

        if utils::create_folder(&dest_file).is_err() {
            return None;
        }
        Some(dest_file)
    }

    fn copy_files(&self, destination_path: &std::path::Path) {
        debug!(
            "Copying files from {} to {}",
            self.source_path.display(),
            destination_path.display()
        );
        if utils::create_folder(destination_path).is_err() {
            return;
        }

        // Codex CLI does not load agent definition files; custom agents are brought
        // in via its `/import` command from a Claude Code setup. Skip agent
        // deployment for Codex and deploy agents to the Claude target instead.
        if self.element_selected.agents.is_some()
            && self.tool_type != ToolType::Codex
            && let Some(dest_file) =
                Context::get_destination_folder(destination_path, DeployType::Agent)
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
                Context::get_destination_folder(destination_path, DeployType::Command)
        {
            self.element_selected
                .commands
                .as_ref()
                .unwrap()
                .deploy(&dest_file, destination_path);
        }
        if self.element_selected.skills.is_some()
            && let Some(dest_file) =
                Context::get_destination_folder(destination_path, DeployType::Skill)
        {
            self.element_selected
                .skills
                .as_ref()
                .unwrap()
                .deploy(&dest_file, destination_path);
        }
    }

    pub fn deploy_elements_from_tool(&self, global: bool) -> bool {
        if self.is_valid() {
            self.warn_about_unsupported_codex_items();
            if !self.has_deployable_items_for_tool() {
                println!("{}", Yellow.paint("Nothing deployable selected for Codex."));
                return false;
            }
            let mut destination_path = self.project_path.clone();
            destination_path.push(self.tool_type.tool_path(global));
            self.copy_files(&destination_path);
            true
        } else {
            println!("{}", Red.paint("Context is not valid for deploying."));
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        agents::Agents,
        deploy::{Context, Items},
        skills::{Skill, Skills},
        tooltype::ToolType,
    };

    #[test]
    fn test_default_context_value() {
        let context = Context::new();
        assert!(context.source_path.as_os_str().is_empty());
        assert!(context.project_path.as_os_str().is_empty());
        assert_eq!(context.tool_type, ToolType::Claude);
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

    #[test]
    fn codex_agents_only_does_not_create_empty_deployment_folder() {
        let temp = tempfile::tempdir().unwrap();
        let project_path = temp.path().join("project");
        std::fs::create_dir_all(&project_path).unwrap();
        let context = Context {
            source_path: temp.path().join("source"),
            project_path: project_path.clone(),
            element_selected: Items {
                agents: Some(Agents::new()),
                commands: None,
                skills: None,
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
            source_path: temp.path().join("source"),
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
                    }],
                }),
            },
            tool_type: ToolType::Codex,
        };

        assert!(context.deploy_elements_from_tool(false));
        assert!(project_path.join(".codex/skills/example/SKILL.md").exists());
        assert!(!project_path.join(".codex/agents").exists());
    }
}
