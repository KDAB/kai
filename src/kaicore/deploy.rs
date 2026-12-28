// SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
//
// SPDX-License-Identifier: MIT

use std::fmt;

use crate::kaicore::agents::Agents;
use crate::kaicore::commands::Commands;
use crate::kaicore::instructions::Instructions;
use crate::kaicore::manifest::Manifest;
use crate::kaicore::skills::Skills;
use crate::kaicore::traits::Deployable;
use crate::kaicore::utils;
use crate::kaicore::{deploytype::DeployType, tooltype::ToolType};
use log::debug;
use nu_ansi_term::Color::Yellow;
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
        !self.project_path.as_os_str().is_empty() && !self.element_selected.is_empty()
    }

    fn has_deployable_items_for_tool(&self, global: bool) -> bool {
        let items = &self.element_selected;
        // Instructions are deployable only where the tool has an instruction
        // file (Copilot has none in global mode).
        let instructions_deployable = items.instructions.is_some()
            && self
                .tool_type
                .instruction_file_path(&self.project_path, global)
                .is_some();
        (items.agents.is_some() && self.tool_type.supports_agents())
            || (items.commands.is_some() && self.tool_type.supports_commands())
            || items.skills.is_some()
            || instructions_deployable
    }

    fn warn_about_unsupported_items(&self) {
        if self.element_selected.agents.is_some()
            && let Some(reason) = self.tool_type.agents_skip_reason()
        {
            println!("{}", Yellow.paint(reason));
        }
        if self.element_selected.commands.is_some()
            && let Some(reason) = self.tool_type.commands_skip_reason()
        {
            println!("{}", Yellow.paint(reason));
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
        let mut entries = Vec::new();

        // Tools without agent support (Codex, Vibe) skip agent deployment; the
        // user-facing explanation lives in ToolType::agents_skip_reason.
        if let Some(agents) = self.element_selected.agents.as_ref()
            && self.tool_type.supports_agents()
            && let Some(dest_file) =
                utils::deploy_destination_folder(destination_path, DeployType::Agent)
        {
            entries.extend(agents.deploy(&dest_file, destination_path, self.tool_type));
            if self.tool_type == ToolType::Gemini {
                utils::adapt_agents_for_gemini(&dest_file);
            }
        }
        // Tools without command support (Codex, Vibe) skip command deployment.
        if let Some(commands) = self.element_selected.commands.as_ref()
            && self.tool_type.supports_commands()
            && let Some(dest_file) =
                utils::deploy_destination_folder(destination_path, DeployType::Command)
        {
            entries.extend(commands.deploy(&dest_file, destination_path, self.tool_type));
        }
        if let Some(skills) = self.element_selected.skills.as_ref()
            && let Some(dest_file) =
                utils::deploy_destination_folder(destination_path, DeployType::Skill)
        {
            entries.extend(skills.deploy(&dest_file, destination_path, self.tool_type));
        }
        // An instruction failure must still reach the caller, but only after the
        // items already copied have been recorded in the manifest.
        let mut instructions_error = None;
        if let Some(instructions) = &self.element_selected.instructions {
            if let Some(target_file) = self
                .tool_type
                .instruction_file_path(&self.project_path, global)
            {
                match instructions.deploy_to_file(&target_file) {
                    Ok(()) => entries.extend(instructions.manifest_entries(self.tool_type)),
                    Err(err) => {
                        instructions_error = Some(std::io::Error::new(
                            err.kind(),
                            format!("{}: {err}", target_file.display()),
                        ));
                    }
                }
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
        Manifest::record(destination_path, entries)?;
        instructions_error.map_or(Ok(()), Err)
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
            self.warn_about_unsupported_items();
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
            Err(std::io::Error::other("Context is not valid for deploying."))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Context, Items};
    use crate::kaicore::{
        agents::Agents,
        commands::Commands,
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
                        repo_name: String::new(),
                    }],
                }),
                instructions: None,
            },
            tool_type: ToolType::Codex,
        };

        assert!(context.deploy_elements_from_tool(false));
        assert!(project_path.join(".codex/skills/example/SKILL.md").exists());
        assert!(!project_path.join(".codex/agents").exists());

        let manifest = crate::kaicore::manifest::Manifest::load(&project_path.join(".codex"))
            .unwrap()
            .unwrap();
        assert_eq!(manifest.files.len(), 1);
        assert_eq!(manifest.files[0].name, "example");
        assert_eq!(
            manifest.files[0].kind,
            crate::kaicore::deploytype::DeployType::Skill
        );
        assert_eq!(manifest.files[0].tool_type, ToolType::Codex);
    }

    #[test]
    fn instruction_failure_still_records_deployed_items() {
        let temp = tempfile::tempdir().unwrap();
        let project_path = temp.path().join("project");
        let skill_path = temp.path().join("source/skills/example");
        std::fs::create_dir_all(&skill_path).unwrap();
        std::fs::write(skill_path.join("SKILL.md"), "---\nname: example\n---\n").unwrap();
        // A directory in place of AGENTS.md makes the instruction write fail.
        std::fs::create_dir_all(project_path.join("AGENTS.md")).unwrap();

        let context = Context {
            project_path: project_path.clone(),
            element_selected: Items {
                agents: None,
                commands: None,
                skills: Some(Skills {
                    list_skills: vec![Skill {
                        name: "example".to_string(),
                        sub_folder_name: "example".to_string(),
                        description: "Example".to_string(),
                        skill_folder_path: skill_path,
                        category: String::new(),
                        repo_name: String::new(),
                    }],
                }),
                instructions: Some(Instructions {
                    list_instructions: vec![Instruction {
                        name: "rules".to_string(),
                        content: "Rules".to_string(),
                        ..Default::default()
                    }],
                }),
            },
            tool_type: ToolType::Codex,
        };

        let error = context.try_deploy_elements_from_tool(false).unwrap_err();
        assert!(error.to_string().contains("AGENTS.md"));

        let manifest = crate::kaicore::manifest::Manifest::load(&project_path.join(".codex"))
            .unwrap()
            .unwrap();
        assert_eq!(manifest.files.len(), 1);
        assert_eq!(manifest.files[0].name, "example");
        assert_eq!(
            manifest.files[0].kind,
            crate::kaicore::deploytype::DeployType::Skill
        );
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
                        repo_name: String::new(),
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
                        repo_name: String::new(),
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

    #[test]
    fn vibe_agents_and_commands_only_do_not_create_empty_deployment_folder() {
        let temp = tempfile::tempdir().unwrap();
        let project_path = temp.path().join("project");
        std::fs::create_dir_all(&project_path).unwrap();
        let context = Context {
            project_path: project_path.clone(),
            element_selected: Items {
                agents: Some(Agents::new()),
                commands: Some(Commands::new()),
                skills: None,
                instructions: None,
            },
            tool_type: ToolType::Vibe,
        };

        assert!(!context.deploy_elements_from_tool(false));
        assert!(!project_path.join(".vibe").exists());
    }

    #[test]
    fn vibe_mixed_selection_still_deploys_skills() {
        let temp = tempfile::tempdir().unwrap();
        let project_path = temp.path().join("project");
        let skill_path = temp.path().join("source/skills/example");
        std::fs::create_dir_all(&skill_path).unwrap();
        std::fs::write(skill_path.join("SKILL.md"), "---\nname: example\n---\n").unwrap();

        let context = Context {
            project_path: project_path.clone(),
            element_selected: Items {
                agents: Some(Agents::new()),
                commands: Some(Commands::new()),
                skills: Some(Skills {
                    list_skills: vec![Skill {
                        name: "example".to_string(),
                        sub_folder_name: "example".to_string(),
                        description: "Example".to_string(),
                        skill_folder_path: skill_path,
                        category: String::new(),
                        repo_name: String::new(),
                    }],
                }),
                instructions: None,
            },
            tool_type: ToolType::Vibe,
        };

        assert!(context.deploy_elements_from_tool(false));
        assert!(project_path.join(".vibe/skills/example/SKILL.md").exists());
        assert!(!project_path.join(".vibe/agents").exists());
        assert!(!project_path.join(".vibe/commands").exists());

        let manifest = crate::kaicore::manifest::Manifest::load(&project_path.join(".vibe"))
            .unwrap()
            .unwrap();
        assert_eq!(manifest.files.len(), 1);
        assert_eq!(
            manifest.files[0].kind,
            crate::kaicore::deploytype::DeployType::Skill
        );
        assert_eq!(manifest.files[0].tool_type, ToolType::Vibe);
    }

    #[test]
    fn vibe_instructions_deploy_to_agents_md() {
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
                        repo_name: String::new(),
                    }],
                }),
            },
            tool_type: ToolType::Vibe,
        };

        assert!(context.deploy_elements_from_tool(false));
        let agents_md = project_path.join("AGENTS.md");
        assert!(agents_md.exists());
        let content = std::fs::read_to_string(&agents_md).unwrap();
        assert!(content.contains("<!-- kai:start:test-rules -->"));
        assert!(content.contains("## Test Rules"));

        // The manifest recording the instruction lives in the Vibe tool dir.
        let manifest = crate::kaicore::manifest::Manifest::load(&project_path.join(".vibe"))
            .unwrap()
            .unwrap();
        assert_eq!(manifest.files.len(), 1);
        assert_eq!(
            manifest.files[0].kind,
            crate::kaicore::deploytype::DeployType::Instruction
        );
        assert_eq!(manifest.files[0].tool_type, ToolType::Vibe);
    }

    #[test]
    fn copilot_global_instructions_only_is_not_deployable() {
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
                        name: "rules".to_string(),
                        content: "Rules".to_string(),
                        ..Default::default()
                    }],
                }),
            },
            tool_type: ToolType::Copilot,
        };

        // Copilot has no instruction file in global mode: nothing is deployable
        // and no tool folder is created.
        assert!(!context.deploy_elements_from_tool(true));
        assert!(!home_path.join(".copilot").exists());
    }
}
