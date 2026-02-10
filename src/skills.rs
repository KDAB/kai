use log::debug;
use yaml_front_matter::YamlFrontMatter;

/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
use crate::importtype::ImportType;
use serde::Deserialize;
use std::fs;
#[derive(Debug, Clone)]
pub struct Skills {
    pub list_skills: Vec<Skill>,
}

impl Default for Skills {
    fn default() -> Self {
        Skills::new()
    }
}

#[derive(Deserialize, Debug)]
struct HeaderInfo {
    description: String,
}

impl Skills {
    pub fn default_skill_file_name(&self) -> &'static str {
        "SKILL.md"
    }

    pub fn new() -> Self {
        Skills {
            list_skills: Vec::<Skill>::default(),
        }
    }
    pub fn load_skills(&mut self, path: &str) -> std::io::Result<()> {
        let mut skills_path = std::path::PathBuf::from(path.to_string());
        skills_path.push(ImportType::Skill.path_str());
        for entry in fs::read_dir(&skills_path)? {
            let entry = entry?;
            let name = entry.file_name();
            let mut skill_path = skills_path.to_path_buf();
            skill_path.push(name.to_str().unwrap());

            let skill = self.load_skill(skill_path.as_path(), name)?;
            self.list_skills.push(skill);
        }
        Ok(())
    }

    pub fn load_skill(
        &mut self,
        skill_path: &std::path::Path,
        name: std::ffi::OsString,
    ) -> std::io::Result<Skill> {
        let mut skill_path = skill_path.to_path_buf();
        skill_path.push(self.default_skill_file_name());

        let description = self.parse_description(skill_path.to_string_lossy().as_ref())?;
        Ok(Skill {
            name: name.display().to_string(),
            description,
            path: skill_path.to_path_buf(),
        })
    }

    fn parse_description(&self, path: &str) -> std::io::Result<String> {
        debug!("Parsing description from: {}", path);
        // YamlFrontMatter uses contents file not path => we need to read the file content first
        let content = fs::read_to_string(path)?;
        let result = YamlFrontMatter::parse::<HeaderInfo>(&content)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;

        debug!("Parsed YAML front matter: {:?}", result.metadata);
        Ok(result.metadata.description)
    }
}

#[derive(Debug, Clone)]
pub struct Skill {
    pub name: String,
    pub description: String,
    #[allow(dead_code)]
    pub path: std::path::PathBuf,
}

impl Skill {
    #[allow(dead_code)]
    pub fn new() -> Self {
        Skill {
            name: String::default(),
            description: String::default(),
            path: std::path::PathBuf::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::skills::{Skill, Skills};

    #[test]
    fn test_default_skill_value() {
        let skill = Skill::new();
        assert!(skill.name.is_empty());
        assert!(skill.description.is_empty());
        assert!(skill.path.as_os_str().is_empty());
    }

    #[test]
    fn test_default_skills_file_name() {
        let skills = Skills::new();
        assert_eq!(skills.default_skill_file_name(), "SKILL.md");
    }

    #[test]
    fn test_default_skills_value() {
        let skills = Skills::new();
        assert!(skills.list_skills.is_empty());
    }
}
