/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
use crate::{deploytype::DeployType, skills::Skills};
use ansi_term::Colour::Red;
use log::debug;
use serde::Deserialize;
use std::fs;
use yaml_front_matter::YamlFrontMatter;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agents {
    pub list_agents: Vec<Agent>,
}

#[derive(Deserialize, Debug)]
struct HeaderInfo {
    description: String,
    // Skills can be optional
    skills: Option<Vec<String>>,
    name: String,
}

impl Agents {
    pub fn new() -> Self {
        Agents {
            list_agents: Vec::new(),
        }
    }
    pub fn load_agents(
        &mut self,
        source_path: &std::path::Path,
    ) -> std::io::Result<()> {
        let mut agents_path = std::path::PathBuf::from(source_path);
        agents_path.push(DeployType::Agent.path_str());

        for entry in fs::read_dir(&agents_path)? {
            let entry = entry?;
            let name = entry.file_name();
            let mut agent_path = agents_path.to_path_buf();
            agent_path.push(name);

            let agent = Agents::load_agent(&agent_path, source_path)?;
            self.list_agents.push(agent);
        }
        Ok(())
    }

    fn load_agent(
        agent_path: &std::path::Path,
        source_path: &std::path::Path,
    ) -> std::io::Result<Agent> {
        let agent = Agent::load_agent(agent_path, source_path)?;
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
        source_path: &std::path::Path,
    ) -> std::io::Result<Agent> {
        let mut agent = Agent::new();
        debug!("Loading agent from file: {}", agent_path.display());
        let (description, skills, name) = Agent::parse_header_information(agent_path)?;
        let skills = skills.map(|s| {
            Agent::load_skills(
                s,
                source_path.to_string_lossy().as_ref(),
                &name,
            )
        });
        agent.path = agent_path.to_path_buf();
        agent.name = name;
        agent.description = description;
        agent.skills = skills;
        Ok(agent)
    }
    fn load_skills(
        skill_names: Vec<String>,
        source_path: &str,
        agent_name: &str,
    ) -> Skills {
        let mut skills = Skills::new();
        let base_skills_path =
            std::path::Path::new(source_path).join(DeployType::Skill.path_str());

        skill_names.iter().for_each(|skill_name| {
            let skill_path = base_skills_path.join(skill_name);

            debug!("Loading skill {} for agent {}", skill_name, agent_name);
            debug!(
                "Loading source_path {} for skill_path {}",
                source_path,
                skill_path.display()
            );
            match Skills::load_skill(skill_path.as_path(), skill_name.into()) {
                Ok(skill) => skills.list_skills.push(skill),
                Err(err) => println!(
                    "{} {} {}: {:?}",
                    Red.paint("Impossible to load skill"),
                    skill_name,
                    agent_name,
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
        let result = YamlFrontMatter::parse::<HeaderInfo>(&content)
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
    use crate::agents::{Agent, Agents};
    use crate::deploytype::DeployType;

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
        let source_path = std::path::PathBuf::from("src/testdata/");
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
