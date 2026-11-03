/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
use crate::kaicore::skills::Skills;
use crate::kaicore::{
    deploytype::DeployType,
    manifest::ManifestEntry,
    repo,
    tooltype::ToolType,
    traits::{Deployable, Displayable, Loadable, Selectable, SelectableItem},
    utils::{self},
};

use ansi_term::Colour::Red;
use log::debug;
use std::fs;
use std::path::{Path, PathBuf};
use yaml_front_matter::YamlFrontMatter;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Agents {
    pub list_agents: Vec<Agent>,
}

impl Deployable for Agents {
    fn deploy(
        &self,
        destination_file_path: &Path,
        destination_path: &Path,
        tool_type: ToolType,
    ) -> Vec<ManifestEntry> {
        debug!("Copying agents...");
        let agents = self
            .list_agents
            .iter()
            .map(|a| (a.path.as_path(), a.repo_name.as_str()))
            .collect::<Vec<_>>();

        let mut entries =
            utils::copy_item_files(destination_file_path, &agents, DeployType::Agent, tool_type);

        // Check if agents have skills to copy them as well.
        for agent in &self.list_agents {
            if let Some(skills) = &agent.skills {
                entries.extend(Self::copy_agent_skills(destination_path, skills, tool_type));
            }
        }
        entries
    }
}

impl Selectable for Agents {
    fn select(repositories: &[repo::Repo]) -> Option<Self> {
        utils::select_items(repositories).map(|list_agents| Agents { list_agents })
    }
}
impl Agents {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn load_from_repositories(repositories: &[repo::Repo]) -> Self {
        Agents {
            list_agents: utils::load_enabled_items(repositories),
        }
    }
    fn copy_agent_skills(
        destination_path: &Path,
        skills: &Skills,
        tool_type: ToolType,
    ) -> Vec<ManifestEntry> {
        let dest_file = destination_path.join(DeployType::Skill.path_str());
        skills.deploy(&dest_file, destination_path, tool_type)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Agent {
    pub name: String,
    pub description: String,
    pub path: PathBuf,
    // Skills can be optional
    pub skills: Option<Skills>,
    pub repo_name: String,
}

impl Displayable for Agent {
    fn name(&self) -> &str {
        &self.name
    }

    fn type_name() -> &'static str {
        "agents"
    }
}

impl SelectableItem for Agent {
    fn format_label(&self, name_width: usize, term_width: usize) -> String {
        let skills = self
            .skills
            .as_ref()
            .map(|s| {
                s.list_skills
                    .iter()
                    .map(|skill| skill.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_else(|| "No Skills".to_string());
        let description = format!("{} [skill: {}]", self.description, skills);
        utils::format_label(&self.name, name_width, &description, term_width)
    }

    fn empty() -> Self {
        Agent::new()
    }
}

impl Loadable for Agent {
    fn deploy_type() -> DeployType {
        DeployType::Agent
    }

    fn load(
        item_path: &Path,
        _name: std::ffi::OsString,
        repo: &repo::Repo,
    ) -> std::io::Result<Self> {
        Agent::load_agent(item_path, repo)
    }
}

impl Agent {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn load_agent(agent_path: &Path, repo: &repo::Repo) -> std::io::Result<Agent> {
        debug!("Loading agent from file: {}", agent_path.display());
        let agent_medatada = Agent::parse_header_information(agent_path)?;

        let skills = agent_medatada
            .skills
            .map(|s| Agent::load_skills(s, repo, &agent_medatada.name));

        Ok(Agent {
            name: agent_medatada.name,
            description: agent_medatada.description,
            path: agent_path.to_path_buf(),
            skills,
            repo_name: repo.name.clone(),
        })
    }
    fn load_skills(skills_list: Vec<String>, repo: &repo::Repo, agent_name: &str) -> Skills {
        let mut skills = Skills::new();
        let base_skills_path = repo.path.join(DeployType::Skill.path_str());

        skills_list.iter().for_each(|skill| {
            let skill_path = base_skills_path.join(skill);

            debug!("Loading skill {skill} for agent {agent_name}");
            debug!(
                "Loading repository_path {} for skill_path {}",
                repo.path.display(),
                skill_path.display()
            );
            match Skills::load_skill(
                skill_path.as_path(),
                std::ffi::OsStr::new(skill.as_str()),
                repo.name.clone(),
            ) {
                Ok(skill) => skills.list_skills.push(skill),
                Err(err) => eprintln!(
                    "{} {skill} for agent {agent_name}: {:?}",
                    Red.paint("Impossible to load skill"),
                    err
                ),
            }
        });
        skills
    }

    fn parse_header_information(path: &Path) -> std::io::Result<utils::AgentFrontMatter> {
        debug!("Parsing description from: {}", path.display());
        // YamlFrontMatter uses contents file not path => we need to read the file content first
        let content = fs::read_to_string(path)?;
        let result = YamlFrontMatter::parse::<utils::AgentFrontMatter>(&content)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;

        debug!("Parsed YAML front matter: {:?}", result.metadata);
        Ok(result.metadata)
    }
}

#[cfg(test)]
mod tests {
    use super::{Agent, Agents};
    use crate::kaicore::deploytype::DeployType;
    use crate::kaicore::repo::Repo;
    use std::path::PathBuf;

    #[test]
    fn test_default_agent_value() {
        let agent = Agent::new();
        assert!(agent.name.is_empty());
        assert!(agent.description.is_empty());
        assert!(agent.skills.is_none());
        assert!(agent.path.as_os_str().is_empty());
        assert!(agent.repo_name.is_empty());
    }

    #[test]
    fn test_default_agents_value() {
        let agents = Agents::new();
        assert!(agents.list_agents.is_empty());
    }

    #[test]
    fn test_load_agent_from_file() {
        let source_path = PathBuf::from("src/kaicore/testdata/");
        let mut agents_path = source_path.clone();
        agents_path.push(DeployType::Agent.path_str());
        agents_path.push("code-review-strict.agent.md");

        println!("Testing loading agent from file: {}", agents_path.display());
        let result = Agent::load_agent(
            agents_path.as_path(),
            &Repo::local_link(&source_path),
        )
        .expect("Failed to load agents");
        assert_eq!(
            result.description,
            "Highly critical style review for code changes"
        );
        assert_eq!(result.name, "Code Review Strict".to_string());
        assert!(result.skills.is_some());
        assert_eq!(result.path, agents_path);
        let skill_names: Vec<String> = result
            .skills
            .unwrap()
            .list_skills
            .iter()
            .map(|skill| skill.name.clone())
            .collect();
        assert_eq!(
            skill_names,
            vec!["review-cpp".to_string(), "review-qt".to_string()]
        );
    }
}
