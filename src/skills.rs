/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
use crate::traits::{Deployable, Selectable};
use crate::{deploytype::DeployType, utils};
use ansi_term::Colour::{Blue, Red};
use cliclack::multiselect;
use log::debug;
use serde::Deserialize;
use std::fs;
use yaml_front_matter::YamlFrontMatter;
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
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
    name: String,
}

impl Deployable for Skills {
    fn deploy(&self, destination_file_path: &std::path::Path, _: &std::path::Path) {
        self.list_skills.iter().for_each(|skill| {
            skill.deploy(destination_file_path, destination_file_path);
        });
    }
}

impl Selectable for Skills {
    fn select(source_path: &std::path::Path) -> Self {
        let mut skills = Skills::new();
        match skills.load_skills(source_path) {
            Err(e) => {
                println!(
                    "{} {}: {}",
                    Red.paint("Failed to load skills from path"),
                    &source_path.display(),
                    e
                );
                Skills::new()
            }
            Ok(_) => {
                println!(
                    "{} {} ({} skills)",
                    Blue.paint("✓ skills loaded from path"),
                    &source_path.display(),
                    skills.list_skills.len()
                );
                debug!("{:?}", skills.list_skills);

                let mut selector = multiselect("Which skills do you want to deploy:");
                for skill in &skills.list_skills {
                    selector = selector.item(
                        skill.clone(),
                        format!("{} ({})", skill.description, skill.name),
                        "",
                    );
                }
                match selector.interact() {
                    Ok(selected) => {
                        println!(
                            "{}",
                            Blue.paint(format!(
                                "✓ skills selected: {}",
                                selected
                                    .iter()
                                    .fold(String::new(), |acc, s| if acc.is_empty() {
                                        s.name.as_str().to_string()
                                    } else {
                                        format!("{}, {}", acc, s.name.as_str())
                                    })
                            ))
                        );
                        Skills {
                            list_skills: selected,
                        }
                    }
                    Err(error) => {
                        println!("{} {error}", Red.paint("Failed to read input:"));
                        Skills::new()
                    }
                }
            }
        }
    }
}

impl Skills {
    pub fn default_skill_file_name() -> &'static str {
        "SKILL.md"
    }

    pub fn new() -> Self {
        Skills {
            list_skills: Vec::<Skill>::default(),
        }
    }
    pub fn load_skills(
        &mut self,
        source_path: &std::path::Path,
    ) -> std::io::Result<()> {
        let mut skills_path = std::path::PathBuf::from(source_path);
        skills_path.push(DeployType::Skill.path_str());
        for entry in fs::read_dir(&skills_path)? {
            let entry = entry?;
            let sub_folder_name = entry.file_name();
            let mut skill_path = skills_path.to_path_buf();
            skill_path.push(sub_folder_name.to_str().unwrap());

            let skill = Skills::load_skill(skill_path.as_path(), sub_folder_name)?;
            self.list_skills.push(skill);
        }
        Ok(())
    }

    pub fn load_skill(
        skill_path: &std::path::Path,
        sub_folder_name: std::ffi::OsString,
    ) -> std::io::Result<Skill> {
        let mut skill_md_path = skill_path.to_path_buf();
        skill_md_path.push(Skills::default_skill_file_name());

        let (description, name) = Self::parse_file_header_information(&skill_md_path)?;
        Ok(Skill {
            name,
            sub_folder_name: sub_folder_name.to_string_lossy().to_string(),
            description,
            skill_folder_path: skill_path.to_path_buf(),
        })
    }

    fn parse_file_header_information(path: &std::path::Path) -> std::io::Result<(String, String)> {
        debug!("Parsing description from: {}", path.display());
        // YamlFrontMatter uses contents file not path => we need to read the file content first
        let content = fs::read_to_string(path)?;
        let result = YamlFrontMatter::parse::<HeaderInfo>(&content)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;

        debug!("Parsed YAML front matter: {:?}", result.metadata);
        Ok((result.metadata.description, result.metadata.name))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Skill {
    pub name: String,
    pub sub_folder_name: String,
    pub description: String,
    pub skill_folder_path: std::path::PathBuf,
}

impl Skill {
    #[allow(dead_code)]
    pub fn new() -> Self {
        Skill {
            name: String::default(),
            description: String::default(),
            sub_folder_name: String::default(),
            skill_folder_path: std::path::PathBuf::new(),
        }
    }
}

impl Deployable for Skill {
    fn deploy(&self, destination_file_path: &std::path::Path, _: &std::path::Path) {
        let mut dest_folder = std::path::PathBuf::from(destination_file_path);
        dest_folder.push(&self.sub_folder_name);
        utils::copy_recursively(&self.skill_folder_path, &dest_folder).unwrap_or_else(|err| {
            println!(
                "{} {} {}",
                Red.paint("Impossible to copy skill folder for skill"),
                self.name,
                err
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::deploytype::DeployType;
    use crate::skills::{Skill, Skills};
    #[test]
    fn test_default_skill_value() {
        let skill = Skill::new();
        assert!(skill.name.is_empty());
        assert!(skill.description.is_empty());
        assert!(skill.skill_folder_path.as_os_str().is_empty());
        assert!(skill.sub_folder_name.is_empty());
    }

    #[test]
    fn test_default_skills_file_name() {
        assert_eq!(Skills::default_skill_file_name(), "SKILL.md");
    }

    #[test]
    fn test_default_skills_value() {
        let skills = Skills::new();
        assert!(skills.list_skills.is_empty());
    }

    #[test]
    fn test_load_skill_from_file() {
        let mut skills_path = std::path::PathBuf::from("src/testdata/");
        skills_path.push(DeployType::Skill.path_str());
        skills_path.push("review-critical");
        println!("Testing loading skill from file: {}", skills_path.display());
        let result = Skills::load_skill(skills_path.as_path(), "review-critical".into())
            .expect("Failed to load skills");
        assert_eq!(result.name, "review-critical");
        assert_eq!(result.description, "Review diffs for must-fix issues only.");
        assert_eq!(result.skill_folder_path, skills_path);
    }
}
