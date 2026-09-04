/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
use crate::kaicore::{
    deploytype::DeployType,
    repo,
    skills::Skills,
    traits::{Deployable, Displayable, Selectable, SelectableItem},
    utils,
};
use ansi_term::Colour::{Blue, Red};
use log::debug;
use std::fs;
use yaml_front_matter::YamlFrontMatter;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agents {
    pub list_agents: Vec<Agent>,
}

impl Deployable for Agents {
    fn deploy(&self, destination_file_path: &std::path::Path, destination_path: &std::path::Path) {
        debug!("Copying agents...");
        let agents = self
            .list_agents
            .iter()
            .map(|a| a.path.clone())
            .collect::<Vec<_>>();

        utils::copy_item_files(destination_file_path, &agents, "agent");

        // Check if agents have skills to copy them as well.
        self.list_agents.iter().for_each(|agent| {
            if agent.skills.is_some() {
                self.copy_agent_skills(destination_path, agent);
            }
        });
    }
}

impl Selectable for Agents {
    fn select(repositories: &[repo::Repo]) -> Option<Self> {
        let mut agents = Agents::new();
        if repositories.is_empty() {
            println!(
                "{}",
                Red.paint("No source repositories found in config. Aborting.")
            );
            return None;
        }

        repositories
            .iter()
            .filter(|repo| repo.enabled)
            .for_each(|repo| {
                debug!("Loading agents from: {}", repo.path.display());
                if agents.load_agents(&repo.path).is_ok() {
                    println!(
                        "{} {} ({} agents)",
                        Blue.paint("✓ agents loaded from path"),
                        repo.path.display(),
                        agents.list_agents.len()
                    );
                }
            });

        if agents.list_agents.is_empty() {
            println!("{}", Red.paint("No agents found in enabled repositories."));
            return None;
        }

        debug!("{:?}", agents.list_agents);

        match utils::select_from_list(&agents.list_agents, "Which agents do you want to deploy:") {
            Ok(selected) => {
                utils::display_selected_items(&selected);
                Some(Agents {
                    list_agents: selected,
                })
            }
            Err(error) => {
                println!("{} {}", Red.paint("Failed to read input:"), error);
                None
            }
        }
    }
}

impl Default for Agents {
    fn default() -> Self {
        Agents::new()
    }
}

impl Agents {
    pub fn new() -> Self {
        Agents {
            list_agents: Vec::new(),
        }
    }
    fn copy_agent_skills(
        &self,
        destination_path: &std::path::Path,
        agent: &crate::kaicore::agents::Agent,
    ) {
        let mut dest_file = std::path::PathBuf::from(destination_path);
        dest_file.push(DeployType::Skill.path_str());
        agent
            .skills
            .as_ref()
            .unwrap()
            .deploy(dest_file.as_path(), destination_path);
    }
    fn load_agents(&mut self, current_agent_path: &std::path::Path) -> std::io::Result<()> {
        let mut agents_path = std::path::PathBuf::from(current_agent_path);
        agents_path.push(DeployType::Agent.path_str());

        for entry in fs::read_dir(&agents_path)? {
            let entry = entry?;
            let name = entry.file_name();
            let mut agent_path = agents_path.to_path_buf();
            agent_path.push(name);

            let agent = Agents::load_agent(&agent_path, current_agent_path)?;
            self.list_agents.push(agent);
        }
        Ok(())
    }

    fn load_agent(
        agent_path: &std::path::Path,
        current_agent_path: &std::path::Path,
    ) -> std::io::Result<Agent> {
        let agent = Agent::load_agent(agent_path, current_agent_path)?;
        Ok(agent)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub name: String,
    pub description: String,
    pub path: std::path::PathBuf,
    // Skills can be optional
    pub skills: Option<Skills>,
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
    fn format_label(&self, name_width: usize) -> String {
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
        utils::format_label(&self.name, name_width, &description)
    }

    fn empty() -> Self {
        Agent::new()
    }
}

impl Default for Agent {
    fn default() -> Self {
        Agent::new()
    }
}

impl Agent {
    pub fn new() -> Self {
        Agent {
            name: String::default(),
            description: String::default(),
            path: std::path::PathBuf::new(),
            skills: None,
        }
    }
    pub fn load_agent(
        agent_path: &std::path::Path,
        repository_path: &std::path::Path,
    ) -> std::io::Result<Agent> {
        let mut agent = Agent::new();
        debug!("Loading agent from file: {}", agent_path.display());
        let (description, skills, name) = Agent::parse_header_information(agent_path)?;
        let skills = skills.map(|s| Agent::load_skills(s, repository_path, &name));
        agent.path = agent_path.to_path_buf();
        agent.name = name;
        agent.description = description;
        agent.skills = skills;
        Ok(agent)
    }
    fn load_skills(
        skill_names: Vec<String>,
        repository_path: &std::path::Path,
        agent_name: &str,
    ) -> Skills {
        let mut skills = Skills::new();
        let base_skills_path = repository_path.join(DeployType::Skill.path_str());

        skill_names.iter().for_each(|skill_name| {
            let skill_path = base_skills_path.join(skill_name);

            debug!("Loading skill {skill_name} for agent {agent_name}");
            debug!(
                "Loading repository_path {} for skill_path {}",
                repository_path.display(),
                skill_path.display()
            );
            match Skills::load_skill(skill_path.as_path(), skill_name.into()) {
                Ok(skill) => skills.list_skills.push(skill),
                Err(err) => println!(
                    "{} {skill_name} for agent {agent_name}: {:?}",
                    Red.paint("Impossible to load skill"),
                    err
                ),
            }
        });
        skills
    }

    fn parse_header_information(
        path: &std::path::Path,
    ) -> std::io::Result<(String, Option<Vec<String>>, String)> {
        debug!("Parsing description from: {}", path.display());
        // YamlFrontMatter uses contents file not path => we need to read the file content first
        let content = fs::read_to_string(path)?;
        let result = YamlFrontMatter::parse::<utils::AgentFrontMatter>(&content)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;

        debug!("Parsed YAML front matter: {:?}", result.metadata);
        Ok((
            result.metadata.description,
            result.metadata.skills,
            result.metadata.name,
        ))
    }
}

#[cfg(test)]
mod tests {
    use crate::kaicore::agents::{Agent, Agents};
    use crate::kaicore::deploytype::DeployType;

    #[test]
    fn test_default_agent_value() {
        let agent = Agent::new();
        assert!(agent.name.is_empty());
        assert!(agent.description.is_empty());
        assert!(agent.skills.is_none());
        assert!(agent.path.as_os_str().is_empty());
    }

    #[test]
    fn test_default_agents_value() {
        let agents = Agents::new();
        assert!(agents.list_agents.is_empty());
    }

    #[test]
    fn test_load_agent_from_file() {
        let source_path = std::path::PathBuf::from("src/kaicore/testdata/");
        let mut agents_path = source_path.clone();
        agents_path.push(DeployType::Agent.path_str());
        agents_path.push("code-review-strict.agent.md");

        println!("Testing loading agent from file: {}", agents_path.display());
        let result = Agents::load_agent(agents_path.as_path(), source_path.as_path())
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
