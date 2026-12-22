// SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
//
// SPDX-License-Identifier: MIT

use std::fmt;

use crate::kaicore::agents::Agents;
use crate::kaicore::commands::Commands;
use crate::kaicore::instructions::{Instructions, MissingInstruction};
use crate::kaicore::manifest::{Manifest, ManifestEntry};
use crate::kaicore::skills::{Skill, Skills};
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

    /// Deploy the selected items and record them in the manifest. Returns the
    /// entries of what was deployed.
    fn copy_files(
        &self,
        destination_path: &Path,
        global: bool,
    ) -> std::io::Result<Vec<ManifestEntry>> {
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

        // Codex CLI does not load agent definition files; custom agents are brought
        // in via its `/import` command from a Claude Code setup. Skip agent
        // deployment for Codex and deploy agents to the Claude target instead.
        if let Some(agents) = self.element_selected.agents.as_ref()
            && self.tool_type != ToolType::Codex
            && let Some(dest_file) =
                utils::deploy_destination_folder(destination_path, DeployType::Agent)
        {
            entries.extend(agents.deploy(&dest_file, destination_path, self.tool_type));
            if self.tool_type == ToolType::Gemini {
                utils::adapt_agents_for_gemini(&dest_file);
            }
        }
        // Codex CLI does not support custom slash commands — skip command deployment.
        if let Some(commands) = self.element_selected.commands.as_ref()
            && self.tool_type != ToolType::Codex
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
        Manifest::record(destination_path, entries.clone())?;
        instructions_error.map_or(Ok(entries), Err)
    }

    /// The skills this deployment copies for the tool: the selected ones and
    /// those of the selected agents.
    fn skills_to_deploy(&self) -> impl Iterator<Item = &Skill> {
        // Agents, and with them their skills, are not deployed for Codex.
        let agents = self
            .element_selected
            .agents
            .iter()
            .filter(|_| self.tool_type != ToolType::Codex)
            .flat_map(|agents| &agents.list_agents)
            .filter_map(|agent| agent.skills.as_ref());
        self.element_selected
            .skills
            .iter()
            .chain(agents)
            .flat_map(|skills| &skills.list_skills)
    }

    /// The instructions that the skills deployed as `entries` need and that
    /// are not installed, neither for this deployment nor, for a project,
    /// globally below `home`.
    fn missing_instructions(
        &self,
        entries: &[ManifestEntry],
        global: bool,
        home: Option<&Path>,
    ) -> Vec<MissingInstruction> {
        Instructions::missing_for(
            self.skills_to_deploy()
                .filter(|skill| skill.is_deployed_in(entries)),
            self.tool_type,
            &self.project_path,
            global,
            home,
        )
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
            let entries = self.copy_files(&destination_path, global)?;
            Instructions::warn_about_missing(
                &self.missing_instructions(&entries, global, dirs::home_dir().as_deref()),
                self.tool_type,
                &self.project_path,
                global,
            );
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
                        replaces: Vec::new(),
                        instructions: Vec::new(),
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
                        replaces: Vec::new(),
                        instructions: Vec::new(),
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
    fn deployment_reports_the_instructions_its_skills_need() {
        use crate::kaicore::agents::Agent;
        use crate::kaicore::instructions::MissingInstruction;

        let temp = tempfile::tempdir().unwrap();
        let project_path = temp.path().join("project");
        let skill = |name: &str, instruction: &str| {
            let skill_folder_path = temp.path().join("source/skills").join(name);
            std::fs::create_dir_all(&skill_folder_path).unwrap();
            std::fs::write(skill_folder_path.join("SKILL.md"), "skill").unwrap();
            Skill {
                name: name.to_string(),
                sub_folder_name: name.to_string(),
                skill_folder_path,
                instructions: vec![instruction.to_string()],
                ..Skill::new()
            }
        };
        let missing = |skill: &str, instruction: &str| MissingInstruction {
            skill: skill.to_string(),
            instruction: instruction.to_string(),
        };
        let agent_path = temp.path().join("source/agents/reviewer.agent.md");
        std::fs::create_dir_all(agent_path.parent().unwrap()).unwrap();
        std::fs::write(&agent_path, "agent").unwrap();
        let mut context = Context {
            project_path: project_path.clone(),
            element_selected: Items {
                agents: Some(Agents {
                    list_agents: vec![Agent {
                        path: agent_path,
                        skills: Some(Skills {
                            list_skills: vec![skill("helper", "agent-rules")],
                        }),
                        ..Agent::new()
                    }],
                }),
                skills: Some(Skills {
                    list_skills: vec![skill("bummer", "learn-from-mistakes")],
                }),
                ..Items::new()
            },
            tool_type: ToolType::Claude,
        };
        let missing_after_deploying = |context: &Context| {
            let destination = context.tool_type.tool_dir(&context.project_path, false);
            let entries = context.copy_files(&destination, false).unwrap();
            context.missing_instructions(&entries, false, None)
        };

        assert_eq!(
            missing_after_deploying(&context),
            vec![
                missing("bummer", "learn-from-mistakes"),
                missing("helper", "agent-rules")
            ]
        );

        // Codex gets no agents, so not their skills either.
        context.tool_type = ToolType::Codex;
        assert_eq!(
            missing_after_deploying(&context),
            vec![missing("bummer", "learn-from-mistakes")]
        );

        // A skill that could not be copied is not deployed: a file is in its way.
        context.tool_type = ToolType::Copilot;
        std::fs::create_dir_all(project_path.join(".github/skills")).unwrap();
        std::fs::write(project_path.join(".github/skills/bummer"), "in the way").unwrap();
        assert_eq!(
            missing_after_deploying(&context),
            vec![missing("helper", "agent-rules")]
        );

        // An instruction installed in the same run is not missing.
        context.tool_type = ToolType::Codex;
        context.element_selected.agents = None;
        context.element_selected.instructions = Some(Instructions {
            list_instructions: vec![Instruction {
                name: "learn-from-mistakes".to_string(),
                content: "Rules".to_string(),
                ..Default::default()
            }],
        });
        assert!(missing_after_deploying(&context).is_empty());
        assert!(project_path.join(".codex/skills/bummer/SKILL.md").exists());
    }
}
