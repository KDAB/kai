/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
use crate::kaicore::traits::{Deployable, Displayable, Selectable, SelectableItem};
use crate::kaicore::{deploytype::DeployType, repo, utils};
use ansi_term::Colour::{Blue, Red};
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

impl Deployable for Skills {
    fn deploy(&self, destination_file_path: &std::path::Path, _: &std::path::Path) {
        self.list_skills.iter().for_each(|skill| {
            skill.deploy(destination_file_path, destination_file_path);
        });
    }
}

impl Selectable for Skills {
    fn select(repositories: &[repo::Repo]) -> Option<Self> {
        if repositories.is_empty() {
            println!(
                "{}",
                Red.paint("No source repositories found in config. Aborting.")
            );
            return None;
        }

        let mut skills = Skills::new();
        repositories
            .iter()
            .filter(|repo| repo.enabled)
            .for_each(|repo| {
                if skills.load_skills(&repo.path).is_ok() {
                    println!(
                        "{} {} ({} skills)",
                        Blue.paint("✓ skills loaded from path"),
                        repo.path.display(),
                        skills.list_skills.len()
                    );
                }
            });

        if skills.list_skills.is_empty() {
            println!("{}", Red.paint("No skills found in enabled repositories."));
            return None;
        }

        debug!("{:?}", skills.list_skills);

        match utils::select_from_list(&skills.list_skills, "Which skills do you want to deploy:") {
            Ok(selected) => {
                utils::display_selected_items(&selected);
                Some(Skills {
                    list_skills: selected,
                })
            }
            Err(error) => {
                println!("{} {error}", Red.paint("Failed to read input:"));
                None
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

    fn load_skills(&mut self, repository_path: &std::path::Path) -> std::io::Result<()> {
        let mut skills_path = std::path::PathBuf::from(repository_path);
        skills_path.push(DeployType::Skill.path_str());
        for entry in fs::read_dir(&skills_path)? {
            let entry = entry?;
            let sub_folder_name = entry.file_name();
            let mut skill_path = skills_path.to_path_buf();
            skill_path.push(sub_folder_name.to_str().ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!(
                        "skill folder name is not valid UTF-8: {:?}",
                        sub_folder_name
                    ),
                )
            })?);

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
        let result = YamlFrontMatter::parse::<utils::AgentFrontMatter>(&content)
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

impl Displayable for Skill {
    fn name(&self) -> &str {
        &self.name
    }

    fn type_name() -> &'static str {
        "skills"
    }
}

impl SelectableItem for Skill {
    fn format_label(&self) -> String {
        format!("{} ({})", self.description, self.name)
    }

    fn empty() -> Self {
        Skill::new()
    }
}

impl Default for Skill {
    fn default() -> Self {
        Skill::new()
    }
}

impl Skill {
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
        utils::copy_recursively(&self.skill_folder_path, &dest_folder, "skill").unwrap_or_else(
            |err| {
                println!(
                    "{} {} {err}",
                    Red.paint("Impossible to copy skill folder for skill"),
                    self.name
                );
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use crate::kaicore::deploytype::DeployType;
    use crate::kaicore::skills::{Skill, Skills};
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
        let mut skills_path = std::path::PathBuf::from("src/kaicore/testdata/");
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
