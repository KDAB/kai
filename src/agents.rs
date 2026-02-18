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
            agent_path.push(name.to_str().unwrap());

            let agent = self.load_agent(&agent_path, source_path)?;
            self.list_agents.push(agent);
        }
        Ok(())
    }

    pub fn load_agent(
        &mut self,
        agent_path: &std::path::Path,
        source_path: &std::path::Path,
    ) -> std::io::Result<Agent> {
        let (description, skills, name) =
            self.parse_header_information(agent_path.to_string_lossy().as_ref())?;
        let skills = skills.map(|s| {
            self.load_skills(
                s,
                source_path.to_string_lossy().as_ref(),
                &name,
            )
        });
        Ok(Agent {
            name,
            description,
            skills,
            path: agent_path.to_path_buf(),
        })
    }

    fn load_skills(
        &self,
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
            match skills.load_skill(skill_path.as_path(), skill_name.into()) {
                Ok(skill) => skills.list_skills.push(skill),
                Err(err) => debug!(
                    "Impossible to load skill {} for agent {}: {:?}",
                    skill_name, agent_name, err
                ),
            }
        });
        skills
    }

    fn parse_header_information(
        &self,
        path: &str,
    ) -> std::io::Result<(String, Option<Vec<String>>, String)> {
        debug!("Parsing description from: {}", path);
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub name: String,
    pub description: String,
    #[allow(dead_code)]
    pub path: std::path::PathBuf,
    // Skills can be optional
    pub skills: Option<Skills>,
}

impl Agent {
    #[allow(dead_code)]
    pub fn new() -> Self {
        Agent {
            name: String::default(),
            description: String::default(),
            path: std::path::PathBuf::new(),
            skills: None,
        }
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
        let mut agents = Agents::new();

        let source_path = std::path::PathBuf::from("src/testdata/");
        let mut agents_path = source_path.clone();
        agents_path.push(DeployType::Agent.path_str());
        agents_path.push("code-review-strict.agent.md");

        println!("Testing loading agent from file: {}", agents_path.display());
        let result = agents
            .load_agent(agents_path.as_path(), source_path.as_path())
            .expect("Failed to load agents");
        assert_eq!(
            result.description,
            "Highly critical style review for code changes"
        );
        assert_eq!(result.name, "Code Review Strict".to_string());
        assert!(result.skills.is_some());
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
